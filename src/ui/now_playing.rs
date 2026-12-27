//! Official Spotify Desktop style right-hand "Now Playing View" panel:
//! large square artwork, track/artist header with save toggle, live lyrics
//! preview card, about-the-artist card, and next-in-queue preview.

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, Sense, Vec2, vec2};

use crate::api::models::pick_image;
use crate::app::{App, NowPlaying};
use crate::i18n::{Locale, gettext, pgettext};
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
    ui.allocate_ui_with_layout(
        vec2(max_width, font.size * 1.25),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(max_width);
            ui.add(
                egui::Label::new(egui::RichText::new(text).font(font).color(color))
                    .truncate()
                    .selectable(false),
            )
        },
    )
    .inner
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

const RAIL: f32 = 32.0;
const REVEAL: f32 = 12.0;
const SLIDE_DURATION: f64 = 0.20;

pub(super) fn collapsed_rail(app: &mut App, ui: &mut egui::Ui) {
    // A hidden automatic panel must not cost any horizontal space.
    let room = ui.available_width() - super::PAGE_MIN_WIDTH - f32::from(theme::SHELL_GAP);
    if app.now_playing_open != Some(false) || room < RAIL || matches!(app.page(), Page::Settings) {
        return;
    }
    let Some(now) = app.playback_snapshot() else {
        return;
    };
    let palette = app.palette;
    let id = egui::Id::unique("reopen-now-playing");
    let last = ui.ctx().read_response(id);
    // After PointerGone egui can still report a hit at the last position.
    let active = last
        .as_ref()
        .is_some_and(|r| r.hover_pos().is_some() || r.has_focus());
    // A previous hover must not widen a freshly collapsed panel. Snap the
    // animation state too when motion is disabled, so it cannot resume later.
    let animate = last.is_some()
        && app.budget == crate::power::Budget::Normal
        && !crate::motion::reduced(ui.ctx());
    let progress =
        ui.ctx()
            .animate_bool_with_time(id.with("hover"), active, if animate { 0.27 } else { 0.0 });
    // Symmetric easing keeps the position continuous on a quick reversal.
    let reveal = egui::emath::easing::quadratic_in_out(progress);
    let width = (RAIL + REVEAL * reveal).min(room);
    egui::Panel::right("now-playing-rail")
        .exact_size(width + f32::from(theme::SHELL_GAP))
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(palette.window).inner_margin(Margin {
            right: theme::SHELL_GAP,
            ..Default::default()
        }))
        .show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            ui.set_min_size(rect.size());
            let response = ui
                .interact(rect, id, Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    true,
                    gettext(app.locale, "Now playing"),
                )
            });
            ui.painter()
                .rect_filled(rect, CornerRadius::same(theme::RADIUS), palette.panel);
            let center = egui::pos2(rect.center().x, rect.top() + 26.0);
            Icon::ChevronLeft
                .image(
                    if active {
                        palette.text
                    } else {
                        palette.secondary
                    },
                    18.0,
                )
                .paint_at(ui, Rect::from_center_size(center, Vec2::splat(18.0)));
            if reveal > 0.0 && rect.height() > 100.0 {
                let artwork = Rect::from_center_size(center + vec2(0.0, 42.0), Vec2::splat(28.0));
                let mut preview = ui.new_child(egui::UiBuilder::new().max_rect(artwork));
                preview.multiply_opacity(reveal);
                widgets::paint_cover(
                    &preview,
                    &palette,
                    now.art_small.as_deref().or(now.art_url.as_deref()),
                    artwork,
                    4.0,
                    Icon::Music,
                    Some(app.backend.art()),
                );
            }
            theme::focus_ring(ui, &response);
            if response.clicked() {
                app.actions.push(Action::ToggleNowPlayingPanel);
            }
        });
}

#[derive(Clone, Copy)]
struct Entry {
    start: f64,
    frame: u64,
}

pub(crate) fn begin_open(ctx: &egui::Context) {
    let entry = Entry {
        start: ctx.input(|i| i.time),
        frame: ctx.cumulative_frame_nr(),
    };
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("now-playing-open-time"), entry));
}

fn entry_offset(ctx: &egui::Context, budget: crate::power::Budget, width: f32) -> f32 {
    let id = egui::Id::unique("now-playing-open-time");
    let Some(entry) = ctx.data(|d| d.get_temp::<Entry>(id)) else {
        return 0.0;
    };
    let frame = ctx.cumulative_frame_nr();
    let elapsed = ctx.input(|i| i.time) - entry.start;
    if budget != crate::power::Budget::Normal
        || crate::motion::reduced(ctx)
        || frame.saturating_sub(entry.frame) > 1
        || !(0.0..SLIDE_DURATION).contains(&elapsed)
    {
        ctx.data_mut(|d| d.remove::<Entry>(id));
        return 0.0;
    }
    ctx.data_mut(|d| d.insert_temp(id, Entry { frame, ..entry }));
    ctx.request_repaint();
    // Fit the recorded 420-point panel trajectory (docs/desktop-motion.md).
    // The squared remainder brings velocity to zero at the end of the slide.
    let t = (elapsed / SLIDE_DURATION) as f32;
    width * (1.0 - t).powi(2) * (1.0 - 1.27 * t + 1.15 * t * t)
}

pub(super) fn item_destination(now: &NowPlaying) -> Option<Action> {
    if now.is_episode {
        widgets::episode_destination(now.show_id.as_deref(), &now.uri)
    } else {
        now.album_id
            .as_ref()
            .filter(|id| !id.is_empty())
            .map(|id| Action::Open(Page::Album(id.clone())))
    }
}

/// A local file URI can contain the file owner’s private metadata.
pub(super) fn supports_item_actions(uri: &str) -> bool {
    uri.strip_prefix("spotify:track:")
        .or_else(|| uri.strip_prefix("spotify:episode:"))
        .is_some_and(crate::link::is_id)
}

#[derive(Clone, Copy, Debug, Hash)]
enum TitleSlot {
    Source,
    Item,
}

#[derive(Clone, Copy)]
struct TitleScroll {
    owner: egui::Id,
    start: f64,
    frame: u64,
}

/// Scroll once per hover or keyboard focus. Keep two clocks for the entire
/// panel so a long listening session never accumulates per-song timers.
fn title_offset(
    ctx: &egui::Context,
    slot: TitleSlot,
    owner: egui::Id,
    overflow: f32,
    active: bool,
) -> f32 {
    const DELAY: f64 = 0.55;
    const SPEED: f32 = 44.0;
    let id = egui::Id::unique("now-playing-title-scroll").with(slot);
    if !active || overflow <= 0.0 {
        ctx.data_mut(|d| d.remove::<TitleScroll>(id));
        return 0.0;
    }
    let time = ctx.input(|i| i.time);
    let frame = ctx.cumulative_frame_nr();
    let elapsed = ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_insert_with(id, || TitleScroll {
            owner,
            start: time,
            frame,
        });
        if owner != state.owner || frame.saturating_sub(state.frame) > 1 {
            state.owner = owner;
            state.start = time;
        }
        state.frame = frame;
        time - state.start - DELAY
    });
    if elapsed < 0.0 {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(-elapsed));
        return 0.0;
    }
    let distance = elapsed as f32 * SPEED;
    if distance < overflow {
        ctx.request_repaint();
    }
    distance.min(overflow)
}

/// Move only the ink. The accessible name, click target and neighboring
/// controls keep their original bounds for the whole gesture.
fn panel_title(
    app: &App,
    ui: &mut egui::Ui,
    slot: TitleSlot,
    text: &str,
    font: egui::FontId,
    link: bool,
) -> egui::Response {
    let (sense, role) = if link {
        (Sense::click(), egui::Role::Link)
    } else {
        (Sense::hover(), egui::Role::Label)
    };
    let palette = app.palette;
    let width = ui.available_width().max(1.0);
    // Keep malformed multiline metadata and very long local paths bounded.
    let movable = text.len() <= 1024 && !text.contains(['\n', '\r']);
    let galley = if movable {
        crate::bidi::layout_line(ui.painter(), text, font, palette.text)
    } else {
        crate::bidi::layout(
            ui.painter(),
            text,
            font,
            palette.text,
            width,
            1,
            Some(crate::bidi::ELLIPSIS),
        )
    };
    let size = galley.size();
    let (rect, mut response) = ui.allocate_exact_size(vec2(size.x.min(width), size.y), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(role, ui.is_enabled(), text));
    let overflow = (size.x - width).max(0.0);
    let animate = movable
        && overflow > 0.0
        && app.budget == crate::power::Budget::Normal
        && ui.is_rect_visible(rect)
        && !crate::motion::reduced(ui.ctx());
    let active = animate && (response.hover_pos().is_some() || response.has_focus());
    let offset = title_offset(ui.ctx(), slot, response.id.with(text), overflow, active);
    if !movable || (overflow > 0.0 && !animate) {
        response = response.on_hover_text(text);
    }
    if ui.is_rect_visible(rect) {
        let left = if crate::bidi::is_rtl(text) {
            overflow - offset
        } else {
            offset
        };
        let pos = rect.min - vec2(left + galley.rect.min.x, 0.0);
        let painter = ui.painter_at(rect);
        painter.galley(pos, galley, palette.text);
        if link && response.hovered() {
            painter.hline(
                rect.x_range(),
                rect.bottom() - 1.0,
                egui::Stroke::new(1.0, palette.text),
            );
        }
        let edge = (rect.width() * 0.2).min(18.0);
        if left > 0.0 {
            widgets::paint_horizontal_gradient(
                ui,
                rect.with_max_x(rect.left() + edge.min(left)),
                palette.panel,
                Color32::TRANSPARENT,
            );
        }
        if overflow > left {
            widgets::paint_horizontal_gradient(
                ui,
                rect.with_min_x(rect.right() - edge.min(overflow - left)),
                Color32::TRANSPARENT,
                palette.panel,
            );
        }
    }
    if link {
        theme::focus_ring(ui, &response);
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    response
}

/// Keep whole artist links where possible. If even the first name needs to
/// be shortened, keep it clickable and reserve room for the remaining count.
fn artist_row(app: &mut App, ui: &mut egui::Ui, now: &NowPlaying) -> bool {
    let artists = &now.artists;
    let font = theme::regular(14.0);
    let palette = app.palette;
    let color = palette.secondary;
    let count_font = theme::bold(12.0);
    let height = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let measure = |text: &str, font: &egui::FontId| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), color)
            .size()
            .x
            .ceil()
    };
    let width = ui.available_width();
    const GAP: f32 = 6.0;
    // Measure separate links just as artist_links draws them. Stop at the
    // first overflow rather than shaping the whole list for a narrow panel.
    let mut overflow = None;
    let mut visible = artists.len();
    if artists.len() > 1 {
        let comma = measure(", ", &font);
        let button = measure(&format!("+{}", artists.len() - 1), &count_font) + 12.0;
        let available = (width - button - GAP).max(1.0);
        let mut used = measure(&artists[0].name, &font);
        let mut end = used.min(available);
        let mut fit = 1;
        for artist in &artists[1..] {
            let step = comma + measure(&artist.name, &font);
            // Keep the separator and minimum label room used by artist_links.
            let needed = used + step.max(font.size * 1.6);
            if needed > width {
                visible = fit;
                overflow = Some((end, button));
                break;
            }
            used += step;
            if needed <= available {
                end = used;
                fit += 1;
            }
        }
    }

    let height = if overflow.is_some() {
        height.max(20.0)
    } else {
        height
    };
    let (id, rect) = ui.allocate_space(vec2(width, height));
    // Metadata can replace an artist ID without changing the song or name.
    let id = artists[..visible].iter().fold(id, |id, a| id.with(&a.id));
    let mut names = rect;
    if let Some((_, button_width)) = overflow {
        names.max.x = (rect.right() - button_width - GAP).max(rect.left());
    }
    let mut line = super::line::Line::new(ui, id, names, 0.0);
    widgets::artist_links(&mut line, app, &artists[..visible], font, color);
    let Some((used, button_width)) = overflow else {
        return false;
    };

    let label = format!("+{}", artists.len() - visible);
    let button = Rect::from_min_size(
        rect.left_top() + vec2(used + GAP, 0.0),
        vec2(button_width, height),
    );
    let response = ui
        .interact(button, id.with(("credits", visible)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_ui(|ui| {
            ui.label(&now.subtitle);
        });
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            ui.is_enabled(),
            format!(
                "{} · {} ({label})",
                gettext(app.locale, "Show all"),
                gettext(app.locale, "Artists")
            ),
        )
    });
    let fill = if response.hovered() {
        palette.surface_hover
    } else {
        palette.surface
    };
    ui.painter().rect_filled(button, 10, fill);
    ui.painter().text(
        button.center(),
        egui::Align2::CENTER_CENTER,
        label,
        count_font,
        palette.text,
    );
    theme::focus_ring(ui, &response);
    response.clicked()
}

fn item_details(app: &mut App, ui: &mut egui::Ui, now: &NowPlaying, compact: bool) -> bool {
    let mut reveal = false;
    let palette = app.palette;
    let locale = app.locale;
    let width = ui.available_width();
    let controls = supports_item_actions(&now.uri);
    let side = theme::icon_button_side(ui.ctx(), 21.0);
    let gap = 4.0;
    let text_w = if controls {
        width - 2.0 * (side + gap)
    } else {
        width
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        ui.vertical(|ui| {
            ui.set_width(text_w.max(1.0));
            ui.spacing_mut().item_spacing.y = 2.0;
            let font = theme::bold(if compact {
                15.0
            } else if width >= 320.0 {
                24.0
            } else {
                20.0
            });
            let destination = item_destination(now);
            let title = panel_title(
                app,
                ui,
                TitleSlot::Item,
                &now.title,
                font,
                destination.is_some(),
            );
            if let Some(action) = destination.filter(|_| title.clicked()) {
                app.actions.push(action);
            }
            if now.is_episode || now.artists.is_empty() {
                if now.is_episode
                    && let Some(action) = item_destination(now)
                {
                    if theme::link(ui, &now.subtitle, theme::regular(14.0), palette.secondary)
                        .clicked()
                    {
                        app.actions.push(action);
                    }
                } else {
                    theme::text(ui, &now.subtitle, theme::regular(14.0), palette.secondary);
                }
            } else {
                reveal = artist_row(app, ui, now);
            }
        });
        if !controls {
            return;
        }
        if theme::icon_button(
            ui,
            Icon::Share,
            21.0,
            palette.secondary,
            palette.text,
            &gettext(locale, "Copy link"),
        )
        .clicked()
        {
            app.actions.push(Action::CopyLink(now.uri.clone()));
        }
        let saved = app.is_saved(&now.uri).unwrap_or(false);
        let tip = match (now.is_episode, saved) {
            (true, true) => gettext(locale, "Remove from Your Library"),
            (true, false) => gettext(locale, "Save episode"),
            (false, true) => gettext(locale, "Remove from Liked Songs"),
            (false, false) => gettext(locale, "Save to Liked Songs"),
        };
        if theme::icon_button(
            ui,
            if saved {
                Icon::CircleCheck
            } else {
                Icon::CirclePlus
            },
            21.0,
            if saved {
                palette.accent
            } else {
                palette.secondary
            },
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
    reveal
}

/// Keep the source separate from the current item. A song in a playlist
/// links to its playlist here and to its album from the artwork below.
fn panel_header(app: &mut App, ui: &mut egui::Ui, now: &NowPlaying, changed: bool) -> bool {
    let mut reveal_credits = false;
    let palette = app.palette;
    let locale = app.locale;
    let context = app.playing_from();
    let (title, destination) = if let Some(from) = context {
        (from.name, from.page.map(Action::Open))
    } else {
        let title = if now.album_name.is_empty() {
            &now.title
        } else {
            &now.album_name
        };
        (title.clone(), item_destination(now))
    };
    let art = now
        .art_url
        .as_deref()
        .or(now.art_small.as_deref())
        .filter(|url| !url.is_empty());
    let menu = supports_item_actions(&now.uri);
    let menu_id = egui::Id::unique("now-track-menu");
    // Never apply an already open menu's command to the next song.
    if changed {
        egui::Popup::close_id(ui.ctx(), menu_id);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let button = |ui: &mut egui::Ui, icon, tip: &str| {
            // The page header can expose the same actions for a different item.
            let name = format!("{tip} · {}", gettext(locale, "Now playing"));
            theme::icon_button(ui, icon, 18.0, palette.secondary, palette.text, &name)
        };
        if button(ui, Icon::HidePanel, &gettext(locale, "Close")).clicked() {
            app.actions.push(Action::ToggleNowPlayingPanel);
        }
        let count = u8::from(menu) + u8::from(art.is_some());
        let side = theme::icon_button_side(ui.ctx(), 18.0);
        let reserved = f32::from(count) * (side + ui.spacing().item_spacing.x);
        let width = (ui.available_width() - reserved).max(1.0);
        ui.allocate_ui_with_layout(
            vec2(width, side),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(width);
                if let Some(destination) = destination {
                    // The same song can move to a new playlist between press and release.
                    let source = match &destination {
                        Action::Open(page) => Some(page),
                        _ => None, // An episode deep link is already scoped by the item URI.
                    };
                    if ui
                        .push_id(source, |ui| {
                            panel_title(app, ui, TitleSlot::Source, &title, theme::bold(15.0), true)
                        })
                        .inner
                        .clicked()
                    {
                        app.actions.push(destination);
                    }
                } else {
                    panel_title(app, ui, TitleSlot::Source, &title, theme::bold(15.0), false);
                }
            },
        );
        if menu {
            let more = button(ui, Icon::Ellipsis, &gettext(locale, "More"));
            fastframe_ui::Menu::new().id(menu_id).show(&more, |menu| {
                if let Some(item) = app.playable_for(now) {
                    if now.is_episode {
                        widgets::item_menu(menu, app, &item, None, None);
                        return;
                    }
                    let context = app.editable_context_playlist();
                    widgets::item_menu(menu, app, &item, context.as_ref(), None);
                    widgets::menu_separator(menu, &palette);
                    if widgets::menu_item(
                        menu,
                        &palette,
                        Some(Icon::Mic),
                        &gettext(locale, "Show the lyrics"),
                    ) {
                        app.actions.push(Action::ToggleLyricsPanel);
                    }
                    if !now.artists.is_empty() || !now.album_name.is_empty() {
                        reveal_credits = widgets::menu_item(
                            menu,
                            &palette,
                            Some(Icon::Info),
                            &gettext(locale, "Credits"),
                        );
                    }
                }
            });
        }
        if let Some(url) = art
            && button(ui, Icon::Expand, &gettext(locale, "Enlarge cover")).clicked()
        {
            app.actions
                .push(Action::ShowDialog(crate::model::Dialog::CoverArt {
                    url: url.to_owned(),
                    shown: now.art_small.clone(),
                    title: now.title.clone(),
                }));
        }
    });
    reveal_credits
}

pub fn side_panel(app: &mut App, ui: &mut egui::Ui) {
    let Some(now) = app.playback_snapshot() else {
        return;
    };
    let id = egui::Id::unique("preview-track");
    let generation = (app.is_connected() && !app.offline && app.network_reachable)
        .then_some(app.preview_generation);
    let changed = ui.ctx().data_mut(|data| {
        let (uri, previous) = data.get_temp_mut_or_default::<(String, Option<u64>)>(id);
        if *uri == now.uri && *previous == generation {
            return false;
        }
        uri.clone_from(&now.uri);
        *previous = generation;
        true
    });
    if changed && generation.is_some() {
        app.actions.push(Action::PreviewTrack(now.uri.clone()));
    }
    let palette = app.palette;
    // egui includes the outer shell gutter in the panel's saved width.
    let widths = theme::SIDE_PANEL_MIN_WIDTH..=420.0 + f32::from(theme::SHELL_GAP);
    let chosen = app
        .settings
        .queue_width
        .clamp(*widths.start(), *widths.end());
    let fit = super::right_panel_fit(ui, "now-playing-panel", widths, chosen);
    let panel = egui::Panel::right("now-playing-panel")
        .resizable(!fit.single)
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
        let panel_width = ui.available_width();
        let compact = ui.available_height() < super::COMPACT_PANEL_HEIGHT;
        Frame::new()
            .fill(palette.panel)
            .corner_radius(CornerRadius::same(theme::RADIUS))
            .inner_margin(Margin::symmetric(16, if compact { 2 } else { 14 }))
            .show(ui, |ui| {
                // Keep the column and image sizes fixed while the content enters.
                let bounds = ui.available_rect_before_wrap();
                let offset = entry_offset(ui.ctx(), app.budget, panel_width);
                let budget = if offset > 0.0 {
                    crate::power::Budget::Saver
                } else {
                    app.budget
                };
                super::transition::panel(ui, "now_playing", budget);
                ui.set_min_size(bounds.size());
                let mut content = ui.new_child(
                    egui::UiBuilder::new().max_rect(bounds.translate(vec2(offset, 0.0))),
                );
                content.set_clip_rect(ui.clip_rect().intersect(bounds));
                let ui = &mut content;

                let header = |app: &mut App, ui: &mut egui::Ui| {
                    let reveal = ui
                        .push_id(("now-header", &now.uri), |ui| {
                            panel_header(app, ui, &now, changed)
                        })
                        .inner;
                    if !compact {
                        ui.add_space(14.0);
                    }
                    reveal
                };
                // On short screens the source scrolls away with the current
                // item. Keep all cards reachable with one wheel gesture.
                if compact {
                    ui.spacing_mut().item_spacing.y = 0.0;
                }
                let pinned = (!compact).then(|| header(app, ui));
                egui::ScrollArea::vertical()
                    .id_salt(("now-playing-view-scroll", compact))
                    .min_scrolled_height(0.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let reveal = pinned.unwrap_or_else(|| header(app, ui));
                        // Retire widget IDs when the song or destination changes mid-press.
                        let target = super::playback_target_key(app, Some(&now));
                        ui.push_id((&now.uri, target, &now.album_id, &now.show_id), |ui| {
                            panel_body(app, ui, &now, generation.is_some(), reveal, compact);
                        });
                    });
            });
    });
    let width = response.response.rect.width();
    // The Queue can be wider. Only an intentional drag changes its saved width.
    if (width - app.settings.queue_width).abs() > 1.0
        && !fit.single
        && super::panel_dragged(ui, "now-playing-panel")
    {
        app.settings.queue_width = width;
        app.actions.push(Action::SettingsChanged);
    }
}

fn panel_artwork(app: &mut App, ui: &mut egui::Ui, now: &NowPlaying, side: f32) {
    let palette = app.palette;
    let destination = item_destination(now);
    let sense = if destination.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (art_rect, art_resp) = ui.allocate_exact_size(Vec2::splat(side), sense);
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
    if let Some(destination) = destination {
        let name = if now.album_name.is_empty() {
            &now.title
        } else {
            &now.album_name
        };
        art_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, ui.is_enabled(), name));
        theme::focus_ring(ui, &art_resp);
        if art_resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            app.actions.push(destination);
        }
    }
}

fn panel_body(
    app: &mut App,
    ui: &mut egui::Ui,
    now: &NowPlaying,
    online: bool,
    reveal_credits: bool,
    compact: bool,
) {
    ui.spacing_mut().item_spacing.y = 16.0;
    let card_w = ui.available_width().max(180.0);

    let show_artists = if compact {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            panel_artwork(app, ui, now, 36.0);
            item_details(app, ui, now, true)
        })
        .inner
    } else {
        panel_artwork(app, ui, now, card_w);
        item_details(app, ui, now, false)
    };

    if !now.is_episode {
        lyrics_preview_card(app, ui, &now.uri, now.position_ms, now.duration_ms);
    }

    if !now.is_episode
        && let Some(artist_ref) = now.artists.first()
        && let Some(artist_id) = artist_ref.id.as_deref().filter(|id| !id.is_empty())
    {
        about_artist_card(app, ui, artist_id, &artist_ref.name, online);
    }

    credits_card(app, ui, now, reveal_credits || show_artists);

    if !now.is_episode
        && let Some(id) = now.artists.first().and_then(|a| a.id.as_deref())
        && let Some(profile) = app.artist_profile(&format!("spotify:artist:{id}"))
        && let Some(url) = super::artist::concert_list(app, ui, &profile.concerts, true)
    {
        app.actions.push(Action::OpenUrl(url));
    }

    next_in_queue_card(app, ui);

    ui.add_space(8.0);
}

fn lyrics_background(palette: &Palette, tint: Option<Color32>) -> Color32 {
    let Some(tint) = tint else {
        return palette.surface;
    };
    // Preserve the artwork hue where possible, including on the light theme.
    for amount in [0.90, 0.65, 0.45, 0.30, 0.20, 0.12] {
        let background = super::blend(palette.surface, tint, amount);
        if [palette.secondary, palette.text]
            .iter()
            .all(|&text| super::text_contrast(text, background) >= 4.5)
        {
            return background;
        }
    }
    palette.surface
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
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let heading = if ui.available_width() < 220.0 {
                        gettext(locale, "Lyrics")
                    } else {
                        gettext(locale, "Lyrics preview")
                    };
                    theme::text(ui, heading, theme::bold(16.0), palette.text);
                    ui.add_space(2.0);
                    // Limit the preview by wrapped rows rather than timestamps.
                    // Even a long current line leaves space for the next seek target.
                    let font = theme::bold(if ui.available_width() >= 280.0 {
                        23.0
                    } else {
                        17.0
                    });
                    // Reserve the same three rows through the final timestamp.
                    // Otherwise every wrap moves Expand and the cards below it.
                    let row_height = ui.fonts_mut(|fonts| fonts.row_height(&font)).ceil();
                    let preview_bottom = ui.next_widget_position().y
                        + 3.0 * (row_height + ui.spacing().item_spacing.y);
                    let mut remaining = 3;
                    for (index, line) in lyrics
                        .lines
                        .iter()
                        .enumerate()
                        .skip(active.unwrap_or(0))
                        .take(3)
                    {
                        if remaining == 0 {
                            break;
                        }
                        let base_color = if Some(index) == active {
                            palette.text
                        } else {
                            palette.secondary
                        };
                        let timestamp = line
                            .at_ms
                            .filter(|&ms| lyrics.synced && (duration_ms == 0 || ms <= duration_ms));
                        let galley = crate::bidi::layout(
                            ui.painter(),
                            &line.text,
                            font.clone(),
                            base_color,
                            ui.available_width(),
                            remaining.min(2),
                            Some(crate::bidi::ELLIPSIS),
                        );
                        remaining = remaining.saturating_sub(galley.rows.len());
                        let clipped = galley.elided;
                        // A held click belongs to one line and one action. Updated
                        // timing or duration can turn a seek into an expand or vice versa.
                        let resp = ui
                            .push_id((index, line.at_ms, timestamp.is_some()), |ui| {
                                ui.add(
                                    egui::Label::new(galley)
                                        .selectable(false)
                                        .sense(Sense::click()),
                                )
                            })
                            .inner;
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
                        if clipped {
                            resp.on_hover_text(&line.text);
                        }
                    }
                    ui.add_space((preview_bottom - ui.next_widget_position().y).max(0.0));
                    // Give the expansion control its own row so it cannot hide a
                    // timestamp or steal a click from the final line.
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 32.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            let label = gettext(locale, "Expand");
                            let button = egui::Button::new(
                                egui::RichText::new(label.as_ref())
                                    .font(theme::bold(13.0))
                                    .color(palette.panel),
                            )
                            .corner_radius(16)
                            .fill(palette.text)
                            .stroke(egui::Stroke::NONE)
                            .min_size(vec2(theme::soft_button_width(ui, &label).max(78.0), 32.0));
                            let response = ui.add(button);
                            theme::focus_ring(ui, &response);
                            open |= response.clicked();
                        },
                    );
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

fn follow_label(locale: Locale, following: bool) -> std::borrow::Cow<'static, str> {
    if following {
        pgettext(locale, "artist", "Following")
    } else {
        pgettext(locale, "artist", "Follow")
    }
}

fn follow_button(ui: &mut egui::Ui, label: &str, artist: &str) -> bool {
    let response = ui.add(
        fastframe_ui::Button::new(label)
            .size(fastframe_ui::Size::Small)
            .style(&fastframe_ui::button_styles::Pill),
    );
    // A visible fastframe button label takes priority over accessibility_label.
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_label(format!("{label} · {artist}"));
    });
    response.clicked()
}

fn about_artist_card(
    app: &mut App,
    ui: &mut egui::Ui,
    artist_id: &str,
    artist_name: &str,
    online_track: bool,
) {
    let uri = format!("spotify:artist:{artist_id}");
    if online_track && crate::link::is_id(artist_id) {
        app.queue_artist_overview(&uri);
    }
    let palette = app.palette;
    let locale = app.locale;
    let known = app
        .artist_pages
        .get(artist_id)
        .and_then(|page| page.artist.get())
        .or_else(|| app.known_artist(artist_id));
    let listeners = app.play_counts.get(&uri).copied();
    let profile = app.artist_profile(&uri);
    let verified = profile.is_some_and(|p| p.verified);
    let biography = profile.and_then(|p| p.biography.as_deref());
    let image = app
        .artist_headers
        .get(&uri)
        .map(String::as_str)
        .or_else(|| {
            known
                .as_ref()
                .and_then(|artist| pick_image(&artist.images, app.art_px(ui.available_width())))
        });
    let followers = profile
        .and_then(|p| p.followers)
        .or_else(|| known.and_then(|artist| artist.followers.as_ref().map(|f| f.total)));

    // Register the card before its controls so Follow owns its own click.
    let mut toggle = false;
    let following = app.is_saved(&uri);
    let frame = ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(("about", artist_id))
            .sense(Sense::click()),
        |ui| {
            Frame::new()
                .fill(palette.surface)
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(0))
                .show(ui, |ui| {
                    let w = ui.available_width();
                    // The text frame already supplies the inset below the image.
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if let Some(url) = image {
                        let (img_rect, _) = ui.allocate_exact_size(
                            vec2(w, (w * 2.0 / 3.0).clamp(150.0, 260.0)),
                            Sense::hover(),
                        );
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
                        widgets::cover_shade(
                            ui,
                            Rect::from_min_size(img_rect.min, vec2(w, 60.0)),
                            egui::Align::TOP,
                            160,
                        );
                        ui.painter().text(
                            img_rect.min + vec2(16.0, 16.0),
                            egui::Align2::LEFT_TOP,
                            gettext(locale, "About the artist"),
                            theme::bold(16.0),
                            Color32::WHITE,
                        );
                    }
                    Frame::new().inner_margin(Margin::same(16)).show(ui, |ui| {
                        ui.set_width((w - 32.0).max(80.0));
                        ui.spacing_mut().item_spacing.y = 8.0;
                        if image.is_none() {
                            theme::text(
                                ui,
                                gettext(locale, "About the artist"),
                                theme::bold(14.0),
                                palette.secondary,
                            );
                        }
                        if verified {
                            let name = widgets::ellipsized(
                                ui,
                                artist_name,
                                theme::bold(16.0),
                                palette.text,
                                (ui.available_width() - 20.0).max(1.0),
                                1,
                            );
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.add(egui::Label::new(name).selectable(false));
                                let (rect, badge) =
                                    ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                super::artist::paint_verification(ui, rect, palette.dark);
                                badge.on_hover_text(gettext(locale, "Verified by Spotify"));
                            });
                        } else {
                            theme::text(ui, artist_name, theme::bold(16.0), palette.text);
                        }
                        let audience = listeners
                            .map(|total| super::artist::monthly_listeners_text(locale, total))
                            .or_else(|| {
                                followers
                                    .filter(|&n| n > 0)
                                    .map(|total| super::artist::followers_text(locale, total))
                            });
                        let show_audience = |ui: &mut egui::Ui| {
                            if let Some(text) = &audience {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(text)
                                            .font(theme::medium(14.0))
                                            .color(palette.secondary),
                                    )
                                    .wrap(),
                                );
                            }
                        };
                        if let Some(following) = following {
                            let label = follow_label(locale, following);
                            let mut button = |ui: &mut egui::Ui| {
                                toggle = follow_button(ui, &label, artist_name);
                            };
                            if ui.available_width() >= 270.0 && audience.is_some() {
                                egui::Sides::new()
                                    .shrink_left()
                                    .show(ui, show_audience, button);
                            } else {
                                show_audience(ui);
                                button(ui);
                            }
                        } else {
                            show_audience(ui);
                        }
                        if let Some(text) = biography {
                            let preview = widgets::ellipsized(
                                ui,
                                text,
                                theme::regular(14.0),
                                palette.secondary,
                                ui.available_width(),
                                3,
                            );
                            ui.add(egui::Label::new(preview).selectable(false));
                        }
                    });
                });
        },
    );
    let artist = frame
        .response
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    artist.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, artist_name));
    if verified {
        ui.ctx().accesskit_node_builder(artist.id, |node| {
            node.set_description(gettext(locale, "Verified by Spotify").into_owned());
        });
    }
    theme::focus_ring(ui, &artist);
    if toggle {
        app.actions.push(Action::ToggleSaved(uri));
    } else if artist.clicked() {
        app.actions
            .push(Action::Open(Page::Artist(artist_id.to_string())));
    }
}

// Do not scan the library or fetch an album every time a track changes.
fn credit_album<'a>(app: &'a App, now: &NowPlaying) -> Option<&'a crate::api::models::Album> {
    let id = now.album_id.as_deref().filter(|id| !id.is_empty())?;
    let page = app.album_pages.get(id).and_then(|page| page.album.get());
    let track = now
        .id
        .as_ref()
        .and_then(|key| app.track_cache.get(key))
        .and_then(|t| t.album.as_ref());
    let remote = app.remote.as_ref().and_then(|r| match &r.state.item {
        Some(crate::api::models::PlayableItem::Track(t)) if t.uri == now.uri => t.album.as_ref(),
        _ => None,
    });
    [page, track, remote]
        .into_iter()
        .flatten()
        .filter(|a| a.id == id)
        .max_by_key(|album| {
            u8::from(album.label.as_deref().is_some_and(|s| !s.trim().is_empty()))
                + u8::from(album.copyrights.iter().any(|c| !c.text.trim().is_empty()))
        })
}

fn credit_role_for(
    locale: Locale,
    local_track: Option<&crate::player::LocalTrack>,
    now: &NowPlaying,
    index: usize,
) -> std::borrow::Cow<'static, str> {
    use librespot_metadata::artist::ArtistRole::*;
    // A pending selection may already be visible while the engine has the previous song.
    let role = local_track
        .filter(|track| {
            now.local && track.uri == now.uri && track.artists.get(index) == now.artists.get(index)
        })
        .and_then(|track| track.artist_roles.get(index));
    match role {
        Some(ARTIST_ROLE_MAIN_ARTIST) => gettext(locale, "Main Artist"),
        Some(ARTIST_ROLE_FEATURED_ARTIST) => gettext(locale, "Featured artist"),
        Some(ARTIST_ROLE_REMIXER) => gettext(locale, "Remixer"),
        Some(ARTIST_ROLE_ACTOR) => gettext(locale, "Actor"),
        Some(ARTIST_ROLE_COMPOSER) => gettext(locale, "Composer"),
        Some(ARTIST_ROLE_CONDUCTOR) => gettext(locale, "Conductor"),
        Some(ARTIST_ROLE_ORCHESTRA) => gettext(locale, "Orchestra"),
        None if index == 0 => gettext(locale, "Main Artist"),
        _ => gettext(locale, "Artist"),
    }
}

fn credited_roles(locale: Locale, roles: &[String]) -> String {
    use std::borrow::Cow;
    let mut labels: Vec<Cow<'_, str>> = Vec::with_capacity(roles.len());
    for role in roles {
        let label = match role.as_str() {
            "Featured Artist" => gettext(locale, "Featured artist"),
            "Main Artist" => gettext(locale, "Main Artist"),
            "Composer" => gettext(locale, "Composer"),
            "Remixer" => gettext(locale, "Remixer"),
            "Conductor" => gettext(locale, "Conductor"),
            "Actor" => gettext(locale, "Actor"),
            "Artist" => gettext(locale, "Artist"),
            "Orchestra" => gettext(locale, "Orchestra"),
            "Lyricist" => gettext(locale, "Lyricist"),
            "Producer" => gettext(locale, "Producer"),
            "Studio Producer" => gettext(locale, "Studio Producer"),
            "Engineer" => gettext(locale, "Engineer"),
            "Mixing Engineer" => gettext(locale, "Mixing Engineer"),
            "Mastering Engineer" => gettext(locale, "Mastering Engineer"),
            "Recording Engineer" => gettext(locale, "Recording Engineer"),
            "Sound Engineer" => gettext(locale, "Sound Engineer"),
            "Vocalist" => gettext(locale, "Vocalist"),
            "Vocals" => gettext(locale, "Vocals"),
            "Background Vocals" => gettext(locale, "Background Vocals"),
            "Guitar" => gettext(locale, "Guitar"),
            "Electric Guitar" => gettext(locale, "Electric Guitar"),
            "Acoustic Guitar" => gettext(locale, "Acoustic Guitar"),
            "Bass" => gettext(locale, "Bass"),
            "Bass Guitar" => gettext(locale, "Bass Guitar"),
            "Drum Kit" => gettext(locale, "Drum Kit"),
            "Drums" => gettext(locale, "Drums"),
            "Piano" => gettext(locale, "Piano"),
            "Keyboards" => gettext(locale, "Keyboards"),
            "Violin" => gettext(locale, "Violin"),
            "Cello" => gettext(locale, "Cello"),
            "Percussion" => gettext(locale, "Percussion"),
            "Mixer" => gettext(locale, "Mixer"),
            "Songwriter" => gettext(locale, "Songwriter"),
            "Arranger" => gettext(locale, "Arranger"),
            "Programming" => gettext(locale, "Programming"),
            "Synthesizer" => gettext(locale, "Synthesizer"),
            "Lead Vocals" => gettext(locale, "Lead Vocals"),
            "Executive Producer" => gettext(locale, "Executive Producer"),
            "Co-Producer" => gettext(locale, "Co-Producer"),
            "Writer" => gettext(locale, "Writer"),
            "Strings" => gettext(locale, "Strings"),
            other => Cow::Borrowed(other),
        };
        if !labels.contains(&label) {
            labels.push(label);
        }
    }
    labels.join(" • ")
}

fn credits_card(app: &mut App, ui: &mut egui::Ui, now: &NowPlaying, reveal: bool) {
    if now.is_episode || (now.artists.is_empty() && now.album_name.is_empty()) {
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    let title = gettext(locale, "Credits");
    let expanded_id = egui::Id::unique("now-credits-expanded");
    let item_id = egui::Id::unique("now-credits-item").with(&now.uri);
    let recording = app.panel_credits.rows(&now.uri).cloned();
    // A track may list performers that the contributor service omits. Keep
    // every artist reachable through the +N shortcut, including late arrivals.
    let additional = now.artists.iter().enumerate().filter(|(_, artist)| {
        recording.as_ref().is_none_or(|rows| {
            !rows.iter().any(|row| match (&artist.id, &row.artist.id) {
                (Some(a), Some(b)) => a == b,
                (None, None) => artist.name == row.artist.name,
                _ => false,
            })
        })
    });
    let recorded = recording.as_ref().map_or(0, |rows| rows.len());
    let expandable = recorded > 3
        || additional.clone().nth(3 - recorded).is_some()
        || credit_album(app, now).is_some_and(|album| {
            album.label.as_deref().is_some_and(|s| !s.trim().is_empty())
                || album.copyrights.iter().any(|c| !c.text.trim().is_empty())
        });
    if reveal {
        let start = ui.next_widget_position();
        ui.scroll_to_rect_animation(
            Rect::from_min_size(start, Vec2::splat(1.0)),
            Some(Align::Min),
            crate::motion::scroll(ui.ctx(), 0.23),
        );
        // Keep the intent to expand while the extended list is in flight.
        ui.data_mut(|data| data.insert_temp(expanded_id, item_id));
    }
    let mut expanded =
        expandable && ui.data(|data| data.get_temp::<egui::Id>(expanded_id) == Some(item_id));
    let album_role = gettext(locale, "Album");

    let card = Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.0;
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    theme::text(ui, title, theme::bold(16.0), palette.text);
                },
                |ui| {
                    if expandable {
                        let label = if expanded {
                            gettext(locale, "Show less")
                        } else {
                            gettext(locale, "Show all")
                        };
                        if theme::link(ui, label, theme::bold(13.0), palette.secondary).clicked() {
                            expanded = !expanded;
                            ui.data_mut(|data| {
                                if expanded {
                                    data.insert_temp(expanded_id, item_id);
                                } else {
                                    data.remove::<egui::Id>(expanded_id);
                                }
                            });
                        }
                    }
                },
            );
            let local_track = app.local.track.as_ref();
            let contributors = recording.iter().flat_map(|rows| rows.iter()).map(|credit| {
                (
                    &credit.artist,
                    std::borrow::Cow::Owned(credited_roles(locale, &credit.roles)),
                )
            });
            let artists = additional
                .map(|(index, artist)| (artist, credit_role_for(locale, local_track, now, index)));
            let limit = if expanded { usize::MAX } else { 3 };
            for (index, (artist, role)) in contributors.chain(artists).take(limit).enumerate() {
                let id = artist.id.as_deref().filter(|id| crate::link::is_id(id));
                let follow = id.and_then(|id| {
                    let uri = format!("spotify:artist:{id}");
                    app.is_saved(&uri)
                        .map(|state| (uri, follow_label(locale, state)))
                });
                ui.push_id((index, id, recording.is_some()), |ui| {
                    let mut open = false;
                    let mut details = |ui: &mut egui::Ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            if id.is_some() {
                                open = theme::link(
                                    ui,
                                    &artist.name,
                                    theme::medium(15.0),
                                    palette.text,
                                )
                                .clicked();
                            } else {
                                theme::text(ui, &artist.name, theme::medium(14.0), palette.text);
                            }
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(role.as_ref())
                                        .font(theme::regular(13.5))
                                        .color(palette.secondary),
                                )
                                .wrap()
                                .selectable(false),
                            );
                        });
                    };
                    if let Some((uri, label)) = follow {
                        let button = |ui: &mut egui::Ui| follow_button(ui, &label, &artist.name);
                        // Account for translated role labels, the button padding
                        // and the gap between columns before placing them inline.
                        let role_width = crate::bidi::layout_line(
                            ui.painter(),
                            role.as_ref(),
                            theme::regular(13.5),
                            palette.secondary,
                        )
                        .size()
                        .x
                        .ceil();
                        let clicked = if ui.available_width()
                            >= role_width.max(108.0)
                                + ui.spacing().item_spacing.x
                                + theme::soft_button_width(ui, &label)
                        {
                            egui::Sides::new().shrink_left().show(ui, details, button).1
                        } else {
                            details(ui);
                            button(ui)
                        };
                        if clicked {
                            app.actions.push(Action::ToggleSaved(uri));
                        }
                    } else {
                        details(ui);
                    }
                    if open && let Some(id) = id {
                        app.actions.push(Action::Open(Page::Artist(id.to_owned())));
                    }
                });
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
            if expanded && let Some(album) = credit_album(app, now) {
                if let Some(label) = album
                    .label
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        theme::text(ui, label, theme::medium(14.0), palette.text);
                        theme::text(
                            ui,
                            gettext(locale, "Record label"),
                            theme::regular(13.5),
                            palette.secondary,
                        );
                    });
                }
                for notice in &album.copyrights {
                    let text = notice.text.trim();
                    if !text.is_empty() {
                        let galley = widgets::ellipsized(
                            ui,
                            text,
                            theme::regular(12.5),
                            palette.secondary,
                            ui.available_width(),
                            3,
                        );
                        let clipped = galley.elided;
                        let response = ui.add(egui::Label::new(galley).selectable(true));
                        if clipped {
                            response.on_hover_text(text);
                        }
                    }
                }
            }
        });
    if (reveal || ui.is_rect_visible(card.response.rect)) && app.can_request_credits(&now.uri) {
        app.actions.push(Action::LoadTrackCredits(now.uri.clone()));
    }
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
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = gettext(locale, "Next in queue");
            let action = gettext(locale, "Open queue");
            let width = |text: &str, font| {
                ui.painter()
                    .layout_no_wrap(text.to_owned(), font, palette.text)
                    .size()
                    .x
            };
            let compact =
                width(&title, theme::bold(16.0)) + width(&action, theme::semibold(12.5)) + 16.0
                    > ui.available_width();
            let heading = |ui: &mut egui::Ui| {
                theme::text(ui, title, theme::bold(16.0), palette.text);
            };
            let link = |ui: &mut egui::Ui| {
                theme::link(ui, action, theme::semibold(12.5), palette.secondary).clicked()
            };
            open_queue = if compact {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    heading(ui);
                    link(ui)
                })
                .inner
            } else {
                egui::Sides::new().shrink_left().show(ui, heading, link).1
            };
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
            let play = ui.interact(
                row.response.rect,
                row.response.id.with(item.uri()),
                Sense::click(),
            );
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
    fn studio_credits_keep_distinct_roles_and_unrecognized_labels() {
        let roles = ["Producer", "Studio Producer", "Studio Producer", "Other"].map(String::from);
        assert_eq!(
            credited_roles(Locale::Russian, &roles),
            "Продюсер • Студийный продюсер • Other"
        );
        assert_eq!(
            credited_roles(Locale::English, &roles),
            "Producer • Studio Producer • Other"
        );
    }

    #[test]
    fn an_episode_with_no_show_id_resolves_only_its_own_link() {
        for show in [None, Some(""), Some("bad:id")] {
            assert!(
                matches!(widgets::episode_destination(show, "spotify:episode:AbC"),
                Some(Action::OpenLink(uri)) if uri == "spotify:episode:AbC")
            );
        }
        assert!(widgets::episode_destination(None, "spotify:track:AbC").is_none());
        assert!(widgets::episode_destination(None, "spotify:episode:").is_none());
    }

    #[test]
    fn actions_only_accept_shareable_spotify_items() {
        for uri in ["spotify:track:abc123", "spotify:episode:EP1"] {
            assert!(supports_item_actions(uri));
        }
        for uri in [
            "",
            "spotify:track:",
            "spotify:local:Artist:Album:Track:214",
            "spotify:album:abc",
            "spotify:track:a/b",
            "spotify:episode:x:y",
        ] {
            assert!(!supports_item_actions(uri));
        }
    }

    #[test]
    fn title_motion_waits_stops_and_resets_without_repainting_at_rest() {
        let ctx = egui::Context::default();
        let draw = |time, active, key, overflow| {
            let mut offsets = [0.0; 2];
            let mut out = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |_| {
                    offsets[0] = title_offset(
                        &ctx,
                        TitleSlot::Item,
                        egui::Id::unique("track").with(key),
                        overflow,
                        active,
                    );
                    offsets[1] = title_offset(
                        &ctx,
                        TitleSlot::Source,
                        egui::Id::unique("source"),
                        15.0,
                        false,
                    );
                },
            );
            out.textures_delta.clear();
            assert_eq!(offsets[1], 0.0);
            (
                offsets[0],
                out.viewport_output[&egui::ViewportId::ROOT].repaint_delay,
            )
        };
        assert_eq!(draw(0.0, true, "one", 44.0).0, 0.0);
        assert_eq!(draw(0.54, true, "one", 44.0).0, 0.0);
        let (offset, delay) = draw(1.05, true, "one", 44.0);
        assert!((offset - 22.0).abs() < 0.01);
        assert!(delay.is_zero());
        for t in [1.6, 1.7, 1.8] {
            assert_eq!(draw(t, true, "one", 44.0).0, 44.0);
        }
        assert!(draw(2.0, true, "one", 44.0).1 > std::time::Duration::from_secs(1));
        assert_eq!(draw(2.1, true, "two", 44.0).0, 0.0);
        assert!(draw(2.8, true, "two", 44.0).0 > 0.0);
        assert_eq!(draw(3.0, false, "two", 44.0).0, 0.0);
        assert_eq!(draw(5.0, true, "two", 44.0).0, 0.0);
        assert_eq!(draw(6.0, true, "two", 0.0).0, 0.0);
        assert_eq!(draw(6.1, true, "two", 44.0).0, 0.0);
    }

    #[test]
    fn entry_moves_only_during_the_first_two_hundred_milliseconds() {
        use crate::power::Budget;
        let ctx = egui::Context::default();
        let draw = |time, start, budget| {
            let mut offset = 0.0;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |_| {
                    if start {
                        begin_open(&ctx);
                    }
                    offset = entry_offset(&ctx, budget, 400.0);
                },
            );
            out.textures_delta.clear();
            offset
        };
        assert_eq!(draw(0.0, false, Budget::Normal), 0.0);
        assert_eq!(draw(1.0, true, Budget::Normal), 400.0);
        assert!((draw(1.1, false, Budget::Normal) - 65.25).abs() < 0.1);
        assert_eq!(draw(1.21, false, Budget::Normal), 0.0);
        assert_eq!(draw(2.0, true, Budget::Saver), 0.0);
        assert_eq!(draw(2.02, false, Budget::Normal), 0.0);
        crate::motion::apply(&ctx, true);
        assert_eq!(draw(3.0, true, Budget::Normal), 0.0);
    }

    #[test]
    fn entry_matches_the_recording_at_different_refresh_rates_and_widths() {
        let reference = [420, 320, 236, 175, 129, 99, 69, 46, 28, 17, 8, 3, 0];
        for hz in [60, 120, 144] {
            let ctx = egui::Context::default();
            let mut last = 1.0;
            for frame in 0..=hz / 4 {
                let t = f64::from(frame) / f64::from(hz);
                let width = if t < 0.09 { 420.0 } else { 272.0 };
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        time: Some(t),
                        ..Default::default()
                    },
                    |_| {
                        if frame == 0 {
                            begin_open(&ctx);
                        }
                        let offset = entry_offset(&ctx, crate::power::Budget::Normal, width);
                        let fraction = offset / width;
                        assert!((0.0..=last).contains(&fraction));
                        if frame * 60 % hz == 0 && frame * 60 / hz <= 12 {
                            let expected = reference[(frame * 60 / hz) as usize] as f32;
                            assert!((fraction * 420.0 - expected).abs() <= 4.0);
                        }
                        if t >= SLIDE_DURATION {
                            assert_eq!(offset, 0.0);
                        }
                        last = fraction;
                    },
                );
                out.textures_delta.clear();
                if t >= 0.24 {
                    assert!(
                        out.viewport_output[&egui::ViewportId::ROOT].repaint_delay
                            > std::time::Duration::from_secs(1)
                    );
                }
            }
        }
    }

    #[test]
    fn entry_does_not_resume_after_another_panel_replaced_it() {
        let ctx = egui::Context::default();
        for frame in 0..4 {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    time: Some(f64::from(frame) / 60.0),
                    ..Default::default()
                },
                |_| {
                    if frame == 0 {
                        begin_open(&ctx);
                    }
                    if frame == 1 {
                        return;
                    }
                    let offset = entry_offset(&ctx, crate::power::Budget::Normal, 420.0);
                    assert_eq!(offset, if frame == 0 { 420.0 } else { 0.0 });
                },
            );
            out.textures_delta.clear();
        }
    }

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
