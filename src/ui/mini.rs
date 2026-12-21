//! Floating transport. Shares the root's art loader, commands and playback state.
use super::widgets::{self, SliderEvent};
use crate::{
    app::App,
    i18n::gettext,
    model::Action,
    theme::{self, Icon},
};
use egui::{Color32, Context, Rect, ResizeDirection, Sense, Ui, ViewportCommand, pos2, vec2};

const MIN: egui::Vec2 = egui::vec2(300.0, 88.0);

pub(crate) fn show(app: &mut App, ctx: &Context) {
    ctx.show_viewport_immediate(
        egui::ViewportId::from_hash_of("spotirust-mini"),
        egui::ViewportBuilder::default()
            .with_title("Spotirust · Mini")
            .with_decorations(false)
            .with_taskbar(false)
            .with_resizable(true)
            .with_window_level(egui::WindowLevel::AlwaysOnTop)
            .with_inner_size([340.0, 340.0])
            .with_min_inner_size(MIN),
        |ui, class| draw(app, ui, class == egui::ViewportClass::Immediate),
    );
}

fn chrome(ui: &mut Ui, r: Rect) {
    let drag = ui.interact(r.shrink(5.0), ui.scope_id().with("move"), Sense::drag());
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    use egui::CursorIcon::{ResizeNeSw, ResizeNwSe};
    for (corner, dir, cursor) in [
        (r.left_top(), ResizeDirection::NorthWest, ResizeNwSe),
        (r.right_top(), ResizeDirection::NorthEast, ResizeNeSw),
        (r.left_bottom(), ResizeDirection::SouthWest, ResizeNeSw),
        (r.right_bottom(), ResizeDirection::SouthEast, ResizeNwSe),
    ] {
        let handle = Rect::from_center_size(corner, vec2(24.0, 24.0)).intersect(r);
        if ui
            .interact(handle, ui.scope_id().with(dir as u8), Sense::drag())
            .on_hover_cursor(cursor)
            .drag_started()
        {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

fn line(ui: &mut Ui, text: &str, rect: Rect, font: egui::FontId, color: Color32) {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.replace(['\r', '\n'], " "), font, color);
    job.wrap.max_width = rect.width().max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    ui.painter()
        .with_clip_rect(rect)
        .galley(rect.min, galley, color);
}

pub(crate) fn draw(app: &mut App, ui: &mut Ui, native: bool) {
    let r = ui.max_rect();
    let w = r.width();
    let h = r.height();
    let compact = h < 210.0 || w >= h * 2.0;
    let now = app.playback_snapshot();
    let locale = app.locale;
    let white = Color32::WHITE;
    let grey = Color32::from_gray(200);
    let bg = Color32::from_rgb(18, 18, 18);
    ui.painter().rect_filled(r, 0.0, bg);
    if native {
        chrome(ui, r);
    }
    let side = if compact {
        (h - 28.0).clamp(48.0, 76.0)
    } else {
        h.min(w)
    };
    let cover = if compact {
        Rect::from_center_size(
            pos2(r.left() + 12.0 + side / 2.0, r.center().y - 4.0),
            vec2(side, side),
        )
    } else {
        Rect::from_center_size(pos2(r.center().x, r.top() + side / 2.0), vec2(side, side))
    };
    let art = now.as_ref().and_then(|n| {
        if compact {
            app.small_art(n, side)
        } else {
            n.art_url.as_deref().or(n.art_small.as_deref())
        }
    });
    widgets::playing_cover(
        ui,
        &app.palette,
        app.backend.art(),
        "mini",
        art,
        cover,
        if compact { 6.0 } else { 0.0 },
    );
    if !compact {
        let mut mesh = egui::Mesh::default();
        for (y, alpha) in [
            (r.bottom() - 158.0, 0),
            (r.bottom() - 76.0, 202),
            (r.bottom(), 246),
        ] {
            for x in [r.left(), r.right()] {
                mesh.colored_vertex(pos2(x, y), Color32::from_black_alpha(alpha));
            }
        }
        mesh.indices.extend([0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5]);
        ui.painter().add(mesh);
    }
    let close = Rect::from_center_size(r.right_top() + vec2(-22.0, 22.0), vec2(28.0, 28.0));
    ui.painter()
        .circle_filled(close.center(), 14.0, Color32::from_black_alpha(155));
    let dismiss = theme::icon_button_in_cell(
        ui,
        ui.scope_id().with("dismiss"),
        close,
        Icon::X,
        16.0,
        grey,
        white,
        false,
        &gettext(locale, "Close"),
    )
    .clicked();
    if dismiss
        || ui.input(|i| {
            native
                && (i.viewport().close_requested()
                    || i.key_pressed(egui::Key::Escape)
                    || (i.modifiers.command && i.key_pressed(egui::Key::M)))
        })
    {
        app.actions.push(Action::ToggleMiniPlayer);
        return;
    }
    let center = if compact {
        pos2(r.right() - 89.0, r.center().y + 4.0)
    } else {
        pos2(r.center().x, r.bottom() - 43.0)
    };
    let x = if compact {
        cover.right() + 10.0
    } else {
        r.left() + 18.0
    };
    let y = if compact {
        r.center().y - 23.0
    } else {
        r.bottom() - 113.0
    };
    let width = if compact {
        center.x - 60.0 - x
    } else {
        w - 36.0
    };
    let text = Rect::from_min_size(pos2(x, y), vec2(width, 21.0));
    let empty = gettext(locale, "Nothing playing");
    line(
        ui,
        now.as_ref().map_or(empty.as_ref(), |n| n.title.as_str()),
        text,
        theme::medium(if compact { 14.0 } else { 17.0 }),
        white,
    );
    let (seek_id, _) = widgets::slider_target(
        ui,
        ui.scope_id().with("seek"),
        (
            super::playback_target_key(app, now.as_deref()),
            now.as_ref().map(|item| item.uri.as_str()),
        ),
    );
    let Some(n) = now else { return };
    line(
        ui,
        &n.subtitle,
        text.translate(vec2(0.0, 22.0)),
        theme::regular(13.0),
        grey,
    );
    let enabled = (n.can_control || n.resuming) && !n.loading && !app.any_play_pending();
    if !enabled {
        ui.disable();
    }
    let step = if compact { 36.0 } else { 52.0 };
    for (offset, icon, tip, action) in [
        (-1.0, Icon::SkipBackFilled, "Previous", Action::Previous),
        (1.0, Icon::SkipForwardFilled, "Next", Action::Next),
    ] {
        let cell = Rect::from_center_size(center + vec2(offset * step, 0.0), vec2(32.0, 32.0));
        if theme::icon_button_in_cell(
            ui,
            ui.scope_id().with(tip),
            cell,
            icon,
            18.0,
            grey,
            white,
            false,
            &gettext(locale, tip),
        )
        .clicked()
        {
            app.actions.push(action);
        }
    }
    let (icon, tip) = if n.playing {
        (Icon::PauseFilled, "Pause")
    } else {
        (Icon::PlayFilled, "Play")
    };
    let size = if compact { 34.0 } else { 40.0 };
    if theme::circle_button_in_cell(
        ui,
        ui.scope_id().with("toggle"),
        Rect::from_center_size(center, vec2(size, size)),
        icon,
        size,
        white,
        grey,
        bg,
        &gettext(locale, tip),
    )
    .clicked()
    {
        app.actions.push(Action::TogglePlay);
    }
    if n.duration_ms > 0 && !n.resuming {
        let slider =
            Rect::from_center_size(r.center_bottom() - vec2(0.0, 10.0), vec2(w - 32.0, 14.0));
        if let SliderEvent::Committed(fraction) = widgets::thin_slider_at(
            ui,
            &app.palette,
            seek_id,
            &gettext(locale, "Playback position (%)"),
            n.position_ms as f32 / n.duration_ms as f32,
            slider,
            None,
        ) {
            app.actions
                .push(Action::Seek((fraction * n.duration_ms as f32) as u32));
        }
    }
}
