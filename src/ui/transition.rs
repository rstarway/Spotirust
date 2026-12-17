//! Briefly soften incoming content without moving controls or drawing the old view.
use crate::power::Budget;
use egui::{Context, Id, IdSalt, Ui};

const DURATION: f64 = 0.14;
const START: f32 = 0.72;

#[derive(Clone, Copy)]
struct Reveal {
    target: Option<IdSalt>,
    started: Option<f64>,
}

impl Reveal {
    fn sample(&mut self, now: f64, target: Option<IdSalt>, animate: bool) -> f32 {
        if !animate || target.is_none() {
            self.started = None;
        } else if target != self.target && self.started.is_none() {
            self.started = Some(now);
        }
        self.target = target;
        let Some(start) = self.started else {
            return 1.0;
        };
        // A second navigation during the reveal inherits the current opacity.
        // Never restart the dimming when holding a navigation key.
        let progress = ((now - start) / DURATION).clamp(0.0, 1.0) as f32;
        let opacity = 1.0 - (1.0 - START) * (1.0 - progress).powi(3);
        if opacity >= 1.0 {
            self.started = None;
        }
        opacity
    }
}

fn opacity(ctx: &Context, slot: Id, target: Option<IdSalt>, budget: Budget) -> f32 {
    let now = ctx.input(|i| i.time);
    let animate = budget == Budget::Normal && !crate::motion::reduced(ctx);
    // One slot per column, regardless of browsing history. The first draw
    // of a new window starts fully visible, including restores from the tray.
    let alpha = ctx.data_mut(|data| {
        data.get_temp_mut_or_insert_with(slot, || Reveal {
            target,
            started: None,
        })
        .sample(now, target, animate)
    });
    if alpha < 1.0 {
        ctx.request_repaint();
    }
    alpha
}

pub(super) fn page(ui: &mut Ui, page: &crate::model::Page, budget: Budget) {
    let alpha = opacity(
        ui.ctx(),
        Id::unique("page-reveal"),
        Some(IdSalt::new(page)),
        budget,
    );
    ui.multiply_opacity(alpha);
}

pub(super) fn panel(ui: &mut Ui, name: &'static str, budget: Budget) {
    let alpha = opacity(
        ui.ctx(),
        Id::unique("panel-reveal"),
        Some(IdSalt::new(name)),
        budget,
    );
    ui.multiply_opacity(alpha);
}

pub(super) fn panel_closed(ctx: &Context) {
    opacity(ctx, Id::unique("panel-reveal"), None, Budget::Background);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_navigation_preserves_brightness_and_finishes_on_time() {
        let home = Some(IdSalt::new("home"));
        let album = Some(IdSalt::new("album"));
        let mut fade = Reveal {
            target: home,
            started: None,
        };
        assert_eq!(fade.sample(0.0, home, true), 1.0);
        assert_eq!(fade.sample(1.0, album, true), START);
        let mid = fade.sample(1.05, album, true);
        assert!(mid > START && mid < 1.0);
        assert_eq!(fade.sample(1.05, home, true), mid);
        assert_eq!(fade.sample(1.15, home, true), 1.0);
        assert!(fade.started.is_none());
        assert_eq!(fade.sample(1.16, album, false), 1.0);
        assert_eq!(fade.sample(1.17, album, true), 1.0);
    }

    #[test]
    fn panel_reopen_respects_power_motion_and_idle() {
        let ctx = Context::default();
        let draw = |time, target, budget| {
            let mut shown = 0.0;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |_| {
                    shown = opacity(&ctx, Id::unique("panel-reveal"), target, budget);
                },
            );
            out.textures_delta.clear();
            (
                shown,
                out.viewport_output[&egui::ViewportId::ROOT].repaint_delay,
            )
        };
        use Budget::*;
        let queue = Some(IdSalt::new("queue"));
        let lyrics = Some(IdSalt::new("lyrics"));
        assert_eq!(draw(0.0, queue, Normal).0, 1.0);
        panel_closed(&ctx);
        assert_eq!(draw(0.1, queue, Normal), (START, std::time::Duration::ZERO));
        assert_eq!(draw(0.12, lyrics, Saver).0, 1.0);
        assert_eq!(draw(0.13, queue, Background).0, 1.0);
        assert_eq!(draw(0.2, lyrics, Normal).0, START);
        assert_eq!(draw(0.4, lyrics, Normal).0, 1.0);
        draw(0.5, lyrics, Normal);
        assert!(draw(0.6, lyrics, Normal).1 > std::time::Duration::from_secs(1));
        crate::motion::apply(&ctx, true);
        assert_eq!(draw(0.7, queue, Normal).0, 1.0);
    }
}
