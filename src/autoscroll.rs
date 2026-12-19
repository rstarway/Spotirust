//! Middle-click scrolling on Windows, and on Linux when the listener turns
//! it on. macOS retains its existing input.
//!
//! Views report their scroll areas; the controller applies changes after drawing.

#[cfg_attr(any(windows, target_os = "linux"), path = "autoscroll/active.rs")]
#[cfg_attr(
    not(any(windows, target_os = "linux")),
    path = "autoscroll/inactive.rs"
)]
mod platform;

pub use platform::{Autoscroll, Outcome, lyrics, playlist, row, show};

/// Drop both the scroll animation and pending middle-click movement when
/// a different list takes over a reusable scroll area.
pub(crate) fn reset(ui: &egui::Ui, salt: impl egui::AsIdSalt) {
    let id = ui.make_persistent_id(egui::IdSalt::new(salt));
    ui.ctx().data_mut(|data| {
        data.remove::<egui::scroll_area::State>(id);
        #[cfg(any(windows, target_os = "linux"))]
        data.remove::<egui::Vec2>(platform::pending_offset_id(id));
    });
}

/// Reuse the central panel's two scroll areas. Setting just the offset leaves
/// kinetic scrolling and animated targets from the previous occupant alive.
pub(crate) fn show_page<R>(
    ui: &mut egui::Ui,
    visit: crate::page_scroll::Visit,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    let salt = ("page", visit.slot);
    let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
    if let Some(offset) = visit.restore {
        reset(ui, salt);
        area = area.vertical_scroll_offset(offset);
    }
    show(ui, salt, area, egui::Vec2b::new(false, true), contents)
}

/// Whether middle-click scrolling is on: always on Windows, on Linux only by
/// choice because a middle click there usually pastes, and never on macOS.
pub fn enabled(chosen_on_linux: bool) -> bool {
    enabled_for(cfg!(windows), cfg!(target_os = "linux"), chosen_on_linux)
}

const fn enabled_for(windows: bool, linux: bool, chosen_on_linux: bool) -> bool {
    windows || (linux && chosen_on_linux)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_switches_reuse_two_areas_without_inheriting_pending_motion() {
        let ctx = egui::Context::default();
        let draw = |visit, height| {
            let mut observed = None;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(640.0, 480.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let scroll = show_page(ui, visit, |ui| {
                        ui.allocate_space(egui::vec2(100.0, height));
                    });
                    assert_eq!(scroll.state.velocity(), egui::Vec2::ZERO);
                    observed = Some((scroll.id, scroll.state.clamped_offset().y));
                },
            );
            output.textures_delta.clear();
            observed.unwrap()
        };
        let mut pages = crate::page_scroll::PageScroll::default();
        pages.visit(&0, false);
        pages.record(120.0);
        pages.attach();
        let (first, offset) = draw(pages.visit(&0, false), 3000.0);
        assert_eq!(offset, 120.0);
        let (second, offset) = draw(pages.visit(&1, false), 3000.0);
        assert_ne!(first, second);
        assert_eq!(offset, 0.0);
        #[cfg(any(windows, target_os = "linux"))]
        ctx.data_mut(|data| {
            data.insert_temp(platform::pending_offset_id(first), egui::vec2(0.0, 900.0));
        });
        assert_eq!(draw(pages.visit(&0, false), 3000.0), (first, 120.0));
        let (_, clamped) = draw(pages.visit(&0, true), 80.0);
        assert_eq!(clamped, 0.0);
        pages.record(clamped);
        assert_eq!(draw(pages.visit(&0, false), 3000.0), (first, 120.0));
        for id in 2..100 {
            assert_eq!(draw(pages.visit(&id, false), 3000.0).1, 0.0);
        }
        assert_eq!(ctx.data(|data| data.count::<egui::scroll_area::State>()), 2);
    }

    #[test]
    fn windows_always_autoscrolls_linux_by_choice_and_macos_never() {
        assert!(enabled_for(true, false, false));
        assert!(enabled_for(true, false, true));
        assert!(!enabled_for(false, true, false));
        assert!(enabled_for(false, true, true));
        assert!(!enabled_for(false, false, true));
        assert!(!enabled_for(false, false, false));
    }
}
