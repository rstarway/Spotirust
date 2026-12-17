//! Shared eviction order for page and track caches.

use std::collections::HashMap;
use std::time::Instant;

/// Keep protected entries even if they alone exceed the budget. A missing
/// timestamp sorts first, and the ID breaks ties deterministically.
pub(super) fn trim<V>(
    cache: &mut HashMap<String, V>,
    limit: usize,
    protected: impl Fn(&str, &V) -> bool,
    last_used: impl Fn(&str) -> Option<Instant>,
) {
    if cache.len() <= limit {
        return;
    }
    let excess = cache.len() - limit;
    let candidates = cache
        .iter()
        .filter(|(id, value)| !protected(id, value))
        .map(|(id, _)| (last_used(id), id));
    // One insertion past the budget only needs a running minimum.
    if excess == 1 {
        if let Some((_, id)) = candidates.min() {
            let id = id.clone();
            cache.remove(&id);
        }
        return;
    }

    // On a bulk trim, borrow the keys and copy just the cutoff. The order
    // on either side of the cutoff is irrelevant.
    let mut candidates: Vec<_> = candidates.collect();
    if candidates.len() <= excess {
        cache.retain(|id, value| protected(id, value));
        return;
    }
    let (_, cutoff, _) = candidates.select_nth_unstable(excess - 1);
    let cutoff = (cutoff.0, cutoff.1.clone());
    cache.retain(|id, value| protected(id, value) || (last_used(id), id) > (cutoff.0, &cutoff.1));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn within_budget_never_walks_entries() {
        let mut cache = HashMap::from([("one".into(), ())]);
        trim(&mut cache, 1, |_, _| unreachable!(), |_| unreachable!());
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn eviction_matches_sorted_order_with_ties_missing_reads_and_protected_entries() {
        let now = Instant::now();
        let used = |id: &str| {
            let index = id.parse::<usize>().unwrap();
            (index % 4 != 0).then(|| now + Duration::from_secs((index % 3) as u64))
        };
        for size in [0, 1, 3, 10, 19, 801] {
            for protect_every in [1, 2, 7, 1000] {
                let original: HashMap<_, _> = (0..size)
                    .map(|i| (i.to_string(), (i + 1) % protect_every == 0))
                    .collect();
                for limit in [0, 1, 2, 8, 128, 800, 801] {
                    let mut expected = original.clone();
                    let mut eligible: Vec<_> = original
                        .iter()
                        .filter(|(_, protected)| !**protected)
                        .map(|(id, _)| (used(id), id))
                        .collect();
                    eligible.sort();
                    for (_, id) in eligible
                        .into_iter()
                        .take(original.len().saturating_sub(limit))
                    {
                        expected.remove(id);
                    }
                    let mut actual = original.clone();
                    trim(&mut actual, limit, |_, protected| *protected, used);
                    assert_eq!(
                        actual, expected,
                        "size={size}, limit={limit}, protect_every={protect_every}"
                    );
                }
            }
        }
    }
}
