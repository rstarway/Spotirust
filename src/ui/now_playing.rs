//! Official Spotify Desktop style right-hand "Now Playing View" panel:
//! large square artwork, track/artist header with save toggle, live lyrics
//! preview card, about-the-artist card, and next-in-queue preview.

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, Sense, Vec2, vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::i18n::{gettext, ngettext};
use crate::model::{Action, Loadable, Page};
use crate::theme::{self, Icon, Palette};

use super::widgets;

fn ellipsis_label(
    ui: &mut egui::Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    max_width: f32,
) -> egui::Response {
    ui.add_sized(
        vec2(max_width, font.size * 1.25),
        egui::Label::new(egui::RichText::new(text).font(font).color(color))
            .truncate()
            .selectable(false),
    )
}

/// True when the Now Playing View should occupy the right column this frame.
pub fn visible(app: &App, ctx: &egui::Context) -> bool {
    !app.show_queue_panel
        && !app.show_lyrics_panel
        && !app.show_friends_panel
        && app.now_playing_open.unwrap_or_else(|| {
            let needed = super::main_min_width(super::sidebar::minimum_width(app), true);
            ctx.content_rect().width() >= needed && !matches!(app.page(), Page::Settings)
        })
        && app.playback_snapshot().is_some()
}

pub fn side_panel(app: &mut App, ui: &mut egui::Ui) {
    let Some(now) = app.playback_snapshot() else {
        return;
    };
    let id = egui::Id::unique("preview-track");
    let changed = ui.ctx().data_mut(|d| {
        if d.get_temp::<String>(id).as_deref() == Some(now.uri.as_str()) {
            false
        } else {
            d.insert_temp(id, now.uri.clone());
            true
        }
    });
    if changed && app.is_connected() && !app.offline {
        app.actions.push(Action::PreviewTrack(now.uri.clone()));
    }
    let palette = app.palette;
    let locale = app.locale;
    let widths = theme::SIDE_PANEL_MIN_WIDTH..=420.0;
    let chosen = app
        .settings
        .queue_width
        .clamp(*widths.start(), *widths.end());
    let fit = super::yielding_panel(
        ui,
        "now-playing-panel",
        widths,
        chosen,
        ui.available_width() - super::PAGE_MIN_WIDTH,
    );
    let panel = egui::Panel::right("now-playing-panel")
        .resizable(true)
        .default_size(chosen)
        .size_range(fit.range)
        .show_separator_line(false)
        .frame(Frame::new().fill(palette.window).inner_margin(Margin {
            left: 0,
            right: theme::SHELL_GAP,
            top: 0,
            bottom: 0,
        }));
    let response = panel.show(ui, |ui| {
        Frame::new()
            .fill(palette.panel)
            .corner_radius(CornerRadius::same(theme::RADIUS))
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                super::transition::panel(ui, "now_playing", app.budget);
                ui.set_min_size(ui.available_size());

                // Header: playing context / album title + close button.
                let header_title = if !now.album_name.is_empty() {
                    now.album_name.as_str()
                } else {
                    now.title.as_str()
                };
                let (_, close) = egui::Sides::new().shrink_left().show(
                    ui,
                    |ui| {
                        let resp = ellipsis_label(
                            ui,
                            header_title,
                            theme::bold(15.0),
                            palette.text,
                            (ui.available_width() - 32.0).max(60.0),
                        );
                        if let Some(album_id) = now.album_id.as_ref()
                            && resp.interact(Sense::click()).clicked()
                        {
                            app.actions
                                .push(Action::Open(Page::Album(album_id.clone())));
                        }
                    },
                    |ui| {
                        theme::icon_button(
                            ui,
                            Icon::X,
                            17.0,
                            palette.secondary,
                            palette.text,
                            &gettext(locale, "Close"),
                        )
                        .clicked()
                    },
                );
                if close {
                    app.actions.push(Action::ToggleNowPlayingPanel);
                }
                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .id_salt("now-playing-view-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 14.0;
                        let card_w = ui.available_width().max(180.0);

                        // 1. Large square 1:1 album artwork (8px radius).
                        let (art_rect, art_resp) =
                            ui.allocate_exact_size(Vec2::splat(card_w), Sense::click());
                        let art_url = now.art_url.as_deref().or(now.art_small.as_deref());
                        widgets::paint_cover(
                            ui,
                            &palette,
                            art_url,
                            art_rect,
                            8.0,
                            Icon::Music,
                            Some(app.backend.art()),
                        );
                        if art_resp.clicked() {
                            if let Some(album_id) = now.album_id.as_ref() {
                                app.actions
                                    .push(Action::Open(Page::Album(album_id.clone())));
                            } else if let Some(show_id) = now.show_id.as_ref() {
                                app.actions.push(Action::Open(Page::Show(show_id.clone())));
                            }
                        }

                        // 2. Track title, artists, and Like/Save toggle.
                        let saved = app.is_saved(&now.uri).unwrap_or(false);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                let text_w = (card_w - 40.0).max(80.0);
                                let title_resp = ellipsis_label(
                                    ui,
                                    &now.title,
                                    theme::bold(20.0),
                                    palette.text,
                                    text_w,
                                );
                                if let Some(album_id) = now.album_id.as_ref()
                                    && title_resp.interact(Sense::click()).clicked()
                                {
                                    app.actions
                                        .push(Action::Open(Page::Album(album_id.clone())));
                                }
                                let artist_resp = ellipsis_label(
                                    ui,
                                    &now.subtitle,
                                    theme::regular(14.0),
                                    palette.secondary,
                                    text_w,
                                );
                                if let Some(artist_id) = now
                                    .artists
                                    .first()
                                    .and_then(|a| a.id.as_deref())
                                    .filter(|id| !id.is_empty())
                                    && artist_resp.interact(Sense::click()).clicked()
                                {
                                    app.actions
                                        .push(Action::Open(Page::Artist(artist_id.to_string())));
                                }
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (icon, color, tip) = if saved {
                                    (
                                        Icon::Check,
                                        palette.accent,
                                        gettext(locale, "Remove from Liked Songs"),
                                    )
                                } else {
                                    (
                                        Icon::Plus,
                                        palette.secondary,
                                        gettext(locale, "Save to Liked Songs"),
                                    )
                                };
                                if theme::icon_button(
                                    ui,
                                    icon,
                                    18.0,
                                    color,
                                    if saved {
                                        palette.accent_hover
                                    } else {
                                        palette.text
                                    },
                                    &tip,
                                )
                                .clicked()
                                {
                                    app.actions.push(Action::ToggleSaved(now.uri.clone()));
                                }
                            });
                        });

                        // 3. Lyrics preview card ("Предпросмотр текста").
                        lyrics_preview_card(app, ui, &now.uri, now.position_ms, now.duration_ms);

                        // 4. About the artist card ("Об исполнителе").
                        if let Some(artist_ref) = now.artists.first()
                            && let Some(artist_id) =
                                artist_ref.id.as_deref().filter(|id| !id.is_empty())
                        {
                            about_artist_card(app, ui, artist_id, &artist_ref.name);
                        }

                        // 5. Credits card ("Сведения").
                        credits_card(app, ui, &now);

                        // 6. Next in queue card.
                        next_in_queue_card(app, ui);

                        ui.add_space(8.0);
                    });
            });
    });
    let width = response.response.rect.width();
    // The Queue can be wider. Only an intentional drag changes its saved width.
    if (width - app.settings.queue_width).abs() > 1.0
        && super::panel_dragged(ui, "now-playing-panel")
    {
        app.settings.queue_width = width;
        app.actions.push(Action::SettingsChanged);
    }
}

fn lyrics_background(palette: &Palette, tint: Option<Color32>) -> Color32 {
    tint.map_or(palette.surface, |tint| {
        super::blend(palette.surface, tint, 0.12)
    })
}

fn lyrics_preview_card(
    app: &mut App,
    ui: &mut egui::Ui,
    track_uri: &str,
    position_ms: u32,
    duration_ms: u32,
) {
    // Never render or seek against stale lyrics from the previous track.
    if app.lyrics_uri.as_deref() != Some(track_uri) {
        return;
    }
    let Loadable::Loaded(Some(lyrics)) = &app.lyrics else {
        return;
    };
    if lyrics.lines.is_empty() {
        return;
    }
    let active = lyrics.active_line(position_ms);
    let palette = app.palette;
    let locale = app.locale;
    let tint_bg = lyrics_background(&palette, app.now_playing_tint());
    let mut open = false;
    let mut seek = None;
    // Register the background before the lines. A click target added to the
    // finished frame would cover the individual timestamps and the Show button.
    let card = ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(("lyrics-preview", track_uri))
            .sense(Sense::click()),
        |ui| {
            Frame::new()
                .fill(tint_bg)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::Sides::new().shrink_left().show(
                        ui,
                        |ui| {
                            theme::text(
                                ui,
                                gettext(locale, "Lyrics"),
                                theme::bold(14.0),
                                palette.text,
                            );
                        },
                        |ui| {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                &gettext(locale, "Show"),
                                false,
                            )
                            .clicked()
                            {
                                open = true;
                            }
                        },
                    );
                    ui.add_space(10.0);
                    for (index, line) in lyrics
                        .lines
                        .iter()
                        .enumerate()
                        .skip(active.unwrap_or(0))
                        .take(4)
                    {
                        let base_color = if Some(index) == active {
                            palette.text
                        } else {
                            palette.secondary
                        };
                        let timestamp = line
                            .at_ms
                            .filter(|&ms| lyrics.synced && (duration_ms == 0 || ms <= duration_ms));
                        let resp = ui.add(
                            egui::Label::new(
                                egui::RichText::new(&line.text)
                                    .font(theme::bold(17.0))
                                    .color(base_color),
                            )
                            .wrap()
                            .sense(Sense::click()),
                        );
                        resp.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                ui.is_enabled(),
                                &line.text,
                            )
                        });
                        theme::focus_ring(ui, &resp);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            seek = timestamp;
                            open = timestamp.is_none();
                        }
                        ui.add_space(4.0);
                    }
                });
        },
    );
    card.response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, gettext(locale, "Show the lyrics"))
    });
    theme::focus_ring(ui, &card.response);
    if let Some(at) = seek {
        app.actions.push(Action::SeekTrack {
            uri: track_uri.to_owned(),
            at,
            target: app.target(),
        });
    } else if open || card.response.clicked() {
        app.actions.push(Action::ToggleLyricsPanel);
    }
}

fn about_artist_card(app: &mut App, ui: &mut egui::Ui, artist_id: &str, artist_name: &str) {
    let palette = app.palette;
    let locale = app.locale;
    let known = app.known_artist(artist_id);
    let image = known
        .as_ref()
        .and_then(|artist| pick_image(&artist.images, 300));
    let followers = known
        .as_ref()
        .and_then(|artist| artist.followers.as_ref().map(|f| f.total));

    let frame = Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            let w = ui.available_width();
            if let Some(url) = image {
                let (img_rect, _) = ui.allocate_exact_size(vec2(w, 160.0), Sense::hover());
                widgets::paint_cover(
                    ui,
                    &palette,
                    Some(url),
                    img_rect,
                    8.0,
                    Icon::User,
                    Some(app.backend.art()),
                );
                // Top scrim with "About the artist" label.
                widgets::paint_vertical_gradient(
                    ui,
                    Rect::from_min_size(img_rect.min, vec2(w, 60.0)),
                    Color32::from_black_alpha(160),
                    Color32::TRANSPARENT,
                );
                ui.painter().text(
                    img_rect.min + vec2(14.0, 14.0),
                    egui::Align2::LEFT_TOP,
                    gettext(locale, "About the artist"),
                    theme::bold(14.0),
                    Color32::WHITE,
                );
            }
            Frame::new().inner_margin(Margin::same(14)).show(ui, |ui| {
                ui.set_width((w - 28.0).max(80.0));
                theme::text(ui, artist_name, theme::bold(16.0), palette.text);
                if let Some(total) = followers
                    && total > 0
                {
                    ui.add_space(4.0);
                    theme::text(
                        ui,
                        ngettext(
                            locale,
                            "{count} follower",
                            "{count} followers",
                            u32::try_from(total).unwrap_or(u32::MAX),
                        )
                        .replace("{count}", &crate::util::format_count(total)),
                        theme::regular(13.0),
                        palette.secondary,
                    );
                }
            });
        });
    let artist = frame
        .response
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    artist.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, artist_name));
    theme::focus_ring(ui, &artist);
    if artist.clicked() {
        app.actions
            .push(Action::Open(Page::Artist(artist_id.to_string())));
    }
}

fn credits_card(app: &mut App, ui: &mut egui::Ui, now: &crate::app::NowPlaying) {
    if now.artists.is_empty() && now.album_name.is_empty() {
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    let title = gettext(locale, "Credits");
    let main_artist_role = gettext(locale, "Main Artist");
    let album_role = gettext(locale, "Album");

    Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            theme::text(ui, title, theme::bold(14.0), palette.text);
            ui.add_space(10.0);

            for artist in now.artists.iter().take(3) {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    if let Some(id) = artist.id.as_deref().filter(|id| !id.is_empty()) {
                        if theme::link(ui, &artist.name, theme::medium(14.0), palette.text)
                            .clicked()
                        {
                            app.actions.push(Action::Open(Page::Artist(id.to_string())));
                        }
                    } else {
                        theme::text(ui, &artist.name, theme::medium(14.0), palette.text);
                    }
                    theme::text(
                        ui,
                        main_artist_role.as_ref(),
                        theme::regular(12.0),
                        palette.secondary,
                    );
                });
                ui.add_space(6.0);
            }

            if !now.album_name.is_empty() {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    if let Some(album_id) = now.album_id.as_deref().filter(|id| !id.is_empty()) {
                        if theme::link(ui, &now.album_name, theme::medium(13.5), palette.text)
                            .clicked()
                        {
                            app.actions
                                .push(Action::Open(Page::Album(album_id.to_string())));
                        }
                    } else {
                        theme::text(ui, &now.album_name, theme::medium(13.5), palette.text);
                    }
                    theme::text(ui, album_role, theme::regular(12.0), palette.secondary);
                });
            }
        });
}

fn next_in_queue_card(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let next = app.queue.get().and_then(|queue| queue.queue.first());
    let Some(item) = next else {
        return;
    };
    let mut open_queue = false;
    let mut play_next = false;
    Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    theme::text(
                        ui,
                        gettext(locale, "Next in queue"),
                        theme::bold(14.0),
                        palette.text,
                    );
                },
                |ui| {
                    if theme::link(
                        ui,
                        gettext(locale, "Open queue"),
                        theme::semibold(12.5),
                        palette.secondary,
                    )
                    .clicked()
                    {
                        open_queue = true;
                    }
                },
            );
            ui.add_space(10.0);
            let row = ui.horizontal(|ui| {
                let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                let url = item.image(app.art_px(44.0));
                widgets::paint_cover(
                    ui,
                    &palette,
                    url,
                    art_rect,
                    4.0,
                    Icon::Music,
                    Some(app.backend.art()),
                );
                ui.add_space(6.0);
                let text_w = (ui.available_width() - 4.0).max(60.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ellipsis_label(ui, item.name(), theme::medium(14.0), palette.text, text_w);
                    ellipsis_label(
                        ui,
                        &item.subtitle(),
                        theme::regular(12.5),
                        palette.secondary,
                        text_w,
                    );
                });
            });
            let play = row.response.interact(Sense::click());
            play.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    ui.is_enabled(),
                    gettext(locale, "Play {name}").replace("{name}", item.name()),
                )
            });
            theme::focus_ring(ui, &play);
            play_next = play.clicked();
        });
    if open_queue {
        app.actions.push(Action::ToggleQueuePanel);
    } else if play_next {
        app.actions.push(Action::PlayFromRow {
            context: crate::model::RowContext::Queue,
            uri: item.uri().to_owned(),
            index: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lyrics_keep_contrast_on_both_base_themes() {
        let luminance = |color| {
            let c = egui::Rgba::from(color);
            0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
        };
        for palette in [Palette::dark(), Palette::light()] {
            for artwork in [
                None,
                Some([0; 3]),
                Some([255; 3]),
                Some([0, 255, 0]),
                Some([255, 255, 0]),
                Some([0, 0, 255]),
            ] {
                let bg = lyrics_background(&palette, artwork.map(|rgb| palette.tint_from_art(rgb)));
                for text in [palette.text, palette.secondary] {
                    let a = luminance(text);
                    let b = luminance(bg);
                    let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(ratio >= 4.5, "{text:?} on {bg:?} has contrast {ratio}");
                }
            }
        }
    }
}
