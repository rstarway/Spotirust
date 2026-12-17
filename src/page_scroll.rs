//! Keep page positions across window recreation without assigning a permanent
//! egui scroll area (and scrollbar animations) to every page ever opened.

use std::collections::VecDeque;

pub(crate) const HISTORY_LIMIT: usize = 60;

pub(crate) struct PageScroll<K> {
    // The visible page is first. Only navigation scans the other positions.
    recent: VecDeque<(K, f32)>,
    slot: Option<bool>,
    // A short loading view must not clamp a saved position to its own height.
    placeholder: Option<f32>,
}

impl<K> Default for PageScroll<K> {
    fn default() -> Self {
        Self {
            recent: VecDeque::new(),
            slot: None,
            placeholder: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Visit {
    pub slot: bool,
    pub restore: Option<f32>,
}

impl<K: Eq + Clone> PageScroll<K> {
    /// The new window has no live scroll area, even for the same page.
    pub fn attach(&mut self) {
        self.slot = None;
    }

    pub fn visit(&mut self, page: &K, placeholder: bool) -> Visit {
        if self.recent.front().is_some_and(|(key, _)| key == page) {
            if self.placeholder.is_some() == placeholder
                && let Some(slot) = self.slot
            {
                return Visit {
                    slot,
                    restore: None,
                };
            }
        } else {
            let entry = self
                .recent
                .iter()
                .position(|(key, _)| key == page)
                .and_then(|index| self.recent.remove(index))
                .unwrap_or_else(|| (page.clone(), 0.0));
            if self.recent.len() == HISTORY_LIMIT {
                self.recent.pop_back();
            }
            self.recent.push_front(entry);
        }

        // A gesture belongs to the previous page until its area disappears.
        // Alternating two IDs gives it that boundary even on a quick return.
        let slot = !self.slot.unwrap_or(false);
        self.slot = Some(slot);
        self.placeholder = placeholder.then_some(0.0);
        Visit {
            slot,
            restore: Some(self.offset()),
        }
    }

    pub fn offset(&self) -> f32 {
        self.placeholder
            .unwrap_or_else(|| self.recent.front().map_or(0.0, |(_, offset)| *offset))
    }

    pub fn record(&mut self, offset: f32) {
        if let Some(saved) = &mut self.placeholder {
            *saved = offset;
        } else if let Some((_, saved)) = self.recent.front_mut() {
            *saved = offset;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_live_page_keeps_its_gesture_until_the_window_changes() {
        let mut pages = PageScroll::default();
        let first = pages.visit(&1, false);
        assert_eq!(first.restore, Some(0.0));
        pages.record(123.5);
        let next = pages.visit(&1, false);
        assert_eq!(first.slot, next.slot);
        assert_eq!(next.restore, None);
        pages.attach();
        assert_eq!(pages.visit(&1, false).restore, Some(123.5));
        assert_eq!(pages.visit(&1, false).restore, None);
    }

    #[test]
    fn back_and_forward_restore_each_page_independently() {
        let mut pages = PageScroll::default();
        let home = pages.visit(&"home", false);
        pages.record(12.0);
        let album = pages.visit(&"album", false);
        assert_ne!(home.slot, album.slot);
        assert_eq!(album.restore, Some(0.0));
        pages.record(340.0);
        assert_eq!(pages.visit(&"home", false).restore, Some(12.0));
        pages.record(0.0);
        pages.attach();
        assert_eq!(pages.visit(&"album", false).restore, Some(340.0));
        assert_eq!(pages.visit(&"home", false).restore, Some(0.0));
        assert_eq!(pages.recent.len(), 2);
    }

    #[test]
    fn a_placeholder_cannot_overwrite_a_position_while_a_page_reloads() {
        let mut pages = PageScroll::default();
        pages.visit(&1, false);
        pages.record(3200.0);
        pages.visit(&2, false);
        assert_eq!(pages.visit(&1, true).restore, Some(0.0));
        pages.record(25.0);
        assert_eq!(pages.visit(&1, true).restore, None);
        assert_eq!(pages.offset(), 25.0);
        pages.attach();
        assert_eq!(pages.visit(&1, true).restore, Some(0.0));
        pages.record(0.0);
        assert_eq!(pages.visit(&1, false).restore, Some(3200.0));
        assert_eq!(pages.visit(&1, false).restore, None);
    }

    #[test]
    fn long_sessions_only_keep_recent_distinct_pages() {
        let mut pages = PageScroll::default();
        for id in 0..10_000 {
            assert_eq!(pages.visit(&id, false).restore, Some(0.0));
            pages.record(id as f32);
            assert!(pages.recent.len() <= HISTORY_LIMIT);
        }
        let oldest = 10_000 - HISTORY_LIMIT;
        assert_eq!(pages.visit(&oldest, false).restore, Some(oldest as f32));
        assert_eq!(pages.visit(&10_000, false).restore, Some(0.0));
        assert_eq!(pages.visit(&(oldest + 1), false).restore, Some(0.0));
        assert_eq!(pages.visit(&oldest, false).restore, Some(oldest as f32));
        assert_eq!(pages.recent.len(), HISTORY_LIMIT);
    }
}
