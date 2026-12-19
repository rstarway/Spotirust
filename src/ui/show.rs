//! Podcast pages and episode rows.

use egui::{CornerRadius, Layout, Rect, Sense, UiBuilder, Vec2, pos2, vec2};

use crate::api::models::{Episode, PlayableItem, Show, pick_image};
use crate::app::App;
use crate::i18n::{gettext, ngettext};
use crate::model::{Action, Loadable, Page};
use crate::theme::{self, Icon};
use crate::util;

use super::collection::{Hero, HeroArt, hero, hero_images, refresh_menu_item};
use super::widgets;

pub const EPISODE_ROW_HEIGHT: f32 = 128.0;
/// The cover of an episode row.
const EPISODE_ART: f32 = 96.0;

pub fn show(app: &mut App, ui: &mut egui::Ui, id: &str) {
    if !app.show_pages.contains_key(id) {
        app.ensure_loaded(Page::Show(id.to_string()));
    }
    let Some(page) = app.show_pages.remove(id) else {
        return;
    };
    let preview = super::loading_preview(ui.ctx(), id, &page.show, || app.known_show(id).cloned());
    let palette = app.palette;
    let locale = app.locale;
    match &page.show {
        Loadable::Loaded(show) => {
            show_hero(app, ui, show, preview.as_deref());
            show_actions(
                app,
                ui,
                show,
                page.episodes.items.first(),
                page.episodes.loading,
            );
            if !show.description.is_empty() {
                theme::section_title(ui, &palette, &gettext(locale, "About"));
                ui.add_space(4.0);
                let description = util::strip_html(&show.description);
                let galley = crate::bidi::layout(
                    ui.painter(),
                    &description,
                    theme::regular(13.5),
                    palette.secondary,
                    ui.available_width(),
                    usize::MAX,
                    None,
                );
                ui.add(egui::Label::new(galley));
                ui.add_space(16.0);
            }
            theme::section_title(ui, &palette, &gettext(locale, "All episodes"));
            ui.add_space(6.0);
            let episodes = &page.episodes.items;
            let show_image = pick_image(&show.images, app.art_px(EPISODE_ART));
            if episodes.is_empty() && !app.network_reachable {
                widgets::empty_state(
                    ui,
                    &palette,
                    Icon::WifiOff,
                    &gettext(locale, "You're offline"),
                    &gettext(
                        locale,
                        "Spotifast will reconnect automatically when your connection returns.",
                    ),
                );
            } else {
                let render_episodes = |ui: &mut egui::Ui, app: &mut App| {
                    widgets::virtual_rows(ui, episodes.len(), EPISODE_ROW_HEIGHT, |ui, index| {
                        episode_row(app, ui, &episodes[index], show_image);
                    });
                };
                if !app.network_reachable {
                    ui.add_enabled_ui(false, |ui| {
                        ui.multiply_opacity(0.55);
                        render_episodes(ui, app);
                    });
                } else {
                    render_episodes(ui, app);
                }
                if page.episodes.loading {
                    widgets::loading_row(ui, &palette, app.locale);
                }
                if let Some(error) = &page.episodes.error {
                    widgets::error_row(ui, app, error, Some(Page::Show(id.to_string())));
                }
                widgets::load_more_when_near_end(
                    ui,
                    app,
                    Page::Show(id.to_string()),
                    page.episodes.error.is_none() && page.episodes.can_load_more(),
                );
            }
        }
        Loadable::Loading | Loadable::NotLoaded => {
            if let Some(show) = &preview {
                show_hero(app, ui, show, None);
            } else {
                ui.add_space(40.0);
            }
            if !app.network_reachable {
                widgets::empty_state(
                    ui,
                    &palette,
                    Icon::WifiOff,
                    &gettext(app.locale, "You're offline"),
                    &gettext(
                        app.locale,
                        "Spotifast will reconnect automatically when your connection returns.",
                    ),
                );
            } else {
                if let Some(show) = &preview {
                    ui.add_enabled_ui(false, |ui| {
                        show_actions(app, ui, show, None, true);
                    });
                }
                widgets::skeleton_rows(ui, &palette, app.locale, app.budget, 6);
            }
        }
        Loadable::Failed(error) => {
            if let Some(show) = &preview {
                show_hero(app, ui, show, None);
            } else {
                ui.add_space(40.0);
            }
            if !app.network_reachable
                || error.contains("network error")
                || error.contains("Network connection error")
            {
                widgets::empty_state(
                    ui,
                    &palette,
                    Icon::WifiOff,
                    &gettext(app.locale, "You're offline"),
                    &gettext(
                        app.locale,
                        "Spotifast will reconnect automatically when your connection returns.",
                    ),
                );
            } else {
                if let Some(show) = &preview {
                    ui.add_enabled_ui(false, |ui| {
                        show_actions(app, ui, show, None, true);
                    });
                }
                widgets::error_row(ui, app, error, Some(Page::Show(id.to_string())));
            }
        }
    }
    app.show_pages.insert(id.to_string(), page);
}

fn show_hero(app: &mut App, ui: &mut egui::Ui, show: &Show, preview: Option<&Show>) {
    let locale = app.locale;
    let mut byline = vec![(show.publisher.clone(), None)];
    if let Some(total) = show.total_episodes {
        byline.push((
            ngettext(
                locale,
                // Translators: {count} is the number of episodes of a podcast.
                "{count} episode",
                "{count} episodes",
                total,
            )
            .replace("{count}", &total.to_string()),
            None,
        ));
    }
    let images = hero_images(
        &show.images,
        preview.map(|show| show.images.as_slice()),
        false,
        HeroArt::of(app),
    );
    hero(
        app,
        ui,
        Hero {
            images,
            liked: false,
            kind: gettext(locale, "Podcast"),
            title: &show.name,
            description: None,
            byline,
            byline_tooltip: None,
            avatar: None,
            round: false,
        },
    );
}

fn show_actions(
    app: &mut App,
    ui: &mut egui::Ui,
    show: &Show,
    latest: Option<&Episode>,
    refreshing: bool,
) {
    let palette = app.palette;
    let locale = app.locale;
    let saved = app.is_saved(&show.uri).unwrap_or(false);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        if let Some(latest) = latest {
            if app.play_pending(&latest.uri) {
                theme::circle_spinner(
                    ui,
                    56.0,
                    palette.accent,
                    palette.on_accent,
                    &gettext(locale, "Starting…"),
                );
            } else if theme::circle_button(
                ui,
                Icon::PlayFilled,
                56.0,
                palette.accent,
                palette.accent_hover,
                palette.on_accent,
                &gettext(locale, "Play latest episode"),
            )
            .clicked()
            {
                app.actions.push(Action::PlayEpisode {
                    uri: latest.uri.clone(),
                    resume_ms: latest.resume_ms(),
                });
            }
        }
        let (icon, color, tooltip) = if saved {
            (
                Icon::CircleCheck,
                palette.accent,
                gettext(locale, "Remove from Your Library"),
            )
        } else {
            (
                Icon::CirclePlus,
                palette.secondary,
                gettext(locale, "Follow podcast"),
            )
        };
        if theme::icon_button(ui, icon, 26.0, color, palette.text, &tooltip).clicked() {
            app.actions.push(Action::ToggleSaved(show.uri.clone()));
        }
        let more = theme::icon_button(
            ui,
            Icon::Ellipsis,
            26.0,
            palette.secondary,
            palette.text,
            &gettext(locale, "More"),
        );
        fastframe_ui::Menu::new().show(&more, |ui| {
            widgets::context_menu_items(ui, app, &show.uri, &show.name, None);
            if app.network_reachable {
                widgets::menu_separator(ui, &palette);
                refresh_menu_item(app, ui, &Page::Show(show.id.clone()), refreshing);
            }
        });
    });
    ui.add_space(16.0);
}

/// One episode with its description, date, length, and progress.
pub fn episode_row(
    app: &mut App,
    ui: &mut egui::Ui,
    episode: &Episode,
    fallback_image: Option<&str>,
) {
    let palette = app.palette;
    let locale = app.locale;
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), EPISODE_ROW_HEIGHT),
        Sense::click(),
    );
    if !ui.is_rect_visible(rect) {
        return;
    }
    let hovered = ui.rect_contains_pointer(rect);
    if hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            palette
                .surface_hover
                .gamma_multiply(if palette.dark { 0.7 } else { 1.0 }),
        );
    }
    let inner = rect.shrink2(vec2(12.0, 12.0));
    let mut text_left = inner.left();
    if inner.width() >= 264.0 {
        let size = (inner.width() - 208.0).min(EPISODE_ART);
        let cover_rect = Rect::from_min_size(inner.min, Vec2::splat(size));
        let image = pick_image(&episode.images, app.art_px(size)).or(fallback_image);
        widgets::paint_cover(
            ui,
            &palette,
            image,
            cover_rect,
            6.0,
            Icon::Mic,
            Some(app.backend.art()),
        );
        text_left = cover_rect.right() + 16.0;
    }
    let text_rect = Rect::from_min_max(pos2(text_left, inner.top()), inner.max);
    let painter = ui.painter().with_clip_rect(text_rect);
    let now_playing = app.playback_snapshot();
    let is_current = now_playing
        .as_ref()
        .is_some_and(|now| now.uri == episode.uri);
    let title_color = if is_current {
        palette.accent
    } else {
        palette.text
    };
    crate::bidi::paint_fitted_line(
        &painter,
        text_rect,
        text_rect.top() + 10.0,
        &episode.name,
        theme::semibold(15.0),
        title_color,
    );
    let description = util::strip_html(&episode.description);
    let description_galley = crate::bidi::layout(
        ui.painter(),
        &description,
        theme::regular(12.5),
        palette.secondary,
        text_rect.width(),
        2,
        Some(crate::bidi::ELLIPSIS),
    );
    let description_rect = Rect::from_min_size(
        pos2(text_left, text_rect.top() + 26.0),
        vec2(text_rect.width(), 34.0),
    );
    ui.painter().with_clip_rect(description_rect).galley(
        crate::bidi::galley_pos(description_rect, &description_galley),
        description_galley,
        palette.secondary,
    );

    // Footer: play, date, duration, progress.
    let footer_y = inner.bottom() - 16.0;
    let button = Rect::from_center_size(pos2(text_left + 16.0, footer_y), Vec2::splat(32.0));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(button)
            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    let playing_here = is_current && now_playing.as_ref().is_some_and(|now| now.playing);
    let icon = if playing_here {
        Icon::PauseFilled
    } else {
        Icon::PlayFilled
    };
    if app.play_pending(&episode.uri) {
        theme::circle_spinner(
            &mut child,
            32.0,
            palette.text,
            palette.window,
            &gettext(locale, "Starting…"),
        );
    } else if theme::circle_button(
        &mut child,
        icon,
        32.0,
        palette.text,
        palette.text_hover(),
        palette.window,
        &if playing_here {
            gettext(locale, "Pause {name}")
        } else {
            gettext(locale, "Play {name}")
        }
        .replace("{name}", &episode.name),
    )
    .clicked()
    {
        if is_current {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayEpisode {
                uri: episode.uri.clone(),
                resume_ms: episode.resume_ms(),
            });
        }
    }
    let more_rect = Rect::from_center_size(pos2(inner.right() - 16.0, footer_y), Vec2::splat(32.0));
    let meta = Rect::from_min_max(
        pos2(button.right() + 10.0, button.top()),
        pos2(more_rect.left() - 10.0, button.bottom()),
    );
    if meta.is_positive() {
        episode_metadata(app, ui, episode, meta);
    }
    let mut more_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(more_rect)
            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    let more = theme::icon_button(
        &mut more_ui,
        Icon::Ellipsis,
        18.0,
        palette.secondary,
        palette.text,
        &gettext(locale, "More"),
    );
    ui.ctx().accesskit_node_builder(more.id, |node| {
        node.set_label(format!("{} · {}", gettext(locale, "More"), episode.name));
    });
    let mut menu = |ui: &mut fastframe_ui::MenuUi<'_>| {
        let item = PlayableItem::Episode(episode.clone());
        widgets::item_menu(ui, app, &item, None, None);
    };
    fastframe_ui::Menu::new()
        .id(more.id.with(&episode.uri))
        .show(&more, &mut menu);
    fastframe_ui::Menu::new()
        .id(response.id.with(&episode.uri))
        .show_context(&response, menu);
    if response.double_clicked() {
        app.actions.push(Action::PlayEpisode {
            uri: episode.uri.clone(),
            resume_ms: episode.resume_ms(),
        });
    }
}

/// Keep the duration readable before adding a release date or a progress bar.
/// The overflow menu owns a separate column even in the narrowest layout.
fn episode_metadata(app: &App, ui: &egui::Ui, episode: &Episode, rect: Rect) {
    let palette = app.palette;
    let locale = app.locale;
    let painter = ui.painter().with_clip_rect(rect);
    let resume = episode.resume_point.as_ref();
    let played = resume.is_some_and(|p| p.fully_played);
    let elapsed = resume.map_or(0, |p| p.resume_position_ms);
    let in_progress = !played && elapsed > 0 && episode.duration_ms > 0;
    let duration = if in_progress {
        // Translators: {duration} is the time left in an episode, such as "12 min".
        gettext(locale, "{duration} left").replace(
            "{duration}",
            &util::format_episode_ms(locale, episode.duration_ms.saturating_sub(elapsed)),
        )
    } else {
        util::format_episode_ms(locale, episode.duration_ms)
    };
    let reserve = if played {
        24.0
    } else if in_progress {
        36.0
    } else {
        0.0
    };
    let width = (rect.width() - reserve).max(1.0);
    let label = |text: &str| {
        crate::bidi::layout_line(&painter, text, theme::regular(12.5), palette.secondary)
    };
    let meta = episode
        .release_date
        .as_deref()
        .map(|date| label(&format!("{} • {duration}", util::format_date(locale, date))))
        .filter(|galley| galley.size().x <= width)
        .unwrap_or_else(|| {
            crate::bidi::layout(
                &painter,
                &duration,
                theme::regular(12.5),
                palette.secondary,
                width,
                1,
                Some(crate::bidi::ELLIPSIS),
            )
        });
    let y = rect.center().y;
    let x = rect.left() + meta.size().x + 8.0;
    painter.galley(
        pos2(rect.left(), y - meta.size().y / 2.0),
        meta,
        palette.secondary,
    );
    let room = rect.right() - x;
    if played && room >= 14.0 {
        let check = Rect::from_center_size(pos2(x + 7.0, y), Vec2::splat(14.0));
        Icon::CircleCheck
            .image(palette.accent, 14.0)
            .paint_at(ui, check);
        let done = label(&gettext(locale, "Played"));
        if done.size().x + 20.0 <= room {
            painter.galley(
                pos2(x + 20.0, y - done.size().y / 2.0),
                done,
                palette.secondary,
            );
        }
    } else if in_progress && room >= 24.0 {
        let bar = Rect::from_min_size(pos2(x, y - 2.0), vec2(room.min(72.0), 4.0));
        painter.rect_filled(bar, 2.0, palette.surface_active);
        let fraction = (elapsed as f32 / episode.duration_ms as f32).min(1.0);
        let filled = Rect::from_min_size(bar.min, vec2(bar.width() * fraction, 4.0));
        painter.rect_filled(filled, 2.0, palette.accent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_app() -> App {
        let root = std::env::temp_dir().join(format!(
            "spotifast-show-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        App::new(
            &crate::backend::Waker::default(),
            crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            crate::settings::Settings::default(),
            crate::app::AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        )
    }

    /// A podcast's More menu offers the playlist page's Refresh, which
    /// reloads the podcast, and reads Refreshing… while it loads.
    #[test]
    fn podcast_more_menu_refreshes_the_podcast() {
        let show = Show {
            id: "sh1".into(),
            uri: "spotify:show:sh1".into(),
            name: "Rework".into(),
            ..Show::default()
        };
        for refreshing in [false, true] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let mut app = test_app();
            let mut frame = |events| {
                app.actions.clear();
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(800.0, 520.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| show_actions(&mut app, ui, &show, None, refreshing),
                );
                output.textures_delta.clear();
                (
                    output.platform_output.accesskit_update.unwrap(),
                    std::mem::take(&mut app.actions),
                )
            };
            let locate = |tree: &egui::accesskit::TreeUpdate, label: &str| {
                let (_, node) = tree
                    .nodes
                    .iter()
                    .find(|(_, n)| n.label() == Some(label))
                    .unwrap_or_else(|| panic!("missing {label}"));
                let b = node.bounds().unwrap();
                (
                    node.is_disabled(),
                    pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32),
                )
            };
            let click = |pos| {
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]
            };
            frame(vec![]);
            let (closed, _) = frame(vec![]);
            let (_, more) = locate(&closed, "More");
            frame(click(more));
            let (open, _) = frame(vec![]);
            if refreshing {
                let (disabled, _) = locate(&open, "Refreshing…");
                assert!(disabled, "no second refresh while one loads");
                continue;
            }
            let (disabled, refresh) = locate(&open, "Refresh");
            assert!(!disabled);
            let (_, actions) = frame(click(refresh));
            assert!(
                actions
                    .iter()
                    .any(|action| matches!(action, Action::Reload(Page::Show(id)) if id == "sh1")),
                "Refresh reloads the podcast: {actions:?}"
            );
        }
    }
}
