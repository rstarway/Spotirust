//! Cards share a single context menu per viewport. Fastframe records state
//! even for a closed menu, so assigning one menu to every URI retains data
//! for every card the user has scrolled past.

use egui::{AsIdSalt, Id, Popup, Response, Ui};
use fastframe_ui::{Menu, MenuUi};

#[derive(Clone, Copy)]
struct Owner {
    item: Id,
    pass: u64,
}

pub(super) fn show(
    ui: &Ui,
    response: &Response,
    owner: impl AsIdSalt,
    contents: impl FnOnce(&mut MenuUi<'_>),
) {
    let ctx = ui.ctx();
    let id = ctx.viewport_id().root_ui_id().with("card-context-menu");
    let open = Popup::is_id_open(ctx, id);
    let pointer = response.secondary_clicked() || response.long_touched();
    if !open && !pointer && !response.has_focus() {
        return;
    }

    // Keep ownership tied to the item, even if a refresh moves another card
    // into the same slot. Let fastframe handle keyboard shortcuts and focus.
    let item = ui.make_persistent_id(owner);
    let pass = ctx.cumulative_pass_nr();
    // A recent shelf can contain the same song more than once.
    if open
        && !pointer
        && ctx
            .data(|data| data.get_temp::<Owner>(id))
            .is_none_or(|last| last.item != item || last.pass == pass)
    {
        return;
    }
    Menu::new().id(id).show_context(response, contents);
    if Popup::is_id_open(ctx, id) {
        ctx.data_mut(|data| data.insert_temp(id, Owner { item, pass }));
    } else if open {
        ctx.data_mut(|data| data.remove::<Owner>(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Sense, vec2};

    fn draw(
        ctx: &Context,
        cards: &[usize],
        events: Vec<Event>,
        focus: Option<usize>,
    ) -> Vec<usize> {
        let mut shown = Vec::new();
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(640.0, 480.0))),
                events,
                ..Default::default()
            },
            |ui| {
                shown.clear();
                for &card in cards {
                    let (_, response) = ui.allocate_exact_size(vec2(90.0, 40.0), Sense::click());
                    if focus == Some(card) {
                        response.request_focus();
                    }
                    show(ui, &response, ("album", card), |menu| {
                        menu.item("Open");
                        shown.push(card);
                    });
                }
            },
        );
        output.textures_delta.clear();
        shown
    }

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            modifiers,
            pressed: true,
            physical_key: None,
            repeat: false,
        }
    }

    #[test]
    fn browsing_new_cards_does_not_accumulate_closed_menus() {
        let ctx = Context::default();
        let mut initial = None;
        for i in 0..100 {
            let cards = std::array::from_fn::<_, 10, _>(|j| i * 10 + j);
            assert!(draw(&ctx, &cards, vec![], None).is_empty());
            let entries = ctx.data(|data| data.len());
            if i == 5 {
                initial = Some(entries);
            }
            if let Some(first) = initial {
                assert_eq!(entries, first);
            }
        }
    }

    #[test]
    fn right_click_follows_the_original_item_and_cannot_switch_to_its_replacement() {
        let ctx = Context::default();
        let pos = egui::pos2(20.0, 20.0);
        draw(&ctx, &[1, 2], vec![], None);
        draw(&ctx, &[1, 2], vec![Event::PointerMoved(pos)], None);
        for pressed in [true, false] {
            draw(
                &ctx,
                &[1, 2],
                vec![Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Secondary,
                    modifiers: Modifiers::NONE,
                }],
                None,
            );
        }
        assert_eq!(draw(&ctx, &[1, 2], vec![], None), [1]);
        assert_eq!(draw(&ctx, &[2, 1], vec![], None), [1]);
        assert_eq!(draw(&ctx, &[1, 1], vec![], None), [1]);
        assert!(draw(&ctx, &[2, 3], vec![], None).is_empty());
        assert!(draw(&ctx, &[1, 2], vec![], None).is_empty());
    }

    #[test]
    fn keyboard_targets_the_focused_card_and_escape_closes_it() {
        let ctx = Context::default();
        let cards = &[1, 2, 3];
        for (target, shortcut) in [
            (2, key(Key::F10, Modifiers::SHIFT)),
            (3, key(Key::Menu, Modifiers::NONE)),
        ] {
            draw(&ctx, cards, vec![], Some(target));
            draw(&ctx, cards, vec![shortcut], None);
            assert_eq!(draw(&ctx, cards, vec![], None), [target]);
            draw(&ctx, cards, vec![key(Key::Escape, Modifiers::NONE)], None);
            assert!(draw(&ctx, cards, vec![], None).is_empty());
        }
    }
}
