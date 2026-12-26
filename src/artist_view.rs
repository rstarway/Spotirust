//! Derived data owned by a single artist page. Evicting the page drops the
//! positions and counters together with the source lists.

use std::collections::HashSet;

#[derive(Default)]
pub struct ArtistView {
    liked: Option<LikedCount>,
    albums: Option<(&'static str, u64, usize)>,
    album_indices: Vec<usize>,
    pub(crate) expanded_releases: bool,
    pub(crate) expanded_biography: bool,
    pub(crate) photo_index: usize,
    pub(crate) expanded_playlists: [bool; 3],
    pub(crate) discography_size: Option<(f32, usize)>,
}

struct LikedCount {
    revision: u64,
    scanned: usize,
    count: usize,
}

impl ArtistView {
    /// Appending a batch preserves the existing prefix. Edits and refreshed
    /// metadata can replace rows without changing the length of the list.
    pub(crate) fn liked_count<T>(
        &mut self,
        revision: u64,
        items: &[T],
        extends: impl FnOnce(u64) -> bool,
        matches: impl Fn(&T) -> bool,
    ) -> usize {
        let (start, previous) = match &self.liked {
            Some(old) if old.revision == revision && old.scanned == items.len() => {
                return old.count;
            }
            Some(old) if old.scanned <= items.len() && extends(old.revision) => {
                (old.scanned, old.count)
            }
            _ => (0, 0),
        };
        let count = previous + items[start..].iter().filter(|item| matches(item)).count();
        self.liked = Some(LikedCount {
            revision,
            scanned: items.len(),
            count,
        });
        count
    }

    /// Keep distinct editions even if their titles match. Borrow release IDs
    /// only while rebuilding the index so steady frames allocate nothing.
    pub(crate) fn albums<'a>(
        &mut self,
        groups: &'static str,
        revision: u64,
        ids: impl ExactSizeIterator<Item = &'a str>,
    ) -> &[usize] {
        let key = (groups, revision, ids.len());
        if self.albums != Some(key) {
            let mut seen = HashSet::new();
            self.album_indices = ids
                .enumerate()
                .filter_map(|(i, id)| (id.is_empty() || seen.insert(id)).then_some(i))
                .collect();
            self.albums = Some(key);
        }
        &self.album_indices
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn menu_frames_reuse_the_count_and_appends_scan_only_new_likes() {
        let mut view = ArtistView::default();
        let songs = vec![true; 10_000];
        let visits = Cell::new(0);
        let matches = |liked: &bool| {
            visits.set(visits.get() + 1);
            *liked
        };
        for _ in 0..60 {
            assert_eq!(
                view.liked_count(1, &songs[..9900], |_| unreachable!(), matches),
                9900
            );
        }
        assert_eq!(visits.get(), 9900);
        assert_eq!(view.liked_count(2, &songs, |old| old == 1, matches), 10_000);
        assert_eq!(visits.get(), 10_000);
        let changed = vec![false; songs.len()];
        assert_eq!(view.liked_count(3, &changed, |_| false, matches), 0);
        assert_eq!(visits.get(), 20_000);
        assert_eq!(view.liked_count(4, &[true], |_| unreachable!(), matches), 1);
    }

    #[test]
    fn discography_rebuilds_on_filter_or_revision_changes() {
        let mut view = ArtistView::default();
        let first = ["Solo", "Solo", "SOLO", "SOLO"];
        assert_eq!(view.albums("album", 1, first.into_iter()), &[0, 2]);
        let untouched = first
            .into_iter()
            .inspect(|_| panic!("repeated frame scanned IDs"));
        assert_eq!(view.albums("album", 1, untouched), &[0, 2]);
        let next = ["A", "B", "B", "B"];
        assert_eq!(view.albums("single", 1, next.into_iter()), &[0, 1]);
        assert_eq!(view.albums("single", 2, first.into_iter()), &[0, 2]);
        assert_eq!(
            view.albums("single", 3, ["", "", "B", "B"].into_iter()),
            &[0, 1, 2]
        );
    }
}
