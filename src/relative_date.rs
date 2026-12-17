//! One timestamp determines both the visible age and its next change.

use std::time::Duration;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const WEEK: u64 = 7 * DAY;

/// Show absolute dates from day 30 onward.
pub const RELATIVE_DATE_LIMIT_SECONDS: i64 = (30 * DAY) as i64;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
}

pub(crate) struct Age {
    pub unit: Unit,
    pub count: u32,
    pub next_change: Duration,
}

pub(crate) fn age(iso: &str, now: jiff::Timestamp) -> Option<Age> {
    let added = iso.parse::<jiff::Timestamp>().ok()?;
    let elapsed = Duration::try_from(added.duration_until(now)).ok()?;
    let seconds = elapsed.as_secs();
    let limit = RELATIVE_DATE_LIMIT_SECONDS as u64;
    if seconds >= limit {
        return None;
    }
    let (unit, step) = match seconds {
        WEEK.. => (Unit::Week, WEEK),
        DAY.. => (Unit::Day, DAY),
        HOUR.. => (Unit::Hour, HOUR),
        MINUTE.. => (Unit::Minute, MINUTE),
        _ => (Unit::Second, 1),
    };
    let count = seconds / step;
    // Four weeks ends at 30 days. Keep fractional seconds so draws near a
    // boundary neither spin nor push the next update a whole unit away.
    let boundary = ((count + 1) * step).min(limit);
    Some(Age {
        unit,
        count: count as u32,
        next_change: Duration::from_secs(boundary) - elapsed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "2026-01-01T00:00:00Z";

    #[test]
    fn repaint_only_at_the_next_visible_change() {
        let start = START.parse::<jiff::Timestamp>().unwrap();
        for (elapsed, unit, count, wait) in [
            (0, Unit::Second, 0, 1),
            (59, Unit::Second, 59, 1),
            (MINUTE, Unit::Minute, 1, MINUTE),
            (HOUR - 2, Unit::Minute, 59, 2),
            (HOUR, Unit::Hour, 1, HOUR),
            (DAY - 3, Unit::Hour, 23, 3),
            (DAY, Unit::Day, 1, DAY),
            (WEEK - 5, Unit::Day, 6, 5),
            (WEEK, Unit::Week, 1, WEEK),
            (4 * WEEK, Unit::Week, 4, 2 * DAY),
            (30 * DAY - 1, Unit::Week, 4, 1),
        ] {
            let now = start + Duration::from_secs(elapsed);
            let label = age(START, now).unwrap();
            assert_eq!((label.unit, label.count), (unit, count));
            assert_eq!(label.next_change, Duration::from_secs(wait));
        }
    }

    #[test]
    fn fractions_and_utc_offsets_do_not_shift_the_boundary() {
        let now = "2026-01-01T07:59:59.875+07:00".parse().unwrap();
        let label = age(START, now).unwrap();
        assert_eq!(label.next_change, Duration::from_millis(125));
        assert_eq!((label.unit, label.count), (Unit::Minute, 59));
    }

    #[test]
    fn absolute_dates_have_no_timer() {
        let start = START.parse::<jiff::Timestamp>().unwrap();
        assert!(age(START, start + Duration::from_secs(30 * DAY)).is_none());
        assert!(age(START, start - Duration::from_nanos(1)).is_none());
        assert!(age("not-a-date", start).is_none());
    }
}
