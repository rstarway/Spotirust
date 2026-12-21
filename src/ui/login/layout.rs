//! Sign-in geometry in logical points after the user's zoom is applied.

use egui::{Margin, Rect, Vec2, pos2};
use std::time::Duration;

use crate::power::Budget;

pub(super) const GUTTER: f32 = 40.0;
const COLUMN: f32 = 368.0;
const MIN_COLUMN: f32 = 280.0;

pub(super) struct Card {
    pub rect: Rect,
    pub padding: Margin,
    pub column: f32,
    pub columns: bool,
    pub content: Vec2,
    pub footer_y: f32,
}

impl Card {
    pub fn new(view: Rect, steps: bool, base: f32, measured: Option<f32>) -> Self {
        let compact = view.width() < 640.0 || view.height() < 440.0;
        let short_setup = steps && view.height() < 600.0;
        let padding = if compact {
            Margin::symmetric(12, 6)
        } else if short_setup {
            // Leave room for the error explanation and the last setup step
            // in a minimum-height window, including the Windows helper.
            Margin::symmetric(16, 20)
        } else {
            Margin::same(36)
        };
        // The frame adds a one-point stroke on each side.
        let inset = padding.sum() + Vec2::splat(2.0);
        let available = (view.width() - inset.x - if compact { 16.0 } else { 46.0 }).max(0.0);
        let columns = steps && available >= 2.0 * MIN_COLUMN + GUTTER;
        let column = if columns {
            ((available - GUTTER) / 2.0).min(COLUMN)
        } else {
            available.min(COLUMN)
        };
        let width = if columns {
            2.0 * column + GUTTER
        } else {
            column
        };
        let (top, bottom, footer) = if compact {
            (32.0, 32.0, 8.0)
        } else if short_setup {
            // Keep the last instruction clear of the footer when the
            // measured card grows to its maximum height.
            (12.0, 64.0, 24.0)
        } else {
            (12.0, 52.0, 24.0)
        };
        let room = (view.height() - top - bottom).max(0.0);
        let base = base.min(room);
        let height = (measured.unwrap_or_default() + inset.y).max(base).min(room);
        let x = view.center().x - (width + inset.x) / 2.0;
        let y = (view.center().y - 20.0 - base / 2.0)
            .min(view.bottom() - bottom - height)
            .max(view.top() + top);
        Self {
            rect: Rect::from_min_size(pos2(x, y), Vec2::new(width + inset.x, height)),
            padding,
            column,
            columns,
            content: Vec2::new(width, (height - inset.y).max(0.0)),
            footer_y: view.bottom() - footer,
        }
    }
}

/// Keep the logo at one of two raster sizes while the window is resized.
/// The text stays at the user's chosen font size in both layouts.
pub(super) struct Splash {
    pub logo_y: f32,
    pub diameter: f32,
    pub glow_radius: f32,
    pub title_y: f32,
    pub dots_y: f32,
    pub status_y: f32,
}

impl Splash {
    pub fn new(view: Rect) -> Self {
        let y = view.center().y;
        if view.height() < 264.0 {
            Self {
                logo_y: y - 42.0,
                diameter: 56.0,
                glow_radius: 46.0,
                title_y: y + 22.0,
                dots_y: y + 52.0,
                status_y: y + 78.0,
            }
        } else {
            Self {
                logo_y: y - 56.0,
                diameter: 72.0,
                glow_radius: 64.0,
                title_y: y + 28.0,
                dots_y: y + 64.0,
                status_y: y + 94.0,
            }
        }
    }
}

pub(super) fn splash_interval(budget: Budget, reduced: bool) -> Option<Duration> {
    if reduced {
        return None;
    }
    match budget {
        Budget::Normal => Some(Duration::from_millis(33)),
        Budget::Saver => Some(Duration::from_millis(67)),
        Budget::Background => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_fits_at_every_supported_zoom() {
        for size in [
            Vec2::new(760.0, 520.0),
            Vec2::new(1280.0, 800.0),
            Vec2::new(3840.0, 2160.0),
        ] {
            for tenth in 5..=25 {
                let viewport = Rect::from_min_size(pos2(7.0, 12.0), size / (tenth as f32 / 10.0));
                for steps in [false, true] {
                    for measured in [None, Some(360.0), Some(1100.0)] {
                        let card = Card::new(viewport, steps, 400.0, measured);
                        assert!(viewport.contains_rect(card.rect));
                        assert!(card.rect.bottom() < card.footer_y);
                        assert!(card.column >= 260.0);
                        assert!(card.content.y >= 100.0);
                        let frame = card.padding.sum() + Vec2::splat(2.0);
                        assert!((card.content + frame - card.rect.size()).length() < 0.001);
                        assert!(!card.columns || (steps && card.column >= MIN_COLUMN));
                    }
                }
            }
        }
    }

    #[test]
    fn manual_steps_stack_only_when_both_columns_would_be_too_narrow() {
        let view = |w, h| Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(w, h));
        assert!(Card::new(view(760.0, 520.0), true, 400.0, None).columns);
        assert!(!Card::new(view(304.0, 208.0), true, 400.0, None).columns);
        assert!(!Card::new(view(3840.0, 2160.0), false, 400.0, None).columns);
    }

    #[test]
    fn splash_keeps_glow_and_status_inside_the_zoomed_viewport() {
        for height in [520.0, 800.0, 2160.0] {
            for tenth in 5..=25 {
                let view = Rect::from_min_size(
                    pos2(7.0, 12.0),
                    Vec2::new(760.0, height) / (tenth as f32 / 10.0),
                );
                let splash = Splash::new(view);
                assert!(splash.logo_y - splash.glow_radius >= view.top() + 12.0);
                assert!(splash.logo_y + splash.glow_radius <= splash.title_y - 16.0);
                assert!(splash.title_y + 16.0 < splash.dots_y - 6.0);
                assert!(splash.dots_y + 6.0 < splash.status_y - 10.0);
                assert!(splash.status_y + 10.0 <= view.bottom() - 12.0);
            }
        }
    }

    #[test]
    fn splash_respects_motion_and_power_preferences() {
        for budget in [Budget::Normal, Budget::Saver, Budget::Background] {
            assert_eq!(splash_interval(budget, true), None);
        }
        assert_eq!(splash_interval(Budget::Background, false), None);
        assert!(
            splash_interval(Budget::Saver, false).unwrap()
                > splash_interval(Budget::Normal, false).unwrap()
        );
    }
}
