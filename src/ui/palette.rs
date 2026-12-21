//! Search commands, playlists and followed artists with Ctrl+K.

use std::hash::{Hash, Hasher};

use egui::{Color32, CornerRadius, Frame, Key, Margin, Rect, Sense, Stroke, Vec2, pos2, vec2};

use crate::app::App;
use crate::i18n::{Locale, gettext};
use crate::model::{Action, Page};
use crate::theme::{self, Icon};

fn open_id() -> egui::Id {
    egui::Id::unique("spotirust-cmd-palette-open")
}

fn input_id() -> egui::Id {
    egui::Id::unique("cmd-palette-input")
}

#[derive(Clone, Default)]
struct PaletteState {
    query: String,
    selected: Option<usize>,
    stamp: Option<u64>,
    items: Vec<PaletteItem>,
}

pub fn is_open(ctx: &egui::Context) -> bool {
    let key = egui::util::id_type_map::RawKey::new::<PaletteState>(open_id());
    ctx.data(|d| d.get_temp_raw(key).is_some())
}

pub fn toggle(ctx: &egui::Context) {
    if is_open(ctx) {
        close(ctx);
    } else {
        ctx.data_mut(|d| d.insert_temp(open_id(), PaletteState::default()));
        ctx.memory_mut(|m| m.request_focus(input_id()));
    }
}

pub fn close(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<PaletteState>(open_id()));
    super::widgets::forget_text_edit(ctx, input_id());
}

#[derive(Clone)]
enum PaletteTarget {
    Open(Page),
    Action(Action),
    ClearRam,
}

impl PaletteTarget {
    /// Match destinations across a refresh, even if names or ranks change.
    fn id(&self) -> egui::Id {
        let id = egui::Id::unique("palette-result").with(std::mem::discriminant(self));
        match self {
            Self::Open(page) => id.with(page),
            Self::Action(Action::OpenLink(uri)) => id.with(uri),
            Self::Action(action) => id.with(std::mem::discriminant(action)),
            Self::ClearRam => id,
        }
    }
}

#[derive(Clone)]
struct PaletteItem {
    icon: Icon,
    title: String,
    subtitle: String,
    target: PaletteTarget,
    score: i32,
}

/// Fuzzy subsequence scorer: rewards exact/prefix/substring matches, word
/// boundaries, and consecutive character runs. Returns `None` when `needle`
/// cannot be matched as a subsequence of `haystack`.
fn fuzzy_score(needle: &str, haystack: &str) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }
    let h = haystack;
    if h == needle {
        return Some(1000);
    }
    if h.starts_with(needle) {
        return Some(800 - (h.chars().count() as i32).min(200));
    }
    if let Some(pos) = h.find(needle) {
        return Some(600 - (h[..pos].chars().count() as i32 * 4).min(250));
    }

    let mut wanted = needle.chars();
    let mut next = wanted.next();
    let mut score = 200i32;
    let mut prev_matched = false;
    let mut prev_char = ' ';
    for (hi, hc) in h.chars().enumerate() {
        if Some(hc) == next {
            if prev_matched {
                score += 24;
            }
            if hi == 0 || !prev_char.is_alphanumeric() {
                score += 18;
            }
            next = wanted.next();
            prev_matched = true;
        } else {
            prev_matched = false;
            score -= 1;
        }
        prev_char = hc;
    }
    next.is_none().then_some(score)
}

fn best_score(needle: &str, title: &str, subtitle: &str) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }
    let t = fuzzy_score(needle, title);
    let s = fuzzy_score(needle, subtitle).map(|v| v / 2);
    match (t, s) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

const MAX_RESULTS: usize = 28;

/// Keep only the best rows. Equal scores retain library order.
fn rank(items: &mut Vec<PaletteItem>, score: i32, make: impl FnOnce() -> PaletteItem) {
    let pos = items.partition_point(|entry| entry.score >= score);
    if pos < MAX_RESULTS {
        if items.len() == MAX_RESULTS {
            items.pop();
        }
        items.insert(pos, make());
    }
}

fn link_item(query: &str, locale: Locale) -> Option<PaletteItem> {
    let uri = crate::link::pasted_target(query)?;
    Some(PaletteItem {
        icon: Icon::Search,
        title: gettext(locale, "Open Spotify link").into_owned(),
        subtitle: "Enter".into(),
        target: PaletteTarget::Action(Action::OpenLink(uri)),
        score: i32::MAX,
    })
}

impl PaletteState {
    fn refresh(&mut self, app: &App) {
        let locale = app.locale;
        let query = self.query.trim();
        let mut signature = std::collections::hash_map::DefaultHasher::new();
        // Keep the original case for pasted Spotify IDs.
        query.hash(&mut signature);
        locale.tag().hash(&mut signature);
        app.user_id().hash(&mut signature);
        app.library.playlists_generation.hash(&mut signature);
        // Equal scores keep library order. With no filter a later entry
        // cannot displace an earlier one, even if its name changes.
        if crate::link::multiple_pasted_links(query) {
            self.items.clear();
            self.stamp = None;
            return;
        }
        let link = link_item(query, locale);
        let limit = if link.is_some() {
            0
        } else if query.is_empty() {
            MAX_RESULTS
        } else {
            usize::MAX
        };
        let playlists = app
            .library
            .playlists
            .get()
            .into_iter()
            .flatten()
            .map(|p| (&p.id, &p.name));
        let artists = app.library.artists.items.iter().map(|a| (&a.id, &a.name));
        for entry in playlists
            .map(|p| (false, p))
            .chain(artists.map(|a| (true, a)))
            .take(limit)
        {
            entry.hash(&mut signature);
        }
        let stamp = signature.finish();
        if self.stamp == Some(stamp) {
            return;
        }
        self.stamp = Some(stamp);
        let items = &mut self.items;
        items.clear();
        if let Some(item) = link {
            items.push(item);
            return;
        }
        let needle = query.to_lowercase();
        let page_sub = gettext(locale, "Page");
        let panel_sub = gettext(locale, "Panel");
        let playback_sub = gettext(locale, "Playback");
        let quick = [
            (
                Icon::House,
                gettext(locale, "Home").into_owned(),
                page_sub.as_ref(),
                PaletteTarget::Open(Page::Home),
            ),
            (
                Icon::Play,
                gettext(locale, "Play / Pause").into_owned(),
                playback_sub.as_ref(),
                PaletteTarget::Action(Action::TogglePlay),
            ),
            (
                Icon::SkipForward,
                gettext(locale, "Next track").into_owned(),
                playback_sub.as_ref(),
                PaletteTarget::Action(Action::Next),
            ),
            (
                Icon::HeartFilled,
                gettext(locale, "Liked Songs").into_owned(),
                page_sub.as_ref(),
                PaletteTarget::Open(Page::LikedSongs),
            ),
            (
                Icon::Mic,
                gettext(locale, "Lyrics").into_owned(),
                panel_sub.as_ref(),
                PaletteTarget::Action(Action::ToggleLyricsPanel),
            ),
            (
                Icon::ListVideo,
                gettext(locale, "Queue").into_owned(),
                panel_sub.as_ref(),
                PaletteTarget::Action(Action::ToggleQueuePanel),
            ),
            (
                Icon::Disc,
                gettext(locale, "Now playing").into_owned(),
                panel_sub.as_ref(),
                PaletteTarget::Action(Action::ToggleNowPlayingPanel),
            ),
            (
                Icon::Settings,
                gettext(locale, "Settings").into_owned(),
                page_sub.as_ref(),
                PaletteTarget::Open(Page::Settings),
            ),
            (
                Icon::Trash,
                gettext(locale, "Clear RAM cache").into_owned(),
                "Spotirust",
                PaletteTarget::ClearRam,
            ),
        ];
        for (icon, title, sub, target) in quick {
            if let Some(score) = best_score(&needle, &title.to_lowercase(), &sub.to_lowercase()) {
                rank(items, score + 20, || PaletteItem {
                    icon,
                    title,
                    subtitle: sub.to_string(),
                    target,
                    score: score + 20,
                });
            }
        }

        // User's playlists.
        let pl_label = gettext(locale, "Playlist").into_owned();
        let pl_sub = pl_label.to_lowercase();
        if let Some(playlists) = app.library.playlists.get() {
            for pl in playlists {
                if needle.is_empty() && items.len() == MAX_RESULTS {
                    break;
                }
                if let Some(score) = best_score(&needle, &pl.name.to_lowercase(), &pl_sub) {
                    rank(items, score, || PaletteItem {
                        icon: Icon::Music,
                        title: pl.name.clone(),
                        subtitle: pl_label.clone(),
                        target: PaletteTarget::Open(Page::Playlist(pl.id.clone())),
                        score,
                    });
                }
            }
        }

        // Followed artists.
        let artist_label = gettext(locale, "Artist").into_owned();
        let artist_sub = artist_label.to_lowercase();
        for artist in &app.library.artists.items {
            if needle.is_empty() && items.len() == MAX_RESULTS {
                break;
            }
            if let Some(score) = best_score(&needle, &artist.name.to_lowercase(), &artist_sub) {
                rank(items, score, || PaletteItem {
                    icon: Icon::User,
                    title: artist.name.clone(),
                    subtitle: artist_label.clone(),
                    target: PaletteTarget::Open(Page::Artist(artist.id.clone())),
                    score,
                });
            }
        }
    }

    fn move_selection(&mut self, down: usize, up: usize) {
        let count = self.items.len();
        if count == 0 {
            self.selected = None;
        } else if down != 0 || up != 0 {
            // After a removal, Down selects the first row and Up the last.
            let start = self
                .selected
                .unwrap_or(if down > up { count - 1 } else { 0 });
            self.selected = Some((start + down % count + count - up % count) % count);
        }
    }
}

fn result_row(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    item: &PaletteItem,
    selected: &mut Option<usize>,
    index: usize,
    moving: bool,
    enter: bool,
) -> bool {
    let (slot, row) = ui.allocate_space(vec2(ui.available_width(), 38.0));
    // A release over the old slot must not activate its new occupant.
    let response = ui.interact(row, slot.with(item.target.id()), Sense::click());
    if !moving && !enter && response.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
        *selected = Some(index);
    }
    let active = Some(index) == *selected;
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, &item.title));
    if active && moving {
        ui.scroll_to_rect(row, None);
    }
    let chosen = response.clicked() || (enter && active);
    if !ui.is_rect_visible(row) {
        return chosen;
    }
    if active {
        ui.painter()
            .rect_filled(row, CornerRadius::same(6), palette.surface_hover);
    }
    let icon_rect =
        Rect::from_center_size(pos2(row.left() + 18.0, row.center().y), Vec2::splat(16.0));
    item.icon
        .image(
            if active {
                palette.accent
            } else {
                palette.secondary
            },
            16.0,
        )
        .paint_at(ui, icon_rect);
    let subtitle = crate::bidi::layout_line(
        ui.painter(),
        &item.subtitle,
        theme::regular(12.0),
        palette.secondary,
    );
    let subtitle_rect = egui::Align2::RIGHT_CENTER
        .anchor_size(pos2(row.right() - 10.0, row.center().y), subtitle.size());
    let title_left = row.left() + 38.0;
    let title_right = if subtitle_rect.left() - title_left >= 88.0 {
        ui.painter().galley(
            subtitle_rect.min - subtitle.rect.min.to_vec2(),
            subtitle,
            palette.secondary,
        );
        subtitle_rect.left() - 8.0
    } else {
        row.right() - 10.0
    };
    let title = super::widgets::ellipsized(
        ui,
        &item.title,
        theme::medium(14.0),
        palette.text,
        (title_right - title_left).max(1.0),
        1,
    );
    if title.elided || title.text() != item.title {
        response.on_hover_text(&item.title);
    }
    let title_rect =
        Rect::from_min_max(pos2(title_left, row.top()), pos2(title_right, row.bottom()));
    let mut origin = crate::bidi::galley_pos(title_rect, &title);
    origin.y = row.center().y - title.size().y * 0.5;
    ui.painter()
        .with_clip_rect(title_rect)
        .galley(origin, title, palette.text);
    chosen
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    if app.dialog.is_some() {
        if is_open(ctx) {
            close(ctx);
        }
        return;
    }
    if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, Key::K)) {
        toggle(ctx);
    }
    // Move the state out while drawing. This keeps the cache and query
    // allocations between frames without holding an egui data lock.
    let Some(mut state) = ctx.data_mut(|d| d.remove_temp::<PaletteState>(open_id())) else {
        return;
    };
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
        close(ctx);
        return;
    }
    let (down, up, enter) = ctx.input_mut(|i| {
        (
            i.count_and_consume_key(egui::Modifiers::NONE, Key::ArrowDown),
            i.count_and_consume_key(egui::Modifiers::NONE, Key::ArrowUp),
            i.consume_key(egui::Modifiers::NONE, Key::Enter),
        )
    });
    let palette = app.palette;
    let screen = ctx.content_rect();
    let width = (screen.width() - 24.0).clamp(1.0, 540.0);
    let top = (screen.height() * 0.14).min((screen.height() - 402.0).max(8.0));
    let frame = Frame::new()
        .fill(palette.overlay)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14));
    let id = egui::Id::unique("cmd-palette-modal");
    let area = egui::Area::new(id)
        .kind(egui::UiKind::Modal)
        .order(egui::Order::Foreground)
        .sense(Sense::hover())
        .fixed_pos(pos2(screen.center().x - width * 0.5, screen.top() + top))
        .constrain(false)
        .default_size(vec2(width, screen.height() - top));
    let mut chosen = None;
    let modal = egui::Modal::new(id)
        .area(area)
        .backdrop_color(Color32::from_black_alpha(150))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width((width - frame.total_margin().sum().x).max(1.0));
            let hint = gettext(
                app.locale,
                "Paste a Spotify link or find music and commands…",
            );
            let edited = ui
                .horizontal(|ui| {
                    theme::icon(ui, Icon::Search, 18.0, palette.secondary);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.query)
                            .id(input_id())
                            .hint_text(egui::RichText::new(hint.as_ref()).color(palette.dim))
                            .font(theme::regular(15.0))
                            .text_color(palette.text)
                            .frame(Frame::NONE)
                            .desired_width((ui.available_width() - 44.0).max(1.0)),
                    );
                    resp.request_focus();
                    ctx.accesskit_node_builder(resp.id, |node| node.set_label(hint));
                    theme::text(ui, "ESC", theme::medium(11.0), palette.dim);
                    resp.changed()
                })
                .inner;
            ui.add_space(8.0);
            ui.painter().hline(
                ui.max_rect().x_range(),
                ui.cursor().top(),
                Stroke::new(1.0, palette.outline),
            );
            ui.add_space(6.0);
            let reset = edited || state.stamp.is_none();
            let previous = state.selected;
            let stamp = state.stamp;
            let selected_id = previous
                .and_then(|i| state.items.get(i))
                .map(|item| item.target.id());
            state.refresh(app);
            if reset {
                state.selected = (!state.items.is_empty()).then_some(0);
            } else if stamp != state.stamp {
                // Leave no selection if the old result disappeared. Enter must
                // wait for a new choice, including on the next frame.
                state.selected = selected_id
                    .and_then(|id| state.items.iter().position(|item| item.target.id() == id));
            }
            state.move_selection(down, up);
            let moving = down + up > 0 || (!reset && state.selected != previous);
            let height = (screen.bottom() - ui.cursor().top() - frame.total_margin().bottom - 8.0)
                .clamp(1.0, 320.0);
            let mut scroll = egui::ScrollArea::vertical()
                .id_salt("palette-commands")
                // Recompute the viewport even if the previous query had one row.
                .min_scrolled_height(height)
                .max_height(height)
                .animated(false)
                .auto_shrink([false, true]);
            if reset {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            scroll.show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if state.items.is_empty() {
                    ui.add_space(12.0);
                    let empty = if crate::link::multiple_pasted_links(&state.query) {
                        gettext(app.locale, "Paste one Spotify link at a time")
                    } else {
                        gettext(app.locale, "No matches.")
                    };
                    theme::text(ui, empty, theme::regular(13.5), palette.secondary);
                    ui.add_space(12.0);
                }
                for (idx, item) in state.items.iter().enumerate() {
                    if result_row(ui, &palette, item, &mut state.selected, idx, moving, enter) {
                        chosen = Some(item.target.clone());
                    }
                }
            });
        });
    if modal.backdrop_response.clicked() {
        close(ctx);
    } else if let Some(target) = chosen {
        close(ctx);
        match target {
            PaletteTarget::Open(page) => app.actions.push(Action::Open(page)),
            PaletteTarget::Action(action) => app.actions.push(action),
            PaletteTarget::ClearRam => app.trim_memory_caches(true),
        }
    } else {
        ctx.data_mut(|d| d.insert_temp(open_id(), state));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_links_preserve_case_and_only_navigate() {
        for input in [
            "https://open.spotify.com/intl-de/playlist/AbC123?si=shared",
            "spotify:playlist:AbC123",
            "<https://open.spotify.com/playlist/AbC123>",
            "[Mix](https://open.spotify.com/playlist/AbC123?si=shared)",
        ] {
            let item = link_item(input, Locale::English).unwrap();
            assert!(
                matches!(item.target, PaletteTarget::Action(Action::OpenLink(uri)) if uri == "spotify:playlist:AbC123")
            );
        }
        let short = link_item("https://spotify.link/AbC123?si=shared", Locale::Russian).unwrap();
        assert!(
            matches!(short.target, PaletteTarget::Action(Action::OpenLink(uri)) if uri == "https://spotify.link/AbC123")
        );
        assert!(
            link_item(
                "https://open.spotify.com.example.org/playlist/abc",
                Locale::Russian
            )
            .is_none()
        );
        assert!(link_item("my playlist", Locale::Russian).is_none());
    }
}
