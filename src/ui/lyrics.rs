//! The words of the playing track, in a side panel that follows the song.

use egui::{Align, Color32, Frame, Layout, Margin, Rect, Sense, UiBuilder, pos2, vec2};

use crate::app::{App, NowPlaying};
use crate::i18n::{gettext, pgettext};
use crate::model::{Action, Loadable};
use crate::theme::{self, Icon};

use super::widgets;

const LINE_SIZE: f32 = 19.0;
const LINE_GAP: f32 = 10.0;
/// The gap between lines in full screen, wider than the panel's.
const FULLSCREEN_LINE_GAP: f32 = 27.0;
/// Where the line being sung sits, as a fraction of the visible lyrics from
/// the top: high up, so the lines to come fill most of the view.
const SUNG_LINE_AT: f32 = 0.2;

/// How much bigger the line being sung is in full screen.
const SUNG_LINE_GROWTH: f32 = 1.15;

/// How far the top of a `line_height` row sits from the top of the view when
/// it is scrolled to where a sung line sits. A row too tall to rise that far
/// sits at the top instead.
fn above_sung_line(viewport: f32, line_height: f32) -> f32 {
    (viewport * SUNG_LINE_AT - line_height / 2.0).max(0.0)
}

/// Scrolls so the middle of `line` sits `SUNG_LINE_AT` of the way down the
/// visible lyrics.
fn show_sung_line(ui: &egui::Ui, line: Rect, animation: Option<egui::style::ScrollAnimation>) {
    let above = above_sung_line(ui.clip_rect().height(), line.height());
    let target = Rect::from_min_max(pos2(line.left(), line.top() - above), line.max);
    match animation {
        Some(animation) => ui.scroll_to_rect_animation(target, Some(Align::Min), animation),
        None => ui.scroll_to_rect(target, Some(Align::Min)),
    }
}

/// The empty room to leave past the last line so the line being sung can
/// rise to where a sung line sits. `content_below` runs from that line's
/// centre to the last line's bottom plus the gap after it: once it already
/// reaches that far, no room is needed, and none is needed when no line is
/// being sung. A row too tall to rise to that position uses the same clamped
/// target as `show_sung_line`.
fn room_after_sung_line(viewport: f32, line_height: f32, content_below: Option<f32>) -> f32 {
    content_below.map_or(0.0, |below| {
        (viewport - above_sung_line(viewport, line_height) - line_height / 2.0 - below).max(0.0)
    })
}

/// The room from the sung line's centre to the last line's bottom, plus the
/// gap the drawing loop leaves after the last line.
fn content_below_sung_line(
    sung_center: Option<f32>,
    last_bottom: f32,
    trailing_gap: f32,
) -> Option<f32> {
    sung_center.map(|center| (last_bottom - center).max(0.0) + trailing_gap)
}

/// The room to leave past the last lyric line. Timed words leave only what
/// the sung line still needs to rise; words without timing have no line to
/// raise, so they keep just this small floor.
const UNSYNCED_END_ROOM: f32 = 60.0;

fn end_room(viewport: f32, synced: bool, line_height: f32, content_below: Option<f32>) -> f32 {
    if synced {
        room_after_sung_line(viewport, line_height, content_below)
    } else {
        UNSYNCED_END_ROOM
    }
}

/// How long a line takes to light up or fade.
const LIGHT_UP_SECONDS: f32 = 0.22;

/// egui retains focus candidates between keyboard navigations. A timed
/// lyric's id includes its song, output and timestamp so a delayed click
/// cannot seek a replacement line. Retire only ids that left this view.
#[derive(Clone, Default)]
struct LineFocus(Vec<egui::Id>);

impl LineFocus {
    fn take(ui: &egui::Ui, view: egui::Id) -> Self {
        ui.data_mut(|data| std::mem::take(data.get_temp_mut_or_default::<Self>(view)))
    }

    fn record(&mut self, ui: &egui::Ui, index: usize, id: egui::Id) {
        if let Some(old) = self.0.get_mut(index) {
            if *old != id {
                ui.memory_mut(|memory| memory.ignore_focus(*old));
                *old = id;
            }
        } else {
            self.0.push(id);
        }
    }

    fn finish(mut self, ui: &egui::Ui, view: egui::Id, count: usize) {
        ui.memory_mut(|memory| {
            for id in self.0.drain(count..) {
                memory.ignore_focus(id);
            }
            *memory.data.get_temp_mut_or_default::<Self>(view) = self;
        });
    }
}

/// Only the incoming and outgoing lines need animation. Keep one transition
/// per view instead of retaining an egui animation for every song and line.
#[derive(Clone, Copy, Default)]
struct Highlight {
    song: u64,
    active: Option<usize>,
    outgoing: Option<usize>,
    level: f32,
    fading: f32,
    time: f64,
}

impl Highlight {
    fn level(self, index: usize) -> f32 {
        if self.active == Some(index) {
            self.level
        } else if self.outgoing == Some(index) {
            self.fading
        } else {
            0.0
        }
    }

    fn advance(&mut self, active: Option<usize>, time: f64, duration: f32) {
        if active != self.active {
            let from = active.map_or(0.0, |i| self.level(i));
            self.outgoing = self.active;
            self.fading = self.level;
            self.active = active;
            self.level = from;
            self.time = time;
        }
        let step = if duration > 0.0 {
            ((time - self.time) as f32 / duration).clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.time = time;
        self.fading = (self.fading - step).max(0.0);
        if self.active.is_some() {
            self.level = (self.level + step).min(1.0);
        }
    }
}

fn line_highlight(
    ui: &egui::Ui,
    id: egui::Id,
    uri: &str,
    active: Option<usize>,
    seconds: f32,
) -> (Highlight, bool) {
    let time = ui.input(|input| input.time);
    let duration = crate::motion::seconds(ui.ctx(), seconds);
    let song = egui::util::hash(uri);
    let (state, changed) = ui.data_mut(|data| {
        let slot = data.get_temp_mut_or_default::<Option<Highlight>>(id);
        let changed = slot.is_none_or(|h| h.song != song);
        let state = slot.get_or_insert_default();
        if changed {
            *state = Highlight {
                song,
                active,
                level: if active.is_some() { 1.0 } else { 0.0 },
                time,
                ..Default::default()
            };
        } else {
            state.advance(active, time, duration);
        }
        (*state, changed)
    });
    if state.fading > 0.0 || (state.active.is_some() && state.level < 1.0) {
        ui.ctx().request_repaint();
    }
    (state, changed)
}

fn blend(from: egui::Color32, to: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    egui::Color32::from(egui::Rgba::from(from) * (1.0 - t) + egui::Rgba::from(to) * t)
}

/// What a line `grown` times its quiet size is drawn from: the size its
/// letters are laid out at, as a multiple of the quiet size, and how far
/// that picture is then scaled. Letters are only ever drawn at the quiet
/// and the sung size. The font atlas keeps every letter at every size it
/// was asked for until it is full, so a line growing through a size of its
/// own each frame fills it with letters used once, up to a gigabyte (#954).
fn drawn_from(grown: f32) -> (f32, f32) {
    if grown < (1.0 + SUNG_LINE_GROWTH) / 2.0 {
        (1.0, grown)
    } else {
        (SUNG_LINE_GROWTH, grown / SUNG_LINE_GROWTH)
    }
}

/// `galley` drawn `scale` times as large, from the letters it already has
/// in the font atlas.
fn scaled(galley: std::sync::Arc<egui::Galley>, scale: f32) -> std::sync::Arc<egui::Galley> {
    if scale == 1.0 {
        return galley;
    }
    let mut shape = egui::epaint::TextShape::new(pos2(0.0, 0.0), galley, Color32::TRANSPARENT);
    shape.transform(egui::emath::TSTransform::from_scaling(scale));
    // That scales the rows and their letters, and leaves each glyph where
    // and as large as it was laid out. The emoji plugin paints its pictures
    // from the glyphs, so they go along.
    for placed in &mut std::sync::Arc::make_mut(&mut shape.galley).rows {
        for glyph in &mut std::sync::Arc::make_mut(&mut placed.row).glyphs {
            glyph.pos *= scale;
            glyph.advance_width *= scale;
            glyph.line_height *= scale;
            glyph.font_ascent *= scale;
            glyph.font_height *= scale;
            glyph.font_face_ascent *= scale;
            glyph.font_face_height *= scale;
            glyph.uv_rect.offset *= scale;
            glyph.uv_rect.size *= scale;
        }
    }
    shape.galley
}

pub fn side_panel(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let fit = super::right_panel_fit(
        ui,
        "lyrics-panel",
        theme::SIDE_PANEL_MIN_WIDTH..=640.0,
        app.settings.lyrics_width,
    );
    let panel = egui::Panel::right("lyrics-panel")
        .resizable(!fit.single)
        .default_size(app.settings.lyrics_width)
        .size_range(fit.range.clone())
        .show_separator_line(false)
        .frame(Frame::new().fill(palette.window).inner_margin(Margin {
            left: 0,
            right: theme::SHELL_GAP,
            top: 0,
            bottom: 0,
        }));
    let response = panel.show(ui, |ui| {
        let short = ui.available_height() < super::COMPACT_PANEL_HEIGHT;
        Frame::new()
            .fill(palette.panel)
            .corner_radius(egui::CornerRadius::same(theme::RADIUS))
            .inner_margin(Margin::symmetric(12, if short { 2 } else { 12 }))
            .show(ui, |ui| {
                super::transition::panel(ui, "lyrics", app.budget);
                ui.set_min_size(ui.available_size());
                if short {
                    ui.spacing_mut().item_spacing.y = 0.0;
                }
                panel_header(app, ui);
                if !short {
                    ui.add_space(8.0);
                }
                // Follow the song in the actual visible area. A second viewport
                // would center the line behind the transport in short windows.
                let now = app.playback_snapshot();
                let has_lines = now.is_some()
                    && matches!(&app.lyrics, Loadable::Loaded(Some(lyrics)) if !lyrics.instrumental);
                if short && !has_lines {
                    egui::ScrollArea::vertical()
                        .id_salt("lyrics-status")
                        .min_scrolled_height(0.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| contents(app, ui, now.as_deref()));
                } else {
                    contents(app, ui, now.as_deref());
                }
            });
    });
    let current_width = response.response.rect.width();
    if (app.settings.lyrics_width - current_width).abs() > 1.0
        && super::panel_width_chosen(ui, "lyrics-panel", &fit)
    {
        app.settings.lyrics_width = current_width;
        app.actions.push(Action::SettingsChanged);
    }
}

fn panel_header(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    ui.horizontal(|ui| {
        let small = !app.lyrics_following && ui.available_width() < 320.0;
        if !small {
            ui.add_space(4.0);
        }
        theme::text(
            ui,
            gettext(app.locale, "Lyrics"),
            theme::bold(if small { 14.0 } else { 18.0 }),
            palette.text,
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::icon_button(
                ui,
                Icon::X,
                18.0,
                palette.secondary,
                palette.text,
                &gettext(app.locale, "Close"),
            )
            .clicked()
            {
                app.actions.push(Action::ToggleLyricsPanel);
            }
            if theme::icon_button(
                ui,
                Icon::Expand,
                18.0,
                palette.secondary,
                palette.text,
                &gettext(app.locale, "Full screen lyrics"),
            )
            .clicked()
            {
                app.actions.push(Action::SetLyricsFullscreen(true));
            }
            let loaded = matches!(&app.lyrics, Loadable::Loaded(Some(_)));
            if loaded
                && !app.lyrics_following
                && theme::pill_button(
                    ui,
                    &palette,
                    &pgettext(app.locale, "lyrics", "Follow"),
                    false,
                )
                .clicked()
            {
                app.lyrics_following = true;
                app.lyrics_line_shown = None;
            }
        });
    });
}

fn panel_colors(palette: &theme::Palette) -> (Color32, Color32) {
    // Use opaque colors so the background does not wash out the transition.
    let readable = |color| {
        for amount in [0.0, 0.25, 0.5, 0.75] {
            let candidate = super::blend(color, palette.text, amount);
            if super::text_contrast(candidate, palette.panel) >= 4.5 {
                return candidate;
            }
        }
        palette.text
    };
    (readable(palette.secondary), readable(palette.accent))
}

// A release must still point at the same song, output and timestamp.
// Hash the playback identity once for the whole view, even on long songs.
fn seek_key(app: &App, now: &NowPlaying, synced: bool) -> Option<u64> {
    (synced && app.lyrics_uri.as_deref() == Some(now.uri.as_str()))
        .then(|| egui::util::hash((&now.uri, super::playback_target_key(app, Some(now)))))
}

fn seek_time(key: Option<u64>, now: &NowPlaying, timestamp: Option<u32>) -> Option<u32> {
    key?;
    timestamp.filter(|&at| now.duration_ms == 0 || at <= now.duration_ms)
}

fn seek_line(app: &mut App, now: &NowPlaying, at: u32) {
    app.actions.push(Action::SeekTrack {
        uri: now.uri.clone(),
        at,
        target: app.target(),
    });
}

fn contents(app: &mut App, ui: &mut egui::Ui, now: Option<&NowPlaying>) {
    let palette = app.palette;
    let Some(now) = now else {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(app.locale, "Nothing playing"),
            &gettext(app.locale, "Play a song to see its lyrics."),
        );
        return;
    };
    let lyrics = match &app.lyrics {
        Loadable::NotLoaded | Loadable::Loading => {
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
                widgets::loading_row(ui, &palette, app.locale);
            }
            return;
        }
        Loadable::Failed(error) => {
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
                return;
            }
            let message = gettext(
                app.locale,
                // Translators: Keep {error} unchanged. It is the original failure detail.
                "Couldn't fetch the lyrics: {error}",
            )
            .replace("{error}", error);
            ui.add_space(8.0);
            theme::text(ui, message, theme::regular(13.0), palette.secondary);
            ui.add_space(8.0);
            if theme::pill_button(ui, &palette, &gettext(app.locale, "Try again"), false).clicked()
            {
                app.request_lyrics();
            }
            return;
        }
        Loadable::Loaded(None) => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Mic,
                &gettext(app.locale, "No lyrics"),
                &gettext(app.locale, "No lyrics found for this track."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) if lyrics.instrumental => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Music,
                &gettext(app.locale, "Instrumental"),
                &gettext(app.locale, "No timed lyrics for this track."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) => lyrics,
    };

    let active = lyrics.active_line(now.position_ms);
    let key = seek_key(app, now, lyrics.synced);
    let mut seek = None;
    let compact = ui.available_height() < 100.0;
    let size = if compact { 14.0 } else { LINE_SIZE };
    // Read wheel input before the scroll area consumes it.
    if ui.rect_contains_pointer(ui.available_rect_before_wrap())
        && ui.input(|input| input.smooth_scroll_delta.y != 0.0)
    {
        app.lyrics_following = false;
    }
    // Line wrapping and the space above the sung line both change on resize.
    // Preserve the reader's position when they have paused following.
    let resized = lyrics_resized(ui, egui::Id::unique("lyrics-panel-size"));
    let (highlighted, changed) = line_highlight(
        ui,
        egui::Id::unique("panel-highlight"),
        &now.uri,
        active,
        LIGHT_UP_SECONDS,
    );
    if changed {
        crate::autoscroll::reset(ui, "lyrics-scroll");
    }
    let follow =
        app.lyrics_following && (changed || resized || app.lyrics_line_shown != Some(active));
    // The line being sung is bold and in the accent colour; every other
    // line is quiet, regular text, the same before and after it has been
    // sung. A line takes 220 ms to light up or fade, as in omarchy-lyrics.
    let (quiet, highlight) = panel_colors(&palette);
    let scroll = crate::autoscroll::show(
        ui,
        "lyrics-scroll",
        egui::ScrollArea::vertical()
            .min_scrolled_height(0.0)
            .auto_shrink([false, false]),
        egui::Vec2b::new(false, true),
        |ui| {
            // Before the first line there is nothing to highlight, so the
            // panel sits at the top rather than wherever it was left.
            if follow && lyrics.synced && active.is_none() {
                let top = ui.cursor().min;
                ui.scroll_to_rect(
                    egui::Rect::from_min_size(top, egui::vec2(1.0, 1.0)),
                    Some(Align::Min),
                );
            }
            if !compact {
                ui.add_space(12.0);
            }
            // Where the line being sung and the last line end, for the room
            // the last line needs below it.
            let mut sung_center = None;
            let mut sung_height = 0.0;
            let mut last_bottom = 0.0;
            let view = egui::Id::unique("panel-line-focus");
            let mut focus = LineFocus::take(ui, view);
            for (index, line) in lyrics.lines.iter().enumerate() {
                let is_active = active == Some(index);
                let lit = highlighted.level(index);
                let color = blend(quiet, highlight, lit);
                let font = if lit > 0.5 {
                    theme::bold(size)
                } else {
                    theme::regular(size)
                };
                // A timed line with no words is the band playing on.
                let text = if line.text.is_empty() && lyrics.synced {
                    "\u{266a}"
                } else {
                    line.text.as_str()
                };
                let at = seek_time(key, now, line.at_ms);
                let sense = if at.is_some() {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let label = if crate::bidi::is_rtl(text) {
                    egui::Label::new(crate::bidi::layout(
                        ui.painter(),
                        text,
                        font,
                        color,
                        ui.available_width(),
                        usize::MAX,
                        None,
                    ))
                } else {
                    egui::Label::new(egui::RichText::new(text).font(font).color(color))
                };
                let response = if at.is_some() {
                    ui.push_id((key, index, at), |ui| ui.add(label.sense(sense)))
                        .inner
                } else {
                    ui.add(label.sense(sense))
                };
                crate::autoscroll::row(ui, &response);
                focus.record(ui, index, response.id);
                let rect = response.rect;
                if is_active {
                    sung_center = Some(rect.center().y);
                    sung_height = rect.height();
                }
                last_bottom = rect.bottom();
                if response.clicked() {
                    seek = at;
                }
                if is_active && follow {
                    show_sung_line(ui, rect, None);
                }
                ui.add_space(LINE_GAP);
            }
            focus.finish(ui, view, lyrics.lines.len());
            // Words without timing can only be followed by the clock: sit
            // at the part of the text the song is probably at.
            if app.lyrics_following && !lyrics.synced && now.duration_ms > 0 {
                let fraction =
                    (f64::from(now.position_ms) / f64::from(now.duration_ms)).clamp(0.0, 1.0);
                let content = ui.min_rect();
                let y = content.top() + content.height() * fraction as f32;
                ui.scroll_to_rect(
                    egui::Rect::from_min_max(
                        egui::pos2(content.left(), y),
                        egui::pos2(content.right(), y + 1.0),
                    ),
                    Some(Align::Center),
                );
            }
            // Room for the last line to rise to where a sung line sits, only
            // as far as the line being sung still has to rise.
            ui.add_space(end_room(
                ui.clip_rect().height(),
                lyrics.synced,
                sung_height,
                content_below_sung_line(sung_center, last_bottom, LINE_GAP),
            ));
        },
    );
    crate::autoscroll::lyrics(ui, scroll.id);
    if let Some(at) = seek {
        seek_line(app, now, at);
        app.lyrics_following = true;
    }
    app.lyrics_line_shown = Some(active);
}

fn lyrics_resized(ui: &egui::Ui, id: egui::Id) -> bool {
    let size = ui.available_size();
    ui.data_mut(|data| std::mem::replace(data.get_temp_mut_or_default(id), size) != size)
}

/// Align the window buttons with the compact exit control, clear of the lyrics.
pub(super) const CAPTION_HEIGHT: f32 = 38.0;

pub fn fullscreen(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(theme::Palette::dark().window))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            background(app, ui, rect);
            // The empty space is the backdrop's switch, as the player bar's
            // is its visualizer's. Everything drawn after this takes its own
            // clicks, and a drag is no click.
            #[cfg(feature = "milkdrop")]
            if ui
                .interact(rect, ui.scope_id().with("lyrics-backdrop"), Sense::click())
                .clicked()
            {
                app.actions.push(Action::ToggleLyricsMilkdrop);
            }
            // Measure after the player and Connect strip have taken their rows.
            let inset = theme::titlebar_inset(ui.ctx());
            let compact = rect.height() - inset < 300.0;
            let top = inset + if compact { 4.0 } else { 24.0 };
            let layout = fullscreen_layout(
                rect.width(),
                rect.height() - inset,
                app.show_queue_panel,
                app.playback_snapshot().is_some(),
            );
            if layout == FullscreenLayout::Cover {
                with_cover(app, ui, rect, top);
                return;
            }
            // Keep the queue available when the large cover no longer fits.
            // A single column has no divider and never changes the saved width.
            let mut rect = rect;
            if layout == FullscreenLayout::Docked {
                let mut queue = rect;
                queue.min.x = rect.right() - fullscreen_queue_width(app) - 8.0;
                queue.max.x -= 8.0;
                queue.min.y += top.max(CAPTION_HEIGHT);
                let mut column = ui.new_child(UiBuilder::new().max_rect(queue));
                super::queue::fullscreen_column(app, &mut column);
                rect.max.x = queue.left() - 8.0;
            }
            let queue_only = layout == FullscreenLayout::QueueOnly;
            let width = if queue_only {
                (rect.width() - 16.0).max(0.0)
            } else {
                fullscreen_content_width(rect.width())
            };
            let region = Rect::from_min_max(
                pos2(rect.center().x - width / 2.0, rect.top() + top),
                pos2(rect.center().x + width / 2.0, rect.bottom()),
            );
            let mut content = ui.new_child(UiBuilder::new().max_rect(region));
            fullscreen_header(app, &mut content, compact || queue_only);
            if queue_only {
                content.shrink_clip_rect(content.available_rect_before_wrap());
                super::queue::fullscreen_single(app, &mut content);
                return;
            }
            if !compact {
                content.add_space(20.0);
                track_heading(app, &mut content);
                content.add_space(16.0);
            }
            content.shrink_clip_rect(content.available_rect_before_wrap());
            fullscreen_contents(app, &mut content);
        });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FullscreenLayout {
    Cover,
    Lyrics,
    Docked,
    QueueOnly,
}

const MIN_LYRICS_WITH_COVER: f32 = 260.0;

// Reserve the maximum queue width when choosing a layout. Basing a breakpoint
// on the saved width would move or remove the divider during its own drag.
fn fullscreen_layout(width: f32, height: f32, queue: bool, playing: bool) -> FullscreenLayout {
    let queue_max = super::queue::FULLSCREEN_COLUMN_MAX;
    let cover_min = if queue {
        // Margins, two gutters, the smallest cover, lyrics, then queue.
        96.0 + 128.0 + 160.0 + MIN_LYRICS_WITH_COVER + queue_max
    } else {
        COVER_BESIDE_MIN_WIDTH
    };
    if playing && width >= cover_min && height >= 480.0 {
        FullscreenLayout::Cover
    } else if !queue {
        FullscreenLayout::Lyrics
    } else if width >= queue_max + 320.0 {
        FullscreenLayout::Docked
    } else {
        FullscreenLayout::QueueOnly
    }
}

fn fullscreen_queue_width(app: &App) -> f32 {
    app.settings.queue_width.clamp(
        super::queue::FULLSCREEN_COLUMN_MIN,
        super::queue::FULLSCREEN_COLUMN_MAX,
    )
}

/// The widest the lyrics get beside the cover, so lines stay easy to read.
const LYRICS_BESIDE_WIDTH: f32 = 640.0;

/// The narrowest window that shows the cover beside the lyrics; narrower
/// ones keep a single column with a small cover in the heading.
const COVER_BESIDE_MIN_WIDTH: f32 = 900.0;

/// Full screen with the cover large: beside the lyrics when there are
/// words to follow, and alone in the middle when there are none, a calm
/// view of what is playing.
fn with_cover(app: &mut App, ui: &mut egui::Ui, rect: Rect, top: f32) {
    let outer = Rect::from_min_max(
        pos2(rect.left() + 48.0, rect.top() + top),
        pos2(rect.right() - 48.0, rect.bottom() - 40.0),
    );
    let mut header = ui.new_child(UiBuilder::new().max_rect(outer));
    fullscreen_header(app, &mut header, false);
    let below = Rect::from_min_max(
        pos2(outer.left(), header.min_rect().bottom() + 24.0),
        outer.max,
    );
    // The cover moves aside only for words to read. While they load it
    // stays in the middle, so a song that turns out to have none never
    // moves at all.
    let words = matches!(&app.lyrics, Loadable::Loaded(Some(lyrics)) if !lyrics.instrumental);
    // The queue docks right while its flag is on, in both arrangements.
    // Without it the room below is untouched, preserving the stock layout.
    let gap = 64.0;
    let queue_width = if app.show_queue_panel {
        fullscreen_queue_width(app)
    } else {
        0.0
    };
    let queue_gap = if app.show_queue_panel { gap } else { 0.0 };
    let lyrics_end = below.right() - queue_width - queue_gap;
    if app.show_queue_panel {
        let queue_rect = Rect::from_min_max(
            pos2(below.right() - queue_width, below.top()),
            pos2(below.right(), below.bottom()),
        );
        let mut queue_ui = ui.new_child(UiBuilder::new().max_rect(queue_rect));
        super::queue::fullscreen_column(app, &mut queue_ui);
    }
    // Centre the cover and words as one group, even beside the queue.
    // Extra width belongs to the outer margins, never the gap between them.
    let span = Rect::from_min_max(below.min, pos2(lyrics_end, below.bottom()));
    let min_side = if app.show_queue_panel { 160.0 } else { 200.0 };
    if words {
        let fraction = if app.show_queue_panel { 0.42 } else { 0.38 };
        let side = (span.width() * fraction)
            .min(span.height() - 90.0)
            .min(span.width() - gap - MIN_LYRICS_WITH_COVER)
            .clamp(min_side, 520.0);
        let width = (span.width() - side - gap).min(LYRICS_BESIDE_WIDTH);
        let left = span.center().x - (side + gap + width) / 2.0;
        let column = Rect::from_min_size(
            pos2(left, span.center().y - (side + 90.0) / 2.0),
            vec2(side, side + 90.0),
        );
        big_cover(app, ui, column, Align::Min);
        let lyrics = Rect::from_min_size(
            pos2(column.right() + gap, span.top()),
            vec2(width, span.height()),
        );
        let mut content = ui.new_child(UiBuilder::new().max_rect(lyrics));
        fullscreen_contents(app, &mut content);
    } else {
        let side = (span.height() - 140.0)
            .min(span.width() * 0.5)
            .clamp(min_side, 560.0);
        let column = Rect::from_center_size(span.center(), vec2(side, side + 90.0));
        big_cover(app, ui, column, Align::Center);
        // Why there are no words, quietly, under the song, or that they
        // are still being fetched.
        let (heading, detail) = match &app.lyrics {
            Loadable::Loaded(Some(_)) => (
                gettext(app.locale, "Instrumental"),
                gettext(app.locale, "No timed lyrics for this track."),
            ),
            Loadable::Loaded(None) => (
                gettext(app.locale, "No lyrics"),
                gettext(app.locale, "No lyrics found for this track."),
            ),
            Loadable::Failed(error) => (
                gettext(
                    app.locale,
                    // Translators: Keep {error} unchanged. It is the original failure detail.
                    "Couldn't fetch the lyrics: {error}",
                )
                .replace("{error}", error)
                .into(),
                Default::default(),
            ),
            Loadable::NotLoaded | Loadable::Loading => {
                (gettext(app.locale, "Loading…"), Default::default())
            }
        };
        if matches!(app.lyrics, Loadable::Failed(_)) {
            // Keep the full error on hover and leave Retry inside the column.
            let status = Rect::from_min_max(
                pos2(span.left(), column.bottom() + 8.0),
                pos2(span.right(), rect.bottom()),
            );
            let mut status = ui.new_child(
                UiBuilder::new()
                    .max_rect(status)
                    .layout(Layout::top_down(Align::Center)),
            );
            status.spacing_mut().item_spacing.y = 4.0;
            theme::text(
                &mut status,
                heading,
                theme::semibold(13.0),
                Color32::from_gray(200),
            );
            let label = gettext(app.locale, "Try again");
            if theme::pill_button(&mut status, &theme::Palette::dark(), &label, false).clicked() {
                app.actions.push(Action::RetryLyrics);
            }
            return;
        }
        let heading = ui.painter().text(
            pos2(column.center().x, column.bottom() + 8.0),
            egui::Align2::CENTER_TOP,
            heading,
            theme::semibold(13.0),
            Color32::from_gray(200),
        );
        ui.painter().text(
            pos2(column.center().x, heading.bottom() + 4.0),
            egui::Align2::CENTER_TOP,
            detail,
            theme::regular(13.0),
            Color32::from_gray(170),
        );
    }
}

/// The playing song's cover filling the top of `column`, with its title and
/// artists beneath, aligned to its left edge or centred.
fn big_cover(app: &mut App, ui: &mut egui::Ui, column: Rect, align: Align) {
    let Some(now) = app.playback_snapshot() else {
        return;
    };
    let side = column.width();
    let cover = Rect::from_min_size(column.min, vec2(side, side));
    let radius = 10.0;
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, 18],
            blur: 48,
            spread: 0,
            color: Color32::from_black_alpha(140),
        }
        .as_shape(cover, radius),
    );
    widgets::playing_cover(
        ui,
        &theme::Palette::dark(),
        app.backend.art(),
        "fullscreen-lyrics",
        now.art_url.as_deref().or(now.art_small.as_deref()),
        cover,
        radius,
    );
    let art = now.art_url.is_some() || now.art_small.is_some();
    cover_opens_immersive(app, ui, cover, art);
    let words = Rect::from_min_max(pos2(column.left(), cover.bottom() + 18.0), column.max);
    let mut text = ui.new_child(
        UiBuilder::new()
            .max_rect(words)
            .layout(Layout::top_down(align)),
    );
    text.spacing_mut().item_spacing.y = 4.0;
    text.add(
        egui::Label::new(
            egui::RichText::new(&now.title)
                .font(theme::semibold(22.0))
                .color(Color32::WHITE),
        )
        .truncate(),
    );
    text.add(
        egui::Label::new(
            egui::RichText::new(&now.subtitle)
                .font(theme::regular(14.0))
                .color(Color32::from_gray(225)),
        )
        .truncate(),
    );
}

fn fullscreen_content_width(viewport_width: f32) -> f32 {
    let available = (viewport_width - 48.0).max(0.0);
    (viewport_width * 0.72).clamp(400.0, 960.0).min(available)
}

fn preferred_backdrop_art<'a>(small: Option<&'a str>, large: Option<&'a str>) -> Option<&'a str> {
    small.or(large)
}

/// How bright the brightest of the picture may stay behind the words, so a
/// white preset reads like the dimmed art does.
#[cfg(any(feature = "milkdrop", test))]
const BACKDROP_GLOW: f32 = 0.2;
/// The dimming's limits: even a dark preset's sparks stay this far under the
/// white of the words, and a bright one is never lost altogether.
#[cfg(any(feature = "milkdrop", test))]
const BACKDROP_DIM: std::ops::RangeInclusive<f32> = 0.2..=0.32;

/// How much of the picture's brightness to keep, for one this bright.
#[cfg(any(feature = "milkdrop", test))]
fn backdrop_dim(glow: f32) -> f32 {
    (BACKDROP_GLOW / glow.max(0.01)).clamp(*BACKDROP_DIM.start(), *BACKDROP_DIM.end())
}

/// MilkDrop filling `rect`, dimmed so the words stay clear whatever it draws.
/// `false` leaves the art: there is no picture yet, or none to be had.
#[cfg(feature = "milkdrop")]
fn milkdrop_backdrop(app: &mut App, ui: &mut egui::Ui, rect: Rect) -> bool {
    use crate::milkdrop::pane::{Picture, UV};
    if !app.milkdrop_behind_lyrics() {
        return false;
    }
    let ctx = ui.ctx().clone();
    let pixels = rect.size() * ctx.pixels_per_point();
    let picture = app.milkdrop_picture(&ctx, [pixels.x, pixels.y]);
    let Picture::Frame(texture) = picture else {
        if picture == Picture::Waiting {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        } else {
            // No MilkDrop to be had: as if the art was never clicked.
            app.actions.push(Action::LeaveImmersive);
        }
        return false;
    };
    app.immersive_arrived();
    let dim = ctx.animate_value_with_time(
        egui::Id::unique("lyrics-backdrop-dim"),
        backdrop_dim(app.milkdrop_glow()),
        crate::motion::seconds(&ctx, 0.5),
    );
    let tint = Color32::from_gray((dim * 255.0).round() as u8);
    ui.painter()
        .with_clip_rect(rect)
        .image(texture, rect, UV, tint);
    if app.playback_snapshot().is_some_and(|now| now.playing) {
        theme::visualiser_frame(&ctx, Some(app.milkdrop_pane_fps()));
    }
    true
}

/// MilkDrop alone, edge to edge and at full brightness, under the root of the
/// window so that the player bar comes and goes over it without resizing it.
/// Returns whether the controls show.
#[cfg(feature = "milkdrop")]
pub fn immersive(app: &mut App, ui: &mut egui::Ui) -> bool {
    use crate::milkdrop::pane::{Picture, UV};
    let ctx = ui.ctx().clone();
    let rect = ctx.viewport_rect();
    ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
    let pixels = rect.size() * ctx.pixels_per_point();
    match app.milkdrop_picture(&ctx, [pixels.x, pixels.y]) {
        Picture::Frame(texture) => {
            ui.painter().image(texture, rect, UV, Color32::WHITE);
        }
        Picture::Waiting => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
        Picture::None => app.actions.push(Action::LeaveImmersive),
    }
    if app.playback_snapshot().is_some_and(|now| now.playing) {
        theme::visualiser_frame(&ctx, Some(app.milkdrop_pane_fps()));
    }
    let moved = ctx.input(|input| input.pointer.delta() != egui::Vec2::ZERO);
    let now = ctx.input(|input| input.time);
    let left = app.immersive_controls(moved, now);
    match left {
        Some(left) => ctx.request_repaint_after(std::time::Duration::from_secs_f64(left)),
        None => ctx.set_cursor_icon(egui::CursorIcon::None),
    }
    left.is_some()
}

/// Everything in immersive mode that is not a control: any click there brings
/// the view back.
#[cfg(feature = "milkdrop")]
pub fn immersive_click(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::new())
        .show(ui, |ui| {
            let rect = ui.max_rect();
            if ui
                .interact(rect, ui.scope_id().with("immersive"), Sense::click())
                .clicked()
            {
                app.actions.push(Action::LeaveImmersive);
            }
        });
}

/// The cover is the way into immersive mode, if there is MilkDrop to go to.
fn cover_opens_immersive(app: &mut App, ui: &egui::Ui, cover: Rect, art: bool) {
    #[cfg(feature = "milkdrop")]
    if art
        && ui
            .interact(cover, ui.scope_id().with("lyrics-cover"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    {
        app.actions.push(Action::EnterImmersive);
    }
    #[cfg(not(feature = "milkdrop"))]
    let _ = (app, ui, cover, art);
}

fn background(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    theme::apply_local(ui, &theme::Palette::dark());
    #[cfg(feature = "milkdrop")]
    if milkdrop_backdrop(app, ui, rect) {
        return;
    }
    let now = app.playback_snapshot();
    let art = now
        .as_ref()
        .and_then(|now| preferred_backdrop_art(now.art_small.as_deref(), now.art_url.as_deref()));
    let painter = ui.painter().with_clip_rect(rect);
    let image = app
        .lyrics_backdrop
        .texture(ui.ctx(), app.backend.art(), art)
        .map(|texture| (texture.id(), texture.resolution_vec2()));
    // Art that fills its picture is one layer the size of the window, already
    // as dark as it ends up. The art, a veil and a gradient were three, and
    // every frame draws them all again, whatever small thing moved.
    let (tint, veil) = backdrop_layers(image.map(|_| app.lyrics_backdrop.is_opaque()));
    if let (Some((texture, size)), Some(tint)) = (image, tint) {
        let uv = cover_uv(rect.size(), size);
        let tint = tint.map(Color32::from_gray);
        painter.add(shaded_image(texture, rect, uv, tint));
    }
    if let Some(veil) = veil {
        let [top, bottom] = veil.map(Color32::from_black_alpha);
        painter.add(widgets::vertical_gradient(rect, top, bottom));
    }
}

/// How much of its light the backdrop keeps at the top of the view and at
/// the bottom. It darkens downwards, so the words and the player bar read
/// over any cover.
const BACKDROP_LIGHT: [f32; 2] = [135.0 / 255.0, 135.0 / 255.0 * 160.0 / 255.0];

/// The tint of the blurred art before anything darkens it.
const BACKDROP_ART: u8 = 180;

/// What the backdrop paints, each as its shade at the top and at the bottom
/// of the view: the tint of the blurred art, and black over the whole view.
///
/// `art` is whether the art fills its whole picture, `None` while there is
/// no art. Art that does is tinted as dark as the black would make it and
/// needs no black: one layer the size of the window instead of two. A cover
/// with see-through parts shows the window through them, which only the
/// black darkens, so it keeps its own tint and the black over it. Without
/// art the black lies over the bare window.
fn backdrop_layers(art: Option<bool>) -> (Option<[u8; 2]>, Option<[u8; 2]>) {
    let black = BACKDROP_LIGHT.map(|light| (255.0 * (1.0 - light)).round() as u8);
    match art {
        Some(true) => {
            let tint = |light: f32| (f32::from(BACKDROP_ART) * light).round() as u8;
            (Some(BACKDROP_LIGHT.map(tint)), None)
        }
        Some(false) => (Some([BACKDROP_ART; 2]), Some(black)),
        None => (None, Some(black)),
    }
}

/// `texture` over `rect`, cut to `uv` and tinted from `top` down to `bottom`.
fn shaded_image(
    texture: egui::TextureId,
    rect: Rect,
    uv: Rect,
    [top, bottom]: [Color32; 2],
) -> egui::Shape {
    let mut mesh = egui::Mesh::with_texture(texture);
    for (pos, uv, color) in [
        (rect.left_top(), uv.left_top(), top),
        (rect.right_top(), uv.right_top(), top),
        (rect.right_bottom(), uv.right_bottom(), bottom),
        (rect.left_bottom(), uv.left_bottom(), bottom),
    ] {
        mesh.vertices.push(egui::epaint::Vertex { pos, uv, color });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    egui::Shape::mesh(mesh)
}

fn cover_uv(view: egui::Vec2, image: egui::Vec2) -> Rect {
    let ratio = (view.x / view.y.max(1.0)) / (image.x / image.y.max(1.0));
    let size = if ratio > 1.0 {
        vec2(1.0, 1.0 / ratio)
    } else {
        vec2(ratio, 1.0)
    };
    Rect::from_center_size(pos2(0.5, 0.5), size)
}

fn fullscreen_header(app: &mut App, ui: &mut egui::Ui, compact: bool) {
    let palette = theme::Palette::dark();
    // In a window the system controls are painted over this view. Only
    // reserve the part of their footprint inside the centred column.
    let caption = fastframe_titlebar::footprint(ui.ctx(), CAPTION_HEIGHT);
    let window = ui.ctx().content_rect();
    let mut row = ui.available_rect_before_wrap();
    row.min.x = row.left().max(window.left() + caption.left);
    row.max.x = row.right().min(window.right() - caption.right);
    let mut header = ui.new_child(UiBuilder::new().max_rect(row));
    header.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::icon_button(
                ui,
                Icon::Shrink,
                18.0,
                palette.text,
                palette.text,
                &gettext(app.locale, "Leave full screen (Esc)"),
            )
            .clicked()
            {
                app.actions.push(Action::SetLyricsFullscreen(false));
            }
            let loaded = matches!(&app.lyrics, Loadable::Loaded(Some(_)));
            if loaded
                && !app.lyrics_following
                && theme::pill_button(
                    ui,
                    &palette,
                    &pgettext(app.locale, "lyrics", "Follow"),
                    false,
                )
                .clicked()
            {
                app.actions.push(Action::FollowLyrics);
            }
            // Keep the exit and Follow controls reachable even when only
            // the start of the title fits beside them.
            if ui.available_width() >= 40.0 {
                let track = compact.then(|| app.playback_snapshot()).flatten();
                let title = track.as_ref().map_or_else(
                    || gettext(app.locale, "Lyrics"),
                    |now| now.title.as_str().into(),
                );
                let font = theme::bold(if compact { 15.0 } else { 18.0 });
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(title).font(font).color(palette.text))
                            .truncate(),
                    );
                });
            }
        });
    });
    ui.advance_cursor_after_rect(header.min_rect());
}

fn track_heading(app: &mut App, ui: &mut egui::Ui) {
    if let Some(now) = app.playback_snapshot() {
        ui.horizontal(|ui| {
            let size = 52.0;
            let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
            widgets::playing_cover(
                ui,
                &theme::Palette::dark(),
                app.backend.art(),
                "lyrics-heading",
                app.small_art(&now, size),
                rect,
                4.0,
            );
            let art = now.art_url.is_some() || now.art_small.is_some();
            cover_opens_immersive(app, ui, rect, art);
            ui.vertical(|ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&now.title)
                            .font(theme::semibold(22.0))
                            .color(Color32::WHITE),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&now.subtitle)
                            .font(theme::regular(13.0))
                            .color(Color32::from_gray(235)),
                    )
                    .truncate(),
                );
            });
        });
    }
}

fn fullscreen_contents(app: &mut App, ui: &mut egui::Ui) {
    let palette = theme::Palette::dark();
    let Some(now) = app.playback_snapshot() else {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(app.locale, "Nothing playing"),
            &gettext(app.locale, "Play a song to see its lyrics."),
        );
        return;
    };
    let lyrics = match &app.lyrics {
        Loadable::NotLoaded | Loadable::Loading => {
            widgets::loading_row(ui, &palette, app.locale);
            return;
        }
        Loadable::Failed(error) => {
            let message = gettext(
                app.locale,
                // Translators: Keep {error} unchanged. It is the original failure detail.
                "Couldn't fetch the lyrics: {error}",
            )
            .replace("{error}", error);
            egui::ScrollArea::vertical()
                .id_salt("fullscreen-lyrics-error")
                .min_scrolled_height(0.0)
                .show(ui, |ui| {
                    let short = ui.available_height() < 120.0;
                    if !short {
                        ui.add_space(8.0);
                    }
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(message)
                                .font(theme::regular(13.0))
                                .color(palette.text),
                        )
                        .wrap(),
                    );
                    if !short {
                        ui.add_space(8.0);
                    }
                    if theme::pill_button(ui, &palette, &gettext(app.locale, "Try again"), false)
                        .clicked()
                    {
                        app.actions.push(Action::RetryLyrics);
                    }
                });
            return;
        }
        Loadable::Loaded(None) => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Mic,
                &gettext(app.locale, "No lyrics"),
                &gettext(app.locale, "No lyrics found for this track."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) if lyrics.instrumental => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Music,
                &gettext(app.locale, "Instrumental"),
                &gettext(app.locale, "No timed lyrics for this track."),
            );
            return;
        }
        Loadable::Loaded(Some(lyrics)) => lyrics,
    };

    let active = lyrics.active_line(now.position_ms);
    let key = seek_key(app, &now, lyrics.synced);
    let mut seek = None;
    // A Follow click resets the remembered line after drawing. Other frames
    // record the shown line before any line-click action restores following.
    if !app
        .actions
        .iter()
        .any(|action| matches!(action, Action::FollowLyrics))
    {
        app.actions.push(Action::LyricsLineShown(active));
    }
    let viewport = ui.available_rect_before_wrap();
    let manual_scroll = ui.rect_contains_pointer(viewport)
        && ui.input(|input| {
            input.smooth_scroll_delta.y != 0.0
                || (input.pointer.primary_down() && input.pointer.delta().y != 0.0)
        });
    let following = app.lyrics_following && !manual_scroll;
    let resized = lyrics_resized(ui, egui::Id::unique("fullscreen-lyrics-size"));
    let (highlighted, changed) = line_highlight(
        ui,
        egui::Id::unique("fullscreen-highlight"),
        &now.uri,
        active,
        0.3,
    );
    const SCROLL: &str = "fullscreen-lyrics-scroll";
    if changed {
        crate::autoscroll::reset(ui, SCROLL);
    }
    let follow = following && (changed || resized || app.lyrics_line_shown != Some(active));
    let animation = crate::motion::scroll(ui.ctx(), 0.45);
    let size = (viewport.width() * 0.046)
        .clamp(28.0, 42.0)
        .min((viewport.height() / 4.0).max(16.0));
    // The line being sung takes the theme's accent, though the view is
    // always dark, and grows; each line wraps
    // for its full size all along, so growing can't rewrap its words.
    // A line takes 300 ms to light up or fade.
    // A moving picture asks more of the quiet lines than a still one.
    let quiet = palette
        .text
        .gamma_multiply(if app.milkdrop_behind_lyrics() {
            0.62
        } else {
            0.42
        });
    ui.spacing_mut().scroll.fade.strength = 0.0;
    egui::ScrollArea::vertical()
        .id_salt(SCROLL)
        .min_scrolled_height(0.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Before the first line there is nothing to highlight, so the
            // panel sits at the top rather than wherever it was left.
            if follow && lyrics.synced && active.is_none() {
                let top = ui.cursor().min;
                ui.scroll_to_rect_animation(
                    egui::Rect::from_min_size(top, egui::vec2(1.0, 1.0)),
                    Some(Align::Min),
                    animation,
                );
            }
            // Room for the first line to sit where a sung line sits.
            let padding = if lyrics.synced {
                (viewport.height() * SUNG_LINE_AT - size).max(12.0)
            } else {
                12.0
            };
            ui.add_space(padding);
            // Where the line being sung and the last line end, for the room
            // the last line needs below it.
            let mut sung_center = None;
            let mut sung_height = 0.0;
            let mut last_bottom = 0.0;
            let view = egui::Id::unique("fullscreen-line-focus");
            let mut focus = LineFocus::take(ui, view);
            for (index, line) in lyrics.lines.iter().enumerate() {
                let is_active = active == Some(index);
                let lit = highlighted.level(index);
                let color = if lyrics.synced {
                    blend(quiet, app.palette.accent, lit)
                } else {
                    palette.text
                };
                let grown = if lyrics.synced {
                    1.0 + (SUNG_LINE_GROWTH - 1.0) * lit
                } else {
                    1.0
                };
                // On its way between quiet and sung, a line is the nearer
                // size's letters scaled, never a size of its own.
                let (drawn, scale) = drawn_from(grown);
                let wrap = ui.available_width() / SUNG_LINE_GROWTH * drawn;
                let font = theme::bold(size * drawn);
                // A timed line with no words is the band playing on.
                let text = if line.text.is_empty() && lyrics.synced {
                    "\u{266a}"
                } else {
                    line.text.as_str()
                };
                // Untimed words have nowhere to jump to, but a click on them
                // is still on a line, so it must not reach the backdrop.
                let sense = Sense::click();
                let galley =
                    crate::bidi::layout(ui.painter(), text, font, color, wrap, usize::MAX, None);
                let galley = scaled(galley, scale);
                let center = ui.cursor().top() + galley.size().y * 0.5;
                // A wrapped line can span the whole viewport. Never fade
                // it out just because its centre lies beyond the clip.
                let edge = if viewport.height() < galley.size().y + size * 4.0 {
                    1.0
                } else {
                    ((center - viewport.top()).min(viewport.bottom() - center) / (size * 2.0))
                        .clamp(0.0, 1.0)
                };
                let at = seek_time(key, &now, line.at_ms);
                let response = ui
                    .push_id((key, index, at), |ui| {
                        ui.multiply_opacity(edge * edge * (3.0 - 2.0 * edge));
                        ui.add(egui::Label::new(galley).sense(sense))
                    })
                    .inner;
                focus.record(ui, index, response.id);
                let rect = response.rect;
                if is_active {
                    sung_center = Some(rect.center().y);
                    sung_height = rect.height();
                }
                last_bottom = rect.bottom();
                if response.clicked() {
                    seek = at;
                }
                if is_active && follow {
                    show_sung_line(ui, rect, Some(animation));
                }
                ui.add_space(FULLSCREEN_LINE_GAP);
            }
            focus.finish(ui, view, lyrics.lines.len());
            // Words without timing can only be followed by the clock: sit
            // at the part of the text the song is probably at.
            if following && !lyrics.synced && now.duration_ms > 0 {
                let fraction =
                    (f64::from(now.position_ms) / f64::from(now.duration_ms)).clamp(0.0, 1.0);
                let content = ui.min_rect();
                let y = content.top() + content.height() * fraction as f32;
                ui.scroll_to_rect_animation(
                    egui::Rect::from_min_max(
                        egui::pos2(content.left(), y),
                        egui::pos2(content.right(), y + 1.0),
                    ),
                    Some(Align::Center),
                    animation,
                );
            }
            // Room for the last line to rise to where a sung line sits, only
            // as far as the line being sung still has to rise.
            ui.add_space(end_room(
                viewport.height(),
                lyrics.synced,
                sung_height,
                content_below_sung_line(sung_center, last_bottom, FULLSCREEN_LINE_GAP),
            ));
        });
    // Scrolling by hand means the reader wants to look elsewhere; the
    // Follow button in the header picks the song back up.
    if manual_scroll && app.lyrics_following {
        app.actions.push(Action::PauseLyricsFollow);
    }
    if now.playing
        && lyrics.synced
        && let Some(next) = lyrics
            .lines
            .iter()
            .filter_map(|line| line.at_ms)
            .find(|at| *at > now.position_ms)
    {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(u64::from(
                next - now.position_ms,
            )));
    }
    if let Some(at) = seek {
        seek_line(app, &now, at);
        app.actions.push(Action::FollowLyrics);
    }
}

#[cfg(test)]
mod tests {
    use super::{fullscreen_content_width, preferred_backdrop_art};

    #[test]
    fn lyric_crossfade_reverses_without_jumping_and_respects_reduced_motion() {
        let mut state = super::Highlight::default();
        state.advance(Some(1), 0.0, 0.0);
        state.advance(Some(2), 1.0, 1.0);
        state.advance(Some(2), 1.25, 1.0);
        assert_eq!((state.level(1), state.level(2)), (0.75, 0.25));
        state.advance(Some(1), 1.25, 1.0);
        assert_eq!((state.level(1), state.level(2)), (0.75, 0.25));
        state.advance(Some(1), 1.5, 1.0);
        assert_eq!((state.level(1), state.level(2)), (1.0, 0.0));
        state.advance(None, 1.5, 0.0);
        assert_eq!(state.level(1), 0.0);
    }

    #[test]
    fn lyric_focus_survives_a_redraw_but_not_replacement_or_removal() {
        let ctx = egui::Context::default();
        let view = egui::Id::unique("focus-test");
        let first = view.with("first");
        let second = view.with("second");
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let draw = |ids: &[egui::Id]| {
                let mut focus = super::LineFocus::take(ui, view);
                for (i, &id) in ids.iter().enumerate() {
                    focus.record(ui, i, id);
                }
                focus.finish(ui, view, ids.len());
            };
            draw(&[first, second]);
            ui.memory_mut(|m| m.request_focus(first));
            draw(&[first, second]);
            assert!(ui.memory(|m| m.has_focus(first)));
            draw(&[view.with("new"), second]);
            assert!(!ui.memory(|m| m.has_focus(first)));
            ui.memory_mut(|m| m.request_focus(second));
            draw(&[]);
            assert!(!ui.memory(|m| m.has_focus(second)));
        });
        output.textures_delta.clear();
    }

    #[test]
    fn fullscreen_lyrics_reserve_the_queue_dividers_full_range() {
        use super::{FullscreenLayout::*, fullscreen_layout};
        assert_eq!(fullscreen_layout(304.0, 104.0, true, true), QueueOnly);
        assert_eq!(fullscreen_layout(699.0, 580.0, true, true), QueueOnly);
        assert_eq!(fullscreen_layout(700.0, 580.0, true, true), Docked);
        assert_eq!(fullscreen_layout(900.0, 580.0, true, true), Docked);
        assert_eq!(fullscreen_layout(900.0, 580.0, false, true), Cover);
        assert_eq!(fullscreen_layout(1024.0, 460.0, true, true), Docked);
        assert_eq!(fullscreen_layout(1024.0, 580.0, true, true), Cover);
        assert_eq!(fullscreen_layout(1024.0, 580.0, true, false), Docked);
    }

    #[test]
    fn side_panel_lyrics_remain_readable_through_the_highlight_transition() {
        for palette in [
            crate::theme::Palette::light(),
            crate::theme::Palette::dark(),
        ] {
            let (quiet, highlight) = super::panel_colors(&palette);
            assert_ne!(quiet, highlight);
            for step in 0..=255 {
                let text = super::blend(quiet, highlight, step as f32 / 255.0);
                assert!(crate::ui::text_contrast(text, palette.panel) >= 4.5);
            }
        }
    }

    /// The room past the last line is only what the centre of the line being
    /// sung still needs to reach its place: none when the lines below already
    /// fill the view, and more as they run out.
    #[test]
    fn room_after_the_sung_line_is_only_what_it_still_needs() {
        let h = 1000.0;
        assert_eq!(super::room_after_sung_line(h, 100.0, None), 0.0);
        assert_eq!(super::room_after_sung_line(h, 100.0, Some(5000.0)), 0.0);
        // From a centre 400 to a last bottom 900, plus the 27 gap, the
        // room left under a 100-tall row is 273.
        let below = super::content_below_sung_line(Some(400.0), 900.0, 27.0);
        assert_eq!(below, Some(527.0));
        assert_eq!(super::room_after_sung_line(h, 100.0, below), 273.0);
    }

    /// A row too tall for the follow position to let it rise is clamped to
    /// the top, so its room is measured from there rather than 20% down.
    #[test]
    fn a_tall_sung_row_does_not_need_room_above_its_clamped_follow() {
        let h = 1000.0;
        // A 600-tall final row: above clamps to zero, so only the 300 below
        // its centre and the 27 gap need room.
        let below = super::content_below_sung_line(Some(300.0), 600.0, 27.0);
        assert_eq!(super::above_sung_line(h, 600.0), 0.0);
        assert_eq!(below, Some(327.0));
        assert_eq!(super::room_after_sung_line(h, 600.0, below), 373.0);
        // A short row still rises to SUNG_LINE_AT.
        assert_eq!(super::above_sung_line(h, 100.0), 150.0);
    }

    /// Words without timing have no sung line to raise, so both views keep a
    /// small floor at the end instead of 80% of the view.
    #[test]
    fn untimed_lyrics_leave_only_the_small_end_floor() {
        let h = 1000.0;
        assert_eq!(super::end_room(h, false, 0.0, None), 60.0);
        assert_eq!(super::end_room(h, false, 0.0, Some(900.0)), 60.0);
        assert_ne!(
            super::end_room(h, false, 0.0, None),
            h * (1.0 - super::SUNG_LINE_AT)
        );
        // The timed path still returns what the sung line needs.
        assert_eq!(super::end_room(h, true, 100.0, Some(527.0)), 273.0);
    }

    /// A line growing into the sung line is laid out at one of two sizes all
    /// the way, and scaled to the rest, so the font atlas is asked for two
    /// sizes however long the songs go on.
    #[test]
    fn a_growing_line_is_drawn_from_the_quiet_or_the_sung_letters() {
        let sung = super::SUNG_LINE_GROWTH;
        for step in 0..=300 {
            let grown = 1.0 + (sung - 1.0) * step as f32 / 300.0;
            let (drawn, scale) = super::drawn_from(grown);
            assert!(drawn == 1.0 || drawn == sung, "step {step}");
            assert!((drawn * scale - grown).abs() < 1e-6, "step {step}");
        }
        // At rest a line is its letters as they were drawn.
        assert_eq!(super::drawn_from(1.0), (1.0, 1.0));
        assert_eq!(super::drawn_from(sung), (sung, 1.0));
    }

    /// A lyric line laid out at `size` points.
    fn line(ui: &egui::Ui, size: f32) -> std::sync::Arc<egui::Galley> {
        line_of(ui, "Words of a song", size)
    }

    /// `text` as a lyric line laid out at `size` points.
    fn line_of(ui: &egui::Ui, text: &str, size: f32) -> std::sync::Arc<egui::Galley> {
        crate::bidi::layout(
            ui.painter(),
            text,
            crate::theme::bold(size),
            egui::Color32::WHITE,
            f32::INFINITY,
            usize::MAX,
            None,
        )
    }

    /// What the font atlas holds after a pass that draws `pass`.
    fn atlas_after(ctx: &egui::Context, pass: impl Fn(&egui::Ui)) -> egui::ColorImage {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| pass(ui));
        output.textures_delta.clear();
        ctx.fonts(|fonts| fonts.image())
    }

    /// A scaled line takes the room of its size and is made of the letters
    /// already in the font atlas, where a line laid out at a size of its own
    /// adds its letters to it.
    #[test]
    fn a_scaled_line_adds_no_letters_to_the_font_atlas() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        // Fonts set on a context take effect from its next pass.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let before = atlas_after(&ctx, |ui| {
            let _galley = line(ui, 30.0);
        });
        let after = atlas_after(&ctx, |ui| {
            let size = line(ui, 30.0).size();
            for step in 1..=20 {
                let scale = 1.0 + 0.15 * step as f32 / 20.0;
                let grown = super::scaled(line(ui, 30.0), scale).size();
                assert!((grown.x - size.x * scale).abs() < 0.01, "step {step}");
                assert!((grown.y - size.y * scale).abs() < 0.01, "step {step}");
            }
        });
        assert!(before == after, "a scaled line added letters");
        let resized = atlas_after(&ctx, |ui| {
            let _galley = line(ui, 31.5);
        });
        assert!(after != resized, "a size of its own adds its letters");
    }

    /// Whether every letter `galley` draws has its middle inside the span
    /// its glyph says it takes.
    fn letters_in_place(galley: &egui::Galley) -> bool {
        galley.rows.iter().all(|placed| {
            let row = &placed.row;
            row.glyphs.iter().all(|glyph| {
                if glyph.uv_rect.is_nothing() {
                    return true;
                }
                let first = glyph.first_vertex as usize;
                let quad = &row.visuals.mesh.vertices[first..first + 4];
                let middle = quad.iter().map(|vertex| vertex.pos.x).sum::<f32>() / 4.0;
                (glyph.pos.x..=glyph.max_x()).contains(&middle)
            })
        })
    }

    /// A scaled line's glyphs say where its letters now are. An emoji's
    /// picture is painted from its glyph, so on a growing line it would
    /// otherwise stay where the emoji was laid out, off its place by more
    /// the further along the line it is.
    #[test]
    fn a_scaled_line_keeps_each_glyph_under_its_letter() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        // Fonts set on a context take effect from its next pass.
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let text = "Words of a song that goes on \u{1F600} and on";
            let laid_out = line_of(ui, text, 30.0);
            assert!(letters_in_place(&laid_out), "as laid out");
            for scale in [0.935, 1.05, 1.075] {
                let scaled = super::scaled(laid_out.clone(), scale);
                assert!(letters_in_place(&scaled), "scaled by {scale}");
            }
        });
        output.textures_delta.clear();
    }

    /// The backdrop is one layer as dark as the three it was: the art at 180
    /// of 255, under black at 120, under a gradient to black that reached 95
    /// at the bottom. Without art the same black lies over the bare window.
    #[test]
    fn the_backdrop_is_one_layer_as_dark_as_the_three_it_was() {
        let veiled = 1.0 - 120.0 / 255.0;
        let shaded = veiled * (1.0 - 95.0 / 255.0);
        let (tint, veil) = super::backdrop_layers(Some(true));
        let art = |light: f32| (180.0 * light).round() as u8;
        assert_eq!(tint, Some([art(veiled), art(shaded)]));
        assert_eq!(tint, Some([95, 60]));
        assert_eq!(veil, None, "art that fills its picture needs no black");
        assert_eq!(super::backdrop_layers(None), (None, Some([120, 170])));
    }

    /// A cover with see-through parts shows the window through them, and
    /// only black over the whole view darkens that. So it is the art at 180
    /// under the two blacks as one, which leaves the art as dark as before.
    #[test]
    fn a_see_through_cover_keeps_the_black_over_it() {
        let (tint, veil) = super::backdrop_layers(Some(false));
        assert_eq!(tint, Some([180, 180]));
        assert_eq!(veil, Some([120, 170]));
        let under = |veil: u8| (180.0 * (1.0 - f32::from(veil) / 255.0)).round() as u8;
        let (whole, _) = super::backdrop_layers(Some(true));
        assert_eq!(whole, Some([under(120), under(170)]));
    }

    #[test]
    fn fullscreen_backdrop_prefers_small_art_with_large_art_as_fallback() {
        assert_eq!(
            preferred_backdrop_art(Some("small"), Some("large")),
            Some("small")
        );
        assert_eq!(preferred_backdrop_art(None, Some("large")), Some("large"));
        assert_eq!(preferred_backdrop_art(None, None), None);
    }

    #[test]
    fn fullscreen_content_width_never_inverts_a_narrow_viewport() {
        for viewport_width in [0.0, 24.0, 47.0, 48.0, 64.0, 760.0, 2_000.0] {
            let width = fullscreen_content_width(viewport_width);
            assert!(width >= 0.0);
            assert!(width <= (viewport_width - 48.0).max(0.0));
        }
        assert_eq!(fullscreen_content_width(47.0), 0.0);
        assert_eq!(fullscreen_content_width(2_000.0), 960.0);
    }

    /// A white picture ends up as dark as the dimmed art, and full white
    /// words on it above WCAG's 7:1.
    #[test]
    fn white_is_dimmed_until_the_words_read_on_it() {
        let dim = super::backdrop_dim(1.0);
        let linear = |value: f32| ((value + 0.055) / 1.055).powf(2.4);
        let contrast = 1.05 / (linear(dim) + 0.05);
        assert!(contrast >= 7.0, "{contrast}");
    }

    #[test]
    fn a_dark_picture_is_dimmed_less_but_never_left_alone() {
        assert!(super::backdrop_dim(0.1) > super::backdrop_dim(1.0));
        assert!(super::backdrop_dim(0.0) <= 0.32);
    }
}
