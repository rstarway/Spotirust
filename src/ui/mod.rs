//! Window layout: panels, overlays, keyboard shortcuts.

use std::sync::Arc;

mod app_menu;
pub mod artist;
mod card_menu;
pub mod collection;
pub(crate) mod devices;
mod dialogs;
pub(crate) mod friends;
pub mod home;
mod keys;
pub mod library;
mod line;
pub mod login;
pub(crate) mod lyrics;
pub(crate) mod mini;
pub mod new_releases;
pub mod now_playing;
pub mod palette;
pub mod player_bar;
mod prerelease;
pub mod queue;
pub mod radio;
pub mod search;
pub mod settings;
pub mod show;
pub mod sidebar;
pub mod skin_cards;
mod soloist;
pub mod topbar;
mod transition;
mod update;
pub mod widgets;
pub mod winamp;

use egui::{Align2, Color32, Context, CornerRadius, Frame, Id, Margin, Rect, Stroke, vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::backend::AuthStatus;
use crate::model::{Action, Loadable, Page, ToastKind};
use crate::theme::{self, Icon};

/// Keep in-flight gestures on their original output, even when a Connect
/// snapshot has only a device name.
fn playback_target_key(app: &App, now: Option<&crate::app::NowPlaying>) -> u64 {
    match app.target() {
        crate::app::Target::Local => egui::util::hash("local"),
        crate::app::Target::Remote(Some(id)) => egui::util::hash(("remote", id)),
        // A remote playback snapshot may omit the device id.
        crate::app::Target::Remote(None) => {
            egui::util::hash(("unnamed", now.and_then(|item| item.device_name.as_deref())))
        }
    }
}

/// Forget transient listener data even when a new identity arrives without
/// first drawing the sign-in screen. Keep geometry and application settings.
pub(crate) fn clear_listener_state(ctx: &Context) {
    use crate::api::models::{Album, Artist, Playlist, Show};

    palette::close(ctx);
    egui::Popup::close_all(ctx);
    egui::DragAndDrop::clear_payload(ctx);
    ctx.stop_dragging();
    player_bar::end_tint_session(ctx);
    player_bar::forget_playlist_picker(ctx);
    settings::clear_search(ctx);
    home::set_tile_art(ctx, None);
    ctx.memory_mut(|memory| {
        memory.stop_text_input();
        let data = &mut memory.data;
        // TextEdit keeps undo snapshots separately from the visible buffers.
        data.remove_by_type::<egui::text_edit::TextEditState>();
        data.remove_by_type::<egui::text::CCursorRange>();
        data.remove_by_type::<widgets::PlaylistQuery>();
        let preview = loading_preview_id();
        data.remove::<(Id, Arc<Playlist>)>(preview);
        data.remove::<(Id, Arc<Album>)>(preview);
        data.remove::<(Id, Arc<Artist>)>(preview);
        data.remove::<(Id, Arc<Show>)>(preview);
    });
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let ctx = &ctx;
    keys::handle(app, ctx);
    if cfg!(feature = "demo") {
        for path in winamp::dropped_skins(ctx) {
            app.actions.push(Action::InstallSkin(path));
        }
    }
    let signed_in = app.is_connected() && app.user.is_some();
    let connecting = matches!(app.auth, AuthStatus::Connecting | AuthStatus::Starting)
        || (app.is_connected() && app.user.is_none());
    if !signed_in {
        if palette::is_open(ctx) {
            palette::close(ctx);
        }
        player_bar::end_tint_session(ctx);
        login::show(app, ui, connecting);
        update::show(app, ctx);
        toasts(app, ctx, 20.0);
        caption_buttons(ui, app);
        fastframe_titlebar::resize(ui);
        return;
    }
    let soloist_view = app.soloist_view();
    if soloist_view != crate::app::SoloistView::App {
        if palette::is_open(ctx) {
            palette::close(ctx);
        }
        player_bar::end_tint_session(ctx);
        if soloist_view == crate::app::SoloistView::Loading {
            login::show(app, ui, true);
        } else {
            soloist::onboarding(app, ui);
        }
        toasts(app, ctx, 20.0);
        caption_buttons(ui, app);
        fastframe_titlebar::resize(ui);
        return;
    }
    #[cfg(feature = "milkdrop")]
    if app.immersive() {
        if lyrics::immersive(app, ui) {
            player_bar::show(app, ui);
        }
        lyrics::immersive_click(app, ui);
        devices::popup(app, ctx);
        dialogs::show(app, ctx);
        toasts(app, ctx, theme::PLAYER_BAR_HEIGHT + 16.0);
        return;
    }
    if titlebar_spans_window(cfg!(target_os = "macos"), fastframe_titlebar::enabled()) {
        fastframe_titlebar::drag(
            ui,
            Rect::from_min_size(
                ui.max_rect().min,
                vec2(
                    ui.max_rect().width(),
                    if app.lyrics_fullscreen.is_some() {
                        lyrics::CAPTION_HEIGHT
                    } else {
                        theme::top_bar_height() + theme::titlebar_inset(ui.ctx())
                    },
                ),
            ),
        );
    }
    if app.lyrics_fullscreen.is_some() {
        player_bar::show(app, ui);
        lyrics::fullscreen(app, ui);
    } else {
        // The menu owns the click. Its measuring pass needs no page layout.
        let measuring_menu = topbar::panel(app, ui);
        if measuring_menu {
            return;
        }
        player_bar::show(app, ui);
        columns(app, ui);
    }
    keep_room_for_panels(app, ctx);
    devices::popup(app, ctx);
    dialogs::show(app, ctx);
    palette::show(app, ctx);
    update::show(app, ctx);
    widgets::drag_ghost(ctx, &app.palette, app.locale, app.backend.art());
    toasts(app, ctx, theme::PLAYER_BAR_HEIGHT + 16.0);
    caption_buttons(ui, app);
    fastframe_titlebar::resize(ui);
}

/// Below this width the page would have less than 240 points after the
/// outer gutters and page padding. Give the open panel its own view.
const COMPACT_PAGE: f32 = 240.0 + 2.0 * (theme::SHELL_GAP as f32 + widgets::PAGE_PADDING);

pub(crate) fn right_only(ctx: &Context) -> bool {
    ctx.content_rect().width() < COMPACT_PAGE + theme::SIDE_PANEL_MIN_WIDTH
}

fn has_right_panel(app: &App, ctx: &Context) -> bool {
    app.show_queue_panel
        || app.show_lyrics_panel
        || app.show_friends_panel
        || now_playing::visible(app, ctx)
}

pub(crate) fn page_obscured(app: &App, ctx: &Context) -> bool {
    app.compact_library || (right_only(ctx) && has_right_panel(app, ctx))
}

fn library_room(app: &App, ctx: &Context) -> f32 {
    let beside = if has_right_panel(app, ctx) {
        theme::SIDE_PANEL_MIN_WIDTH
    } else {
        0.0
    };
    ctx.content_rect().width() - COMPACT_PAGE - beside
}

pub(crate) fn library_fits(app: &App, ctx: &Context) -> bool {
    library_room(app, ctx) >= SIDEBAR_MIN_WIDTH
}

fn rail_fits(app: &App, ctx: &Context) -> bool {
    library_room(app, ctx) >= sidebar::COLLAPSED_WIDTH
}

pub(crate) fn library_visible(app: &App, ctx: &Context) -> bool {
    app.compact_library || (app.settings.sidebar_visible && rail_fits(app, ctx))
}

fn columns(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    if app.compact_library {
        sidebar::show(app, ui);
        return;
    }
    if library_visible(app, &ctx) {
        sidebar::show(app, ui);
    }
    if app.show_queue_panel {
        queue::side_panel(app, ui);
    } else if app.show_lyrics_panel {
        lyrics::side_panel(app, ui);
    } else if app.show_friends_panel {
        friends::side_panel(app, ui);
    } else if now_playing::visible(app, &ctx) {
        now_playing::side_panel(app, ui);
    } else {
        transition::panel_closed(&ctx);
        now_playing::collapsed_rail(app, ui);
        central(app, ui);
        return;
    }
    if !right_only(&ctx) {
        central(app, ui);
    }
}

/// Below this height a full header and the usual padding can hide the first row.
const COMPACT_PANEL_HEIGHT: f32 = 152.0;

/// Give the collapsed library a finite viewport for its virtualized list.
fn short_panel(ui: &mut egui::Ui, id: &str, body: impl FnOnce(&mut egui::Ui)) {
    if ui.available_height() >= COMPACT_PANEL_HEIGHT {
        body(ui);
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt(("short-panel", id))
        .min_scrolled_height(0.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_height(COMPACT_PANEL_HEIGHT);
            body(ui);
        });
}

/// The centre column keeps the 500 points reserved by automatic Now Playing
/// (780 points shared with the 280-point panel). The header spans all columns.
pub(crate) const PAGE_MIN_WIDTH: f32 = 500.0;

fn main_min_width(sidebar: f32, right_panel: bool) -> f32 {
    let right = if right_panel {
        theme::SIDE_PANEL_MIN_WIDTH
    } else {
        0.0
    };
    (sidebar + right + PAGE_MIN_WIDTH).max(crate::window::MAIN_MIN_SIZE[0])
}

/// The sidebar's narrowest width.
pub(crate) const SIDEBAR_MIN_WIDTH: f32 = 210.0;

/// Reserve room for explicitly opened panels and release it when they close.
/// Tiling window managers can ignore the minimum, so the panels still yield.
///
/// Full-screen lyrics draw no sidebar or side panel (an open queue becomes a
/// column inside them), so they ask for no room for them. A screen narrower
/// than the panels' minimum, such as a portrait monitor, then holds the
/// full-screen window without a minimum wider than itself (#783).
fn keep_room_for_panels(app: &App, ctx: &Context) {
    if crate::window::fixed_size() {
        return;
    }
    let panels = app.lyrics_fullscreen.is_none() && !right_only(ctx) && !app.compact_library;
    let width = main_min_width(
        if panels {
            sidebar::minimum_width(app)
        } else {
            0.0
        },
        panels
            && (app.show_queue_panel
                || app.show_lyrics_panel
                || app.show_friends_panel
                // Automatic Now Playing must be able to disappear on shrink.
                || (app.now_playing_open == Some(true) && now_playing::visible(app, ctx))),
    )
    .round();
    let id = Id::unique("main-min-width");
    // egui-winit multiplies viewport commands by both native DPI and
    // app zoom. Keep the system minimum in desktop units across zooms.
    let zoom = ctx.zoom_factor();
    let dpi = ctx.pixels_per_point();
    let size = vec2(width, crate::window::MAIN_MIN_SIZE[1]) / zoom;
    let physical = (size * dpi).round();
    let sent = ctx.data(|data| data.get_temp::<egui::Vec2>(id));
    if sent == Some(physical) {
        return;
    }
    ctx.data_mut(|data| data.insert_temp(id, physical));
    if sent.is_some() || width > crate::window::MAIN_MIN_SIZE[0] {
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(size));
    }
}

/// How a resizable side panel fits beside the page.
pub(crate) struct PanelFit {
    /// The widths the panel may take this frame.
    pub range: std::ops::RangeInclusive<f32>,
    /// Whether the room the page needs holds the panel under the width the
    /// person chose for it.
    pub yielding: bool,
    pub single: bool,
}

impl PanelFit {
    fn single(ui: &egui::Ui) -> Self {
        let width = ui.available_width();
        Self {
            range: width..=width,
            yielding: true,
            single: true,
        }
    }
}

fn right_panel_fit(
    ui: &egui::Ui,
    id: &str,
    range: std::ops::RangeInclusive<f32>,
    chosen: f32,
) -> PanelFit {
    if right_only(ui.ctx()) {
        PanelFit::single(ui)
    } else {
        yielding_panel(ui, id, range, chosen, ui.available_width() - PAGE_MIN_WIDTH)
    }
}

/// `room` is the space left for this panel after reserving the centre column
/// and any other panel. Yield down to the minimum without overwriting the
/// chosen width, so it can return when the window widens.
pub(crate) fn yielding_panel(
    ui: &egui::Ui,
    id: &str,
    range: std::ops::RangeInclusive<f32>,
    chosen: f32,
    room: f32,
) -> PanelFit {
    let (min, max) = range.into_inner();
    let max = max.min(room).max(min);
    let width = chosen.clamp(min, max);
    // egui remembers the width the panel last drew at. While nobody drags
    // its handle, hand it back the chosen width, either way: a resize made
    // elsewhere (the fullscreen queue column shares the queue width) shows
    // here too, and the panel never writes a stale width back over it.
    let ctx = ui.ctx();
    let id = ui.make_persistent_id(id);
    if !ctx.is_being_dragged(id.with("__resize"))
        && let Some(mut state) = egui::containers::panel::PanelState::load(ctx, id)
        && (state.outer_rect.width() - width).abs() > 0.5
    {
        state.outer_rect.set_width(width);
        ctx.data_mut(|data| data.insert_persisted(id, state));
    }
    PanelFit {
        range: min..=max,
        yielding: max < chosen - 0.5,
        single: false,
    }
}

/// Whether the person is dragging the resize handle of the panel `id`
/// shown in `ui` right now.
pub(crate) fn panel_dragged(ui: &egui::Ui, id: &str) -> bool {
    ui.ctx()
        .is_being_dragged(ui.make_persistent_id(id).with("__resize"))
}

/// Whether a panel's new width is one the person chose: it moved while not
/// held back by the page, or by their own drag.
pub(crate) fn panel_width_chosen(ui: &egui::Ui, id: &str, fit: &PanelFit) -> bool {
    !fit.single && (!fit.yielding || panel_dragged(ui, id))
}

/// The id of the panel `id` shown in the root `Ui`, as the app shows its
/// side panels and player bar.
#[cfg(test)]
pub(crate) fn root_panel_id(id: &str) -> Id {
    egui::ViewportId::ROOT.root_ui_id().with(id)
}

fn loading_preview_id() -> Id {
    Id::unique("collection-loading-preview")
}

/// Keeps the most recent loading preview of each metadata type available to
/// the loaded hero as an artwork fallback. The fixed typed slot bounds this to
/// one playlist, album, artist, and show instead of scanning known metadata on
/// every loaded frame.
fn loading_preview<T>(
    ctx: &Context,
    key: &str,
    details: &Loadable<T>,
    known: impl FnOnce() -> Option<T>,
) -> Option<Arc<T>>
where
    T: Send + Sync + 'static,
{
    let memory_id = loading_preview_id();
    let key = Id::unique(key);
    if details.get().is_some() {
        ctx.data(|data| data.get_temp::<(Id, Arc<T>)>(memory_id))
            .filter(|(stored_key, _)| *stored_key == key)
            .map(|(_, preview)| preview)
    } else {
        let preview = known().map(Arc::new);
        ctx.data_mut(|data| match &preview {
            Some(preview) => {
                data.insert_temp(memory_id, (key, Arc::clone(preview)));
            }
            None => data.remove::<(Id, Arc<T>)>(memory_id),
        });
        preview
    }
}

fn page_tint(app: &mut App, ctx: &Context) -> Option<Color32> {
    let page = app.page().clone();
    let image = match &page {
        Page::Home => home::tile_art_url(ctx),
        Page::User(id) => {
            if !app.settings.accent_from_art {
                return None;
            }
            // The profile does not inherit the currently playing album’s tint.
            let image = collection::profile_image(app, id).map(str::to_owned);
            return app.tint_for(image.as_deref()).or(Some(if app.palette.dark {
                Color32::from_gray(72)
            } else {
                Color32::from_gray(204)
            }));
        }
        Page::Playlist(id) => app
            .playlist_pages
            .get(id)
            .and_then(|page| page.playlist.get())
            .or_else(|| app.known_playlist(id))
            .and_then(|playlist| playlist.cover_image(64))
            .map(str::to_string),
        Page::Album(id) => app
            .album_pages
            .get(id)
            .and_then(|page| page.album.get())
            .or_else(|| app.known_album(id))
            .and_then(|album| pick_image(&album.images, 64))
            .map(str::to_string),
        Page::Artist(id) => app
            .artist_pages
            .get(id)
            .and_then(|page| page.artist.get())
            .or_else(|| app.known_artist(id))
            .and_then(|artist| {
                app.artist_headers
                    .get(&artist.uri)
                    .map(String::as_str)
                    .or_else(|| pick_image(&artist.images, 64))
            })
            .map(str::to_string),
        Page::Show(id) => app
            .show_pages
            .get(id)
            .and_then(|page| page.show.get())
            .or_else(|| app.known_show(id))
            .and_then(|show| pick_image(&show.images, 64))
            .map(str::to_string),
        Page::Radio(seed) => pick_image(&app.radio_images(seed), 64).map(str::to_string),
        Page::LikedSongs | Page::LikedByArtist(_) => {
            return app
                .settings
                .accent_from_art
                .then_some(Color32::from_rgb(0x50, 0x38, 0xc8));
        }
        _ => None,
    };
    if !app.settings.accent_from_art && image.is_some() {
        return None;
    }
    match image {
        Some(url) => app.tint_for(Some(&url)).or_else(|| app.now_playing_tint()),
        None => app.now_playing_tint(),
    }
}

/// A restored page can be evicted while its scroll position is still recent.
/// Only the initial load replaces the page. Appending more rows or refreshing
/// visible items must not restart scrolling.
fn showing_placeholder(app: &App, page: &Page) -> bool {
    fn waiting_for_rows<T>(list: &crate::model::PagedList<T>) -> bool {
        // A failed first batch also sets loaded_once. Keep the error and
        // retry screens separate until we have rows or a confirmed empty list.
        list.items.is_empty()
            && list.windows.is_empty()
            && (!list.loaded_once || list.loading || list.error.is_some())
    }
    match page {
        Page::Playlist(id) => app
            .playlist_pages
            .get(id)
            .is_none_or(|p| p.playlist.get().is_none() || waiting_for_rows(&p.items)),
        Page::Album(id) => app
            .album_pages
            .get(id)
            .is_none_or(|p| p.album.get().is_none() || waiting_for_rows(&p.tracks)),
        Page::Show(id) => app
            .show_pages
            .get(id)
            .is_none_or(|p| p.show.get().is_none() || waiting_for_rows(&p.episodes)),
        Page::Artist(id) => app
            .artist_pages
            .get(id)
            .is_none_or(|p| p.artist.get().is_none()),
        Page::Radio(seed) => app
            .radio_pages
            .get(seed)
            .is_none_or(|p| p.songs.get().is_none()),
        _ => false,
    }
}

// Match eight shelf cards and their seven gaps. Use logical points so
// Windows scaling and the user's zoom take effect before this limit.
const PAGE_WIDTH: f32 = 8.0 * widgets::CARD_WIDTH + 7.0 * widgets::CARD_GAP / 2.0;

#[derive(Clone, Copy)]
enum Column {
    Home,
    Detail,
    Settings,
    Standard,
}

impl Column {
    fn for_page(page: &Page) -> Self {
        match page {
            Page::Home | Page::HomeSection(_) => Self::Home,
            Page::Artist(_)
            | Page::Playlist(_)
            | Page::Album(_)
            | Page::LikedSongs
            | Page::LikedByArtist(_) => Self::Detail,
            Page::Settings => Self::Settings,
            _ => Self::Standard,
        }
    }

    fn limit(self) -> f32 {
        match self {
            Self::Home => 12.0 * widgets::CardLayout::WIDE.width(),
            Self::Detail => 10.0 * widgets::CardLayout::WIDE.width(),
            Self::Settings => settings::GROUP_WIDTH,
            Self::Standard => PAGE_WIDTH,
        }
    }
}

fn page_column(mut bounds: Rect, limit: f32) -> Rect {
    let inset = ((bounds.width() - limit) * 0.5).max(0.0).floor();
    bounds.min.x += inset;
    bounds.max.x = (bounds.min.x + limit).min(bounds.max.x);
    bounds
}

// Keep scrolling and the header wash full width. Only the content moves
// inward on wide displays. The sticky controls reuse the same horizontal span.
fn page_body(ui: &mut egui::Ui, column: Column, draw: impl FnOnce(&mut egui::Ui)) -> Rect {
    let padding = if matches!(column, Column::Home) {
        ((ui.available_width() - widgets::WIDE_HOME_MIN) * 0.5).clamp(widgets::PAGE_PADDING, 40.0)
            as i8
    } else {
        widgets::PAGE_PADDING as i8
    };
    let margin = Margin {
        left: padding,
        right: padding,
        top: 12,
        bottom: 48,
    };
    let available = ui.available_rect_before_wrap();
    let bounds = page_column(available - margin, column.limit());
    let mut body = ui.new_child(egui::UiBuilder::new().max_rect(bounds));
    body.set_min_width(bounds.width());
    draw(&mut body);
    let used = body.min_rect() + margin;
    ui.advance_cursor_after_rect(available.with_max_y(used.bottom()));
    bounds
}

fn central(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let tint = page_tint(app, ui.ctx());
    let gap = theme::SHELL_GAP;
    egui::CentralPanel::default()
        .frame(Frame::new().fill(palette.window).inner_margin(Margin {
            left: gap,
            right: gap,
            top: 0,
            bottom: 0,
        }))
        .show(ui, |ui| {
            Frame::new()
                .fill(palette.panel)
                .corner_radius(CornerRadius::same(theme::RADIUS))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    let rect = ui.max_rect();
                    ui.shrink_clip_rect(rect);
                    let page = app.page().clone();
                    let overview = matches!(
                        page,
                        Page::Home
                            | Page::HomeSection(_)
                            | Page::Search
                            | Page::Settings
                            | Page::Queue
                    );
                    let placeholder = showing_placeholder(app, &page);
                    let visit = app.page_scroll.visit(&page, placeholder);
                    let scrolled = app.page_scroll.offset();
                    let countdown = matches!(&page, Page::Album(id)
                        if app.album_pages.get(id).is_some_and(|page| page.prerelease.is_some()));
                    let wash = if countdown {
                        None
                    } else {
                        animated_wash(ui.ctx(), header_wash(&palette, overview, tint), app.budget)
                    };
                    if let Some((top, bottom)) = wash {
                        let clipped = ui.clip_rect().intersect(rect);
                        let mut wash_ui = ui.new_child(egui::UiBuilder::new().max_rect(clipped));
                        wash_ui.set_clip_rect(clipped);
                        widgets::paint_vertical_gradient(
                            &wash_ui,
                            header_rect(rect, scrolled),
                            top,
                            bottom,
                        );
                    }
                    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                    ui.spacing_mut().scroll.fade.strength = 0.0;
                    if app.dialog.is_none() && page != Page::Settings {
                        if app.soloist_waiting() {
                            soloist::banner(app, ui);
                        } else if app.audio_key_banner {
                            audio_key_banner(app, ui);
                        } else if app.slow_banner {
                            slow_banner(app, ui);
                        }
                    }
                    let scroll = crate::autoscroll::show_page(ui, visit, |ui| {
                        let column = page_body(ui, Column::for_page(&page), |ui| {
                            transition::page(ui, &page, app.budget);
                            match page {
                                Page::Home => home::show(app, ui),
                                Page::HomeSection(section) => home::section_page(app, ui, section),
                                Page::TopSongs => collection::top_songs(app, ui),
                                Page::NewReleases => new_releases::page(app, ui),
                                Page::Search => search::show(app, ui),
                                Page::LikedSongs => collection::liked(app, ui),
                                Page::LikedByArtist(_) => collection::liked_page(app, ui, page),
                                Page::Albums | Page::Artists | Page::Podcasts | Page::Episodes => {
                                    library::show(app, ui, page)
                                }
                                Page::Playlist(id) => collection::playlist_page(app, ui, &id, wash),
                                Page::Album(id) => collection::album(app, ui, &id),
                                Page::Artist(id) => artist::show(app, ui, &id, wash),
                                Page::User(id) => collection::profile(app, ui, &id),
                                Page::Show(id) => show::show(app, ui, &id),
                                Page::Radio(seed) => radio::radio(app, ui, &seed),
                                Page::Queue => queue::page(app, ui),
                                Page::Settings => settings::show(app, ui),
                            }
                        });
                        if app.dialog.is_none() && !app.show_devices {
                            keys::scroll_page(ui);
                        }
                        column
                    });
                    let offset = scroll.state.clamped_offset().y;
                    app.page_scroll.record(offset);
                    header_shadow(ui, scroll.inner_rect, offset, palette.dark);
                    sticky_page_header(app, ui, rect, scroll.inner, offset, tint);
                });
        });
}

/// Official Spotify Desktop sticky scrolled header bar (`[Green Play] Title`)
/// that smoothly fades in at the top of Artist / Playlist / Album / Liked pages
/// once the user scrolls past the hero banner.
fn sticky_page_header(
    app: &mut App,
    ui: &mut egui::Ui,
    card_rect: Rect,
    column: Rect,
    scrolled: f32,
    tint: Option<Color32>,
) {
    // The intent may own the playback list for the entire filtered table.
    // Consume it on this pass even when the sticky bar is still hidden.
    let header = ui.data_mut(|d| d.remove_temp::<collection::HeaderPlay>(collection::header_id()));
    let alpha = ((scrolled - 210.0) / 60.0).clamp(0.0, 1.0);
    if alpha <= 0.01 {
        return;
    }
    let page = app.page().clone();
    let (title, context_uri): (String, Option<String>) = match &page {
        Page::User(id) => (collection::profile_name(app, id).to_owned(), None),
        Page::Artist(id) => {
            let Some(artist) = app
                .artist_pages
                .get(id)
                .and_then(|p| p.artist.get())
                .or_else(|| app.known_artist(id))
            else {
                return;
            };
            (artist.name.clone(), Some(artist.uri.clone()))
        }
        Page::Playlist(id) => {
            let Some(pl) = app
                .playlist_pages
                .get(id)
                .and_then(|p| p.playlist.get())
                .or_else(|| app.known_playlist(id))
            else {
                return;
            };
            (pl.name.clone(), Some(pl.uri.clone()))
        }
        Page::Album(id) => {
            let Some(al) = app
                .album_pages
                .get(id)
                .and_then(|p| p.album.get())
                .or_else(|| app.known_album(id))
            else {
                return;
            };
            (al.name.clone(), Some(al.uri.clone()))
        }
        Page::LikedByArtist(_) => (
            crate::i18n::gettext(app.locale, "Liked Songs").into_owned(),
            None,
        ),
        Page::LikedSongs => (
            crate::i18n::gettext(app.locale, "Liked Songs").into_owned(),
            app.user
                .as_ref()
                .map(|u| crate::link::liked_songs_uri(&u.id)),
        ),
        _ => return,
    };

    let palette = app.palette;
    let bar_h = 60.0;
    let bar_rect = Rect::from_min_size(card_rect.min, vec2(card_rect.width(), bar_h));
    let bg_base = tint
        .map(|t| blend(palette.panel, t, 0.55))
        .unwrap_or(palette.panel);
    let bg = Color32::from_rgba_unmultiplied(
        bg_base.r(),
        bg_base.g(),
        bg_base.b(),
        (255.0 * alpha) as u8,
    );
    let top_corners = CornerRadius {
        nw: theme::RADIUS,
        ne: theme::RADIUS,
        sw: 0,
        se: 0,
    };
    ui.painter().rect_filled(bar_rect, top_corners, bg);
    // Own the covered rows without adding an empty keyboard tab stop.
    // Leave the scrollbar uncovered and register Play above this shield.
    let shield = bar_rect.with_max_x(bar_rect.right() - ui.spacing().scroll.bar_width);
    ui.interact(
        shield,
        ui.make_persistent_id("sticky-shield"),
        egui::Sense::click() - egui::Sense::focusable_noninteractive(),
    );

    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("sticky-header", &page))
            .max_rect(
                bar_rect
                    .with_min_x(column.left() - 4.0)
                    .with_max_x(column.right() + 4.0),
            )
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.set_opacity(alpha);
    if let Some(uri) = context_uri {
        let here = app.playing_context_uri().as_deref() == Some(uri.as_str());
        let playing = here && app.believed_playing();
        let pass = ui.ctx().cumulative_pass_nr();
        let intent = if matches!(page, Page::Artist(_)) {
            if app.play_pending(&uri) {
                None
            } else if here {
                Some(Action::TogglePlay)
            } else {
                Some(Action::PlayContext {
                    uri: uri.clone(),
                    offset_uri: None,
                    offset_index: None,
                })
            }
        } else {
            header
                .filter(|header| header.uri == uri && header.pass == pass)
                .and_then(|header| header.action)
        };
        if child
            .add_enabled_ui(intent.is_some(), |child| {
                theme::circle_button(
                    child,
                    if playing {
                        Icon::PauseFilled
                    } else {
                        Icon::PlayFilled
                    },
                    42.0,
                    palette.accent,
                    palette.accent_hover,
                    palette.on_accent,
                    &crate::i18n::gettext(app.locale, if playing { "Pause" } else { "Play" }),
                )
            })
            .inner
            .clicked()
            && let Some(action) = intent
        {
            app.actions.push(action);
        }
        child.add_space(12.0);
    }
    child.add(
        egui::Label::new(
            egui::RichText::new(title)
                .font(theme::bold(21.0))
                .color(palette.text),
        )
        .truncate(),
    );
}

/// Where the "Why?" link of the slow-app banner leads.
const SLOW_BANNER_GUIDE: &str = "https://spotifast.rocks/troubleshooting/#rate-limits";
/// Where the "Why?" link of the audio-key banner leads.
pub const AUDIO_KEY_GUIDE: &str = "https://spotifast.rocks/troubleshooting/#audio-key";

/// A strip under the top bar suggesting a personal app, after Spotify
/// told the shared app, which only listeners signed in before 0.14.2 still
/// use, that it sent too many requests. It stays put while the
/// page scrolls, and goes when it is closed.
fn slow_banner(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::gettext;
    let locale = app.locale;
    banner(
        app,
        ui,
        &gettext(locale, "Spotify is being slow on the shared sign-in."),
        &gettext(
            locale,
            "Spotifast no longer offers the shared sign-in, and Spotify can stop accepting it at any time. Register Spotifast and you won't have to wait.",
        ),
        false,
        vec![
            (
                gettext(locale, "Register Spotifast"),
                Action::OpenPersonalAppSetup,
            ),
            (
                // Translators: a button that opens a page explaining why
                // the banner it sits in appeared.
                gettext(locale, "Why?"),
                Action::OpenUrl(SLOW_BANNER_GUIDE.into()),
            ),
        ],
        Some(Action::CloseSlowBanner),
    );
}

/// A strip under the top bar after Spotify refused the key that decrypts a
/// song on this computer, offering another Spotify device, which fetches
/// its own audio, and the guide's explanation.
fn audio_key_banner(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::gettext;
    let locale = app.locale;
    banner(
        app,
        ui,
        &gettext(
            locale,
            "Spotify won't let this computer play this song right now.",
        ),
        &gettext(
            locale,
            "Spotify refused the key that unlocks the audio. Spotifast can't fix that, but it sometimes clears up on its own. You can still play on your phone or another Spotify device.",
        ),
        false,
        vec![
            (
                gettext(locale, "Play on another device"),
                Action::PlayOnAnotherDevice,
            ),
            (
                gettext(locale, "Why?"),
                Action::OpenUrl(AUDIO_KEY_GUIDE.into()),
            ),
        ],
        Some(Action::CloseAudioKeyBanner),
    );
}

/// A notice under the top bar: a bold line, with a spinner while `busy`, a
/// sentence or two, its buttons with the main one first, and a close button
/// unless the notice goes by itself.
fn banner(
    app: &mut App,
    ui: &mut egui::Ui,
    title: &str,
    text: &str,
    busy: bool,
    buttons: Vec<(std::borrow::Cow<'static, str>, Action)>,
    close: Option<Action>,
) {
    use crate::i18n::gettext;
    let palette = app.palette;
    let locale = app.locale;
    Frame::new()
        .outer_margin(Margin {
            left: widgets::PAGE_PADDING as i8,
            right: widgets::PAGE_PADDING as i8,
            top: 0,
            bottom: 8,
        })
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS))
        .inner_margin(Margin {
            left: 16,
            right: 6,
            top: 12,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if let Some(close) = close
                    && theme::icon_button(
                        ui,
                        Icon::X,
                        16.0,
                        palette.secondary,
                        palette.text,
                        &gettext(locale, "Close banner"),
                    )
                    .clicked()
                {
                    app.actions.push(close);
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                    ui.horizontal(|ui| {
                        if busy {
                            theme::spinner(ui, 14.0, palette.accent);
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(title)
                                    .font(theme::bold(14.0))
                                    .color(palette.text),
                            )
                            .wrap(),
                        );
                    });
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(text)
                                .font(theme::regular(13.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    if !buttons.is_empty() {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (index, (label, action)) in buttons.into_iter().enumerate() {
                                if theme::pill_button(ui, &palette, &label, index == 0).clicked() {
                                    app.actions.push(action);
                                }
                            }
                        });
                    }
                });
            });
        });
}

/// The gradient behind a page's header, top to bottom: the art's colour
/// blended into the window, stronger on a cover's own page than on an
/// overview, or else the palette's `tint` fading out, whose alpha is its
/// strength. `None` leaves the plain window.
fn header_wash(
    palette: &theme::Palette,
    overview: bool,
    art: Option<Color32>,
) -> Option<(Color32, Color32)> {
    if let Some(art) = art {
        let strength = match (palette.dark, overview) {
            (true, true) => 0.45,
            (true, false) => 0.85,
            (false, true) => 0.30,
            (false, false) => 0.52,
        };
        return Some((blend(palette.panel, art, strength), palette.panel));
    }
    (palette.tint.a() > 0).then_some((palette.tint, Color32::TRANSPARENT))
}

type Wash = (Color32, Color32);

/// Animate the actual gradient, including transitions to and from no tint.
/// Retarget from the current colour when crossing several tiles quickly.
#[derive(Clone, Copy)]
struct WashFade {
    from: Wash,
    to: Wash,
    start: f64,
}

impl WashFade {
    fn sample(&mut self, now: f64, target: Wash, duration: f64) -> (Wash, bool) {
        if duration <= 0.0 {
            self.from = target;
            self.to = target;
            return (target, false);
        }
        let t = ((now - self.start) / duration).clamp(0.0, 1.0) as f32;
        let eased = t * t * (3.0 - 2.0 * t);
        let current = if t >= 1.0 || self.from == self.to {
            self.to
        } else {
            (
                self.from.0.lerp_to_gamma(self.to.0, eased),
                self.from.1.lerp_to_gamma(self.to.1, eased),
            )
        };
        if target != self.to {
            self.from = current;
            self.to = target;
            self.start = now;
        }
        (current, current != target)
    }
}

fn animated_wash(ctx: &Context, wash: Option<Wash>, budget: crate::power::Budget) -> Option<Wash> {
    use crate::power::Budget;
    let now = ctx.input(|i| i.time);
    let target = wash.unwrap_or((Color32::TRANSPARENT, Color32::TRANSPARENT));
    let duration = if budget == Budget::Background || crate::motion::reduced(ctx) {
        0.0
    } else {
        0.45
    };
    let (current, moving) = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(Id::unique("header-wash-fade"), || WashFade {
            from: target,
            to: target,
            start: now,
        })
        .sample(now, target, duration)
    });
    if moving {
        if budget == Budget::Saver {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(1.0 / 30.0));
        } else {
            ctx.request_repaint();
        }
    }
    (current.0.a() != 0 || current.1.a() != 0).then_some(current)
}

/// Where the header's wash is painted: the top of the panel, moved up by
/// how far the page has scrolled, so it leaves with the hero.
fn header_rect(panel: Rect, scrolled: f32) -> Rect {
    Rect::from_min_size(
        panel.min - vec2(0.0, scrolled.max(0.0)),
        vec2(panel.width(), 340.0),
    )
}

/// The shadow the header casts on a page scrolled under it, deepening over
/// the first few points of scrolling. Dark in both themes, lighter over a
/// light page.
fn header_shadow(ui: &egui::Ui, page: Rect, scrolled: f32, dark: bool) {
    let depth = (scrolled / 24.0).clamp(0.0, 1.0);
    if depth <= 0.0 {
        return;
    }
    let strength = if dark { 110.0 } else { 36.0 };
    let rect = Rect::from_min_size(page.min, vec2(page.width(), 14.0));
    widgets::paint_vertical_gradient(
        ui,
        rect,
        egui::Color32::from_black_alpha((strength * depth) as u8),
        egui::Color32::TRANSPARENT,
    );
}

/// Without a native title bar, the top of every panel drags the window, not
/// only the page's top bar.
const fn titlebar_spans_window(on_macos: bool, custom_titlebar: bool) -> bool {
    on_macos || custom_titlebar
}

/// The full-width header needs room for navigation, Home, the search
/// field, the account and transient status indicators beside the caption.
const TOPBAR_MIN_CONTENT: f32 = 604.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WindowControlsReservation {
    pub topbar_width: f32,
    pub topbar_top: f32,
    pub queue_top: f32,
    pub lyrics_top: f32,
}

/// The caption buttons on the right belong to the outermost header: the
/// queue's or the lyrics' when either panel is open, otherwise the top bar,
/// beside its controls or above them when the page is too narrow.
fn controls_reservation(
    footprint: fastframe_titlebar::Footprint,
    queue: bool,
    lyrics: bool,
    topbar_width: f32,
) -> WindowControlsReservation {
    let mut space = WindowControlsReservation {
        topbar_width: 0.0,
        topbar_top: 0.0,
        queue_top: 0.0,
        lyrics_top: 0.0,
    };
    if footprint.right <= 0.0 {
        return space;
    }
    if queue {
        space.queue_top = footprint.height;
    } else if lyrics {
        space.lyrics_top = footprint.height;
    } else {
        let reserve = footprint.reserve(topbar_width, TOPBAR_MIN_CONTENT);
        space.topbar_width = reserve.inline_width;
        space.topbar_top = reserve.push_down;
    }
    space
}

/// Left-hand Linux controls sit above the sidebar's navigation rows.
pub(super) fn linux_left_controls_inset(ctx: &egui::Context) -> f32 {
    if !cfg!(target_os = "linux") {
        return 0.0;
    }
    let footprint = fastframe_titlebar::footprint(ctx, theme::CUSTOM_TOP_BAR_HEIGHT);
    if footprint.left > 0.0 {
        footprint.height
    } else {
        0.0
    }
}

pub(super) fn window_controls_reservation(
    ctx: &egui::Context,
    queue: bool,
    lyrics: bool,
    topbar_width: f32,
) -> WindowControlsReservation {
    controls_reservation(
        fastframe_titlebar::footprint(ctx, theme::CUSTOM_TOP_BAR_HEIGHT),
        queue,
        lyrics,
        topbar_width,
    )
}

/// Draws the caption buttons over the window's top corners in the palette's
/// colours: Windows' glyphs in the secondary text colour, GNOME's round
/// buttons in the text colour on the hover surface.
fn caption_buttons(ui: &mut egui::Ui, app: &App) {
    let locale = app.locale;
    let (palette, header_height) = if app.lyrics_fullscreen.is_some() {
        (theme::Palette::dark(), lyrics::CAPTION_HEIGHT)
    } else {
        (app.palette, theme::CUSTOM_TOP_BAR_HEIGHT)
    };
    use crate::i18n::gettext;
    let style = fastframe_titlebar::Style {
        icon: if cfg!(target_os = "linux") {
            palette.text
        } else {
            palette.secondary
        },
        button: palette.surface_hover,
        header_height,
    };
    // Literal calls, so xgettext extracts each label.
    let minimize = gettext(locale, "Minimize");
    let maximize = gettext(locale, "Maximize");
    let restore = gettext(locale, "Restore");
    let close = gettext(locale, "Close");
    let labels = fastframe_titlebar::Labels {
        minimize: &minimize,
        maximize: &maximize,
        restore: &restore,
        close: &close,
    };
    fastframe_titlebar::controls(ui, &style, &labels);
}

fn text_contrast(text: Color32, background: Color32) -> f32 {
    let luminance = |color| {
        let c = egui::Rgba::from(color);
        0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
    };
    let fg = luminance(text);
    let bg = luminance(background);
    (fg.max(bg) + 0.05) / (fg.min(bg) + 0.05)
}

pub fn blend(base: Color32, tint: Color32, amount: f32) -> Color32 {
    let a = egui::Rgba::from(base);
    let b = egui::Rgba::from(tint);
    let mixed = a * (1.0 - amount) + b * amount;
    let mut color = Color32::from(mixed);
    color[3] = 255;
    color
}

fn toasts(app: &mut App, ctx: &egui::Context, bottom_offset: f32) {
    if app.toasts.is_empty() {
        return;
    }
    let palette = app.palette;
    egui::Area::new(egui::Id::unique("toasts"))
        .anchor(Align2::RIGHT_BOTTOM, vec2(-20.0, -bottom_offset))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for toast in &app.toasts {
                let (alpha, _) = crate::model::Toast::animation(toast.created.elapsed());
                ui.set_opacity(alpha);
                Frame::new()
                    .fill(palette.overlay)
                    .stroke(Stroke::new(1.0, palette.outline))
                    .corner_radius(CornerRadius::same(theme::RADIUS))
                    .inner_margin(Margin::symmetric(14, 10))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 16,
                        spread: 0,
                        color: palette.shadow,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon, color) = match toast.kind {
                                ToastKind::Info => (Icon::CircleCheck, palette.accent),
                                ToastKind::Error => (Icon::CircleAlert, palette.danger),
                            };
                            theme::icon(ui, icon, 16.0, color);
                            // Laid out at its own width. The area
                            // remembers its size, so after a short toast a
                            // label left to wrap at the area's width broke
                            // long messages on every word.
                            let galley = ui.painter().layout(
                                toast.message.clone(),
                                theme::medium(13.5),
                                palette.text,
                                280.0,
                            );
                            ui.add(egui::Label::new(galley));
                        });
                    });
            }
        });
}

#[cfg(test)]
mod window_chrome_tests {
    use super::*;
    use fastframe_titlebar::Footprint;

    /// Windows' three buttons in its 48-point header.
    const BUTTONS: Footprint = Footprint {
        left: 0.0,
        right: 3.0 * 36.0 + 5.0,
        height: theme::CUSTOM_TOP_BAR_HEIGHT,
    };

    #[test]
    fn the_side_panels_drag_a_window_without_a_native_title_bar() {
        assert!(titlebar_spans_window(true, false));
        assert!(titlebar_spans_window(false, true));
        assert!(!titlebar_spans_window(false, false));
    }

    #[test]
    fn caption_space_belongs_to_the_outermost_header() {
        let values = |footprint, queue, lyrics| {
            let space = controls_reservation(footprint, queue, lyrics, f32::INFINITY);
            [
                space.topbar_width,
                space.topbar_top,
                space.queue_top,
                space.lyrics_top,
            ]
        };
        let [width, height] = [BUTTONS.right, BUTTONS.height];
        assert_eq!(values(BUTTONS, false, false), [width, 0.0, 0.0, 0.0]);
        assert_eq!(values(BUTTONS, true, false), [0.0, 0.0, height, 0.0]);
        assert_eq!(values(BUTTONS, false, true), [0.0, 0.0, 0.0, height]);
        assert_eq!(values(BUTTONS, true, true), [0.0, 0.0, height, 0.0]);
        // No buttons on the right: full screen, the native frame, macOS's
        // traffic lights, or a GNOME layout with them all on the left.
        let none = Footprint {
            left: 50.0,
            ..Footprint::default()
        };
        for (queue, lyrics) in [(false, false), (true, false), (false, true)] {
            assert_eq!(values(none, queue, lyrics), [0.0; 4]);
        }
    }

    #[test]
    fn minimum_windows_window_stacks_caption_space_above_the_topbar() {
        let available = 760.0 - 250.0;
        let space = controls_reservation(BUTTONS, false, false, available);
        assert_eq!(space.topbar_width, 0.0);
        assert_eq!(space.topbar_top, BUTTONS.height);

        let inline =
            controls_reservation(BUTTONS, false, false, TOPBAR_MIN_CONTENT + BUTTONS.right);
        assert_eq!(inline.topbar_width, BUTTONS.right);
        assert_eq!(inline.topbar_top, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_columns_keep_narrow_widths_and_center_wide_content() {
        for page in [Page::Settings, Page::Home, Page::Search, Page::Artists] {
            let limit = Column::for_page(&page).limit();
            for width in [
                240.0,
                436.0,
                800.0,
                limit,
                limit + 1.0,
                1600.0,
                3206.0,
                3840.0,
            ] {
                let viewport = Rect::from_min_size(egui::pos2(276.0, -350.0), vec2(width, 1200.0));
                let column = page_column(viewport, limit);
                assert_eq!(column.width(), width.min(limit));
                assert_eq!(column.y_range(), viewport.y_range());
                assert!((column.center().x - viewport.center().x).abs() < 1.0);
                if width <= limit {
                    assert_eq!(column, viewport);
                }
            }
        }
    }

    #[test]
    fn wide_home_keeps_eight_covers_and_a_hint_of_the_ninth() {
        let ctx = Context::default();
        let mut frame = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1690.0, 900.0))),
                ..Default::default()
            },
            |ui| {
                let column = page_body(ui, Column::Home, |body| {
                    let width = body.available_width();
                    let cards = widgets::CardLayout::home(width);
                    assert_eq!(cards.art(), 172.0);
                    assert_eq!(width - 8.0 * cards.width(), 42.0);
                });
                assert_eq!(column.left(), 40.0);
                assert_eq!(column.width(), 1610.0);
            },
        );
        frame.textures_delta.clear();
        let viewport = Rect::from_min_size(egui::Pos2::ZERO, vec2(1690.0, 1200.0));
        for page in [
            Page::Artist("a".into()),
            Page::Playlist("p".into()),
            Page::Album("b".into()),
            Page::LikedSongs,
        ] {
            let bounds = page_column(
                viewport.shrink2(vec2(widgets::PAGE_PADDING, 0.0)),
                Column::for_page(&page).limit(),
            );
            assert_eq!(bounds.left(), 24.0);
            assert_eq!(bounds.width(), 1642.0);
        }
        assert_eq!(Column::for_page(&Page::Search).limit(), PAGE_WIDTH);
        assert_eq!(Column::for_page(&Page::Artists).limit(), PAGE_WIDTH);
    }

    #[test]
    fn wide_page_keeps_full_scroll_area_and_vertical_padding() {
        let ctx = Context::default();
        for width in [484.0, 3200.0] {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 700.0))),
                    ..Default::default()
                },
                |ui| {
                    let before = ui.available_rect_before_wrap();
                    let column = page_body(ui, Column::Standard, |body| {
                        assert_eq!(body.available_width(), (width - 48.0).min(PAGE_WIDTH));
                        assert_eq!(body.clip_rect().width(), width);
                        body.allocate_space(vec2(body.available_width(), 900.0));
                    });
                    assert_eq!(column.top(), before.top() + 12.0);
                    assert_eq!(ui.min_rect().height(), 960.0);
                    assert_eq!(ui.min_rect().width(), width);
                },
            );
            output.textures_delta.clear();
        }
    }

    #[test]
    fn header_respects_motion_preferences_and_stops_repainting() {
        let ctx = Context::default();
        let lit = (Color32::WHITE, Color32::BLACK);
        let draw = |time, target, budget| {
            let mut shown = None;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |_| {
                    shown = animated_wash(&ctx, target, budget);
                },
            );
            out.textures_delta.clear();
            (
                shown,
                out.viewport_output[&egui::ViewportId::ROOT].repaint_delay,
            )
        };
        use crate::power::Budget::*;
        draw(0.0, None, Normal);
        assert_eq!(draw(0.1, Some(lit), Normal).1, std::time::Duration::ZERO);
        assert_ne!(draw(0.3, Some(lit), Normal).0, Some(lit));
        assert_eq!(draw(0.6, Some(lit), Normal).0, Some(lit));
        draw(0.7, Some(lit), Normal);
        assert!(draw(0.8, Some(lit), Normal).1 > std::time::Duration::from_secs(1));
        assert_eq!(draw(0.9, None, Background).0, None);
        crate::motion::apply(&ctx, true);
        assert_eq!(draw(1.0, Some(lit), Normal).0, Some(lit));
    }

    #[test]
    fn header_fade_retargets_continuously_and_stops_when_settled() {
        let blank = (Color32::TRANSPARENT, Color32::TRANSPARENT);
        let lit = (Color32::WHITE, Color32::BLACK);
        let mut fade = WashFade {
            from: blank,
            to: blank,
            start: 0.0,
        };
        assert_eq!(fade.sample(1.0, lit, 0.45), (blank, true));
        let (mid, moving) = fade.sample(1.22, lit, 0.45);
        assert!(moving && mid != lit && mid != blank);
        assert_eq!(fade.sample(1.22, blank, 0.45), (mid, true));
        assert_eq!(fade.sample(2.0, blank, 0.45), (blank, false));
        assert_eq!(fade.sample(2.1, lit, 0.0), (lit, false));
    }

    /// A page fades from its cover's colour while art tints the interface,
    /// otherwise from the palette's own wash, and from nothing when the
    /// palette has none.
    #[test]
    fn the_header_fades_from_the_art_or_the_palettes_wash() {
        let mut palette = theme::Palette::dark();
        assert_eq!(header_wash(&palette, false, None), None);

        let art = Color32::from_rgb(0x50, 0x38, 0xc8);
        let (page, _) = header_wash(&palette, false, Some(art)).unwrap();
        let (overview, _) = header_wash(&palette, true, Some(art)).unwrap();
        assert_eq!(page, blend(palette.panel, art, 0.85));
        assert_eq!(overview, blend(palette.panel, art, 0.45));

        palette.tint = Color32::from_black_alpha(24);
        assert_eq!(
            header_wash(&palette, false, None),
            Some((palette.tint, Color32::TRANSPARENT))
        );
        assert_eq!(
            header_wash(&palette, false, Some(art)).unwrap().0,
            page,
            "art wins over the wash"
        );
    }

    /// The wash sits at the top of an unscrolled page and leaves with the
    /// hero as the page scrolls, instead of staying behind the page.
    #[test]
    fn the_header_wash_scrolls_away_with_the_page() {
        let panel = Rect::from_min_size(egui::pos2(0.0, 80.0), vec2(800.0, 600.0));
        assert_eq!(header_rect(panel, 0.0).min, panel.min);
        assert_eq!(header_rect(panel, 0.0).width(), 800.0);
        assert_eq!(header_rect(panel, 120.0).min.y, panel.min.y - 120.0);
        assert_eq!(header_rect(panel, 120.0).max.y, panel.min.y + 220.0);
        assert!(
            header_rect(panel, 400.0).max.y < panel.min.y,
            "gone once scrolled past"
        );
        assert_eq!(
            header_rect(panel, -5.0).min,
            panel.min,
            "no overscroll bounce"
        );
    }

    /// The header casts a shadow only on a page scrolled under it, and it
    /// is black in both themes, never the page's own colour.
    #[test]
    fn the_header_shadow_appears_once_the_page_scrolls() {
        let ctx = egui::Context::default();
        let page = Rect::from_min_size(egui::pos2(0.0, 80.0), vec2(800.0, 600.0));
        let shadows = |scrolled: f32, dark: bool| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                header_shadow(ui, page, scrolled, dark);
            });
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Mesh(mesh) => Some(mesh.vertices.clone()),
                    _ => None,
                })
                .flatten()
                .collect::<Vec<_>>()
        };
        assert!(
            shadows(0.0, true).is_empty(),
            "nothing at the top of the page"
        );
        for dark in [true, false] {
            let vertices = shadows(40.0, dark);
            let top = vertices
                .iter()
                .find(|vertex| vertex.pos.y == page.top())
                .expect("a shadow along the page's top edge");
            assert!(top.color.a() > 0);
            assert_eq!((top.color.r(), top.color.g(), top.color.b()), (0, 0, 0));
        }
    }
}
