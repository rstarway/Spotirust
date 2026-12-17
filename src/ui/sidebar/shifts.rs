//! Temporary offsets for the visible rows around a drag target.
use std::collections::HashMap;
use std::collections::hash_map::Entry;

const DURATION: f64 = 0.12;

struct Shift {
    from: f32,
    to: f32,
    start: f64,
    keep: bool,
}

#[derive(Default)]
pub(super) struct Shifts {
    rows: HashMap<usize, Shift>,
    moving: bool,
}

impl Shifts {
    /// Sample the previous transition before changing direction. Only a
    /// moving or displaced row needs storage between frames.
    pub(super) fn offset(&mut self, index: usize, target: f32, now: f64, reduced: bool) -> f32 {
        if reduced || (target == 0.0 && self.rows.is_empty()) {
            return target;
        }
        let row = match self.rows.entry(index) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(_) if target == 0.0 => return 0.0,
            Entry::Vacant(entry) => entry.insert(Shift {
                from: 0.0,
                to: target,
                start: now,
                keep: true,
            }),
        };
        let t = ((now - row.start) / DURATION).clamp(0.0, 1.0) as f32;
        let current = if t >= 1.0 {
            row.to
        } else {
            row.from + (row.to - row.from) * t
        };
        if row.to != target {
            row.from = current;
            row.to = target;
            row.start = now;
        }
        row.keep = target != 0.0 || current != target;
        self.moving |= current != target;
        current
    }

    /// Forget rows that scrolled away, then release the table after the
    /// final return to rest. The whole list shares one repaint request.
    pub(super) fn finish_frame(&mut self) -> bool {
        if self.rows.is_empty() {
            return false;
        }
        self.rows.retain(|_, row| std::mem::take(&mut row.keep));
        if self.rows.is_empty() {
            self.rows = HashMap::new();
        }
        std::mem::take(&mut self.moving)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_scrolling_never_allocates_animation_slots() {
        let mut shifts = Shifts::default();
        for index in 0..10_000 {
            assert_eq!(shifts.offset(index, 0.0, 0.0, false), 0.0);
        }
        assert_eq!(shifts.rows.capacity(), 0);
        assert!(!shifts.finish_frame());
    }

    #[test]
    fn dragging_through_a_library_keeps_only_the_visible_rows() {
        let mut shifts = Shifts::default();
        for first in 0..500 {
            for index in first..first + 16 {
                shifts.offset(index, 4.0, first as f64 / 60.0, false);
            }
            shifts.finish_frame();
            assert_eq!(shifts.rows.len(), 16);
        }
        assert!(!shifts.finish_frame());
        assert_eq!(shifts.rows.capacity(), 0);
    }

    #[test]
    fn interrupted_drag_reverses_without_jumping_and_then_stops() {
        let mut shifts = Shifts::default();
        assert_eq!(shifts.offset(3, -4.0, 0.0, false), 0.0);
        assert!(shifts.finish_frame());
        assert_eq!(shifts.offset(3, 4.0, 0.06, false), -2.0);
        assert!(shifts.finish_frame());
        assert_eq!(shifts.offset(3, 4.0, 0.2, false), 4.0);
        assert!(!shifts.finish_frame());
        assert_eq!(shifts.offset(3, 0.0, 0.3, false), 4.0);
        assert!(shifts.finish_frame());
        assert_eq!(shifts.offset(3, 0.0, 0.5, false), 0.0);
        assert!(!shifts.finish_frame());
        assert_eq!(shifts.rows.capacity(), 0);
    }

    #[test]
    fn reduced_motion_ends_an_active_transition_in_one_frame() {
        let mut shifts = Shifts::default();
        shifts.offset(5, 4.0, 0.0, false);
        assert!(shifts.finish_frame());
        assert_eq!(shifts.offset(5, -4.0, 0.01, true), -4.0);
        assert!(!shifts.finish_frame());
        assert_eq!(shifts.rows.capacity(), 0);
    }
}
