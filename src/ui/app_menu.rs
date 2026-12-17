//! The application menu measures its icon column before the first visible
//! output. Its size depends only on the top bar and the viewport.

use egui::Response;
use fastframe_ui::{Menu, MenuUi, PopoverPlacement};

/// Return true only if this menu requested another layout pass and egui
/// accepted it. A denied discard or an unrelated request still needs a UI.
pub(super) fn show(trigger: &Response, contents: impl FnOnce(&mut MenuUi<'_>)) -> bool {
    let already_discarded = trigger.ctx.will_discard();
    // Reserve room for the Windows link status before the worker replies.
    let shown = Menu::new()
        .width(260.0)
        .placement(PopoverPlacement::BottomStart)
        .show(trigger, contents)
        .is_some();
    shown && !already_discarded && trigger.ctx.will_discard()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Context;
    use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

    fn open_twice(max_passes: usize) {
        let ctx = Context::default();
        ctx.options_mut(|options| options.max_passes = max_passes.try_into().unwrap());
        let icon = ctx.load_texture(
            "menu-test-icon",
            egui::ColorImage::filled([16, 16], egui::Color32::WHITE),
            Default::default(),
        );
        let pos = pos2(16.0, 16.0);
        for frame in 0..24 {
            let events = match frame {
                1 => vec![Event::PointerMoved(pos)],
                2 | 3 | 14 | 15 => vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: matches!(frame, 2 | 14),
                    modifiers: Modifiers::NONE,
                }],
                9 | 10 => vec![Event::Key {
                    key: Key::Escape,
                    physical_key: None,
                    pressed: frame == 9,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                _ => vec![],
            };
            let mut page_draws = 0;
            let mut visible = false;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    visible = false;
                    let trigger = ui.add_sized(vec2(35.0, 35.0), egui::Button::new("..."));
                    let measuring = show(&trigger, |menu| {
                        menu.add(
                            fastframe_ui::MenuItem::new("Settings")
                                .icon((icon.id(), vec2(16.0, 16.0))),
                        );
                        visible = true;
                    });
                    if !measuring {
                        page_draws += 1;
                        ui.label("Artist");
                    }
                },
            );
            output.textures_delta.clear();
            if matches!(frame, 3 | 15) {
                assert!(visible);
                assert_eq!(page_draws, 1);
            }
            if frame == 12 {
                assert!(!visible);
            }
        }
    }

    #[test]
    fn first_and_repeat_open_draw_the_page_once_even_on_an_extra_pass() {
        open_twice(2);
    }

    #[test]
    fn a_single_pass_always_draws_the_page() {
        open_twice(1);
    }

    #[test]
    fn unrelated_discards_never_skip_the_page() {
        let ctx = Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            ui.ctx().request_discard("another widget is measuring");
            let trigger = ui.button("...");
            assert!(!show(&trigger, |_| {}));
        });
        output.textures_delta.clear();
    }
}
