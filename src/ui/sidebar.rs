//! The left panel: navigation and Your Library.

mod shifts;

use egui::{Align, CornerRadius, Frame, Layout, Margin, Rect, Sense, Vec2, pos2, vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, Dialog, DragEntry, DragTrack, Loadable, Page};
use crate::settings::{LIKED_SONGS_KEY, LibraryShelf as Filter, LibrarySort};
use crate::theme::{self, Icon, Palette};

const DEFAULT_ROW_HEIGHT: f32 = 60.0;
const COMPACT_ROW_HEIGHT: f32 = 32.0;

#[derive(Clone, Copy, Default)]
enum Source {
    #[default]
    Inline,
    Playlist(usize),
    Artist(usize),
    Album(usize),
    Show(usize),
}

#[derive(Default)]
struct Entry {
    image: Option<String>,
    grid_image: Option<String>,
    name: String,
    subtitle: String,
    grid_subtitle: String,
    page: Option<Page>,
    uri: String,
    round: bool,
    liked: bool,
    /// The account's own playlist: the one it may rename and delete.
    owned: bool,
    /// A playlist the account may drop songs on.
    editable: bool,
    source: Source,
    /// A folder row: its rootlist id, whether it is rolled up, and how
    /// many playlists it holds.
    folder: Option<(String, bool, usize)>,
    /// How deep inside folders the row sits, for the indent.
    depth: usize,
    added_at: Option<i64>,
}

/// Keep empty entry storage and the visible drag offsets between frames.
/// Release oversized buffers when a search narrows the library.
#[derive(Default)]
pub(crate) struct RowBuffer {
    entries: Vec<Entry>,
    shifts: shifts::Shifts,
}

impl RowBuffer {
    const LIMIT: usize = 1024 * 1024 / std::mem::size_of::<Entry>();

    fn take(&mut self) -> Vec<Entry> {
        std::mem::take(&mut self.entries)
    }

    fn recycle(&mut self, mut rows: Vec<Entry>) {
        if rows.capacity() <= Self::LIMIT && rows.capacity() <= rows.len().max(32) * 4 {
            rows.clear();
            self.entries = rows;
        }
    }
}

impl Entry {
    // Indices refer to the unmodified library for this frame. UI actions are
    // applied after rendering. Never retain these indices across frames.
    fn playlist_index(&self) -> Option<usize> {
        match self.source {
            Source::Playlist(index) => Some(index),
            _ => None,
        }
    }

    fn keys<'a>(&'a self, app: &'a App) -> (&'a str, &'a str) {
        if self.page.is_none() {
            match self.source {
                Source::Playlist(i) => {
                    if let Some(p) = app.library.playlists.get().and_then(|list| list.get(i)) {
                        return (&p.uri, &p.name);
                    }
                }
                Source::Artist(i) => {
                    let a = &app.library.artists.items[i];
                    return (&a.uri, &a.name);
                }
                Source::Album(i) => {
                    let a = &app.library.albums.items[i].album;
                    return (&a.uri, &a.name);
                }
                Source::Show(i) => {
                    let show = &app.library.shows.items[i].show;
                    return (&show.uri, &show.name);
                }
                Source::Inline => {}
            }
        }
        (&self.uri, &self.name)
    }

    fn row_uri<'a>(&'a self, app: &'a App) -> &'a str {
        self.keys(app).0
    }

    fn row_name<'a>(&'a self, app: &'a App) -> &'a str {
        self.keys(app).1
    }

    fn ordering_key<'a>(&'a self, app: &'a App) -> &'a str {
        if self.liked {
            LIKED_SONGS_KEY
        } else {
            self.row_uri(app)
        }
    }
}

/// The context a library row plays, matching the cover play button and the
/// right-click menu. Liked Songs has no URI of its own and plays the
/// account's collection instead.
fn entry_play_uri(app: &App, entry: &Entry) -> Option<String> {
    if entry.liked {
        app.user
            .as_ref()
            .map(|user| crate::link::liked_songs_uri(&user.id))
    } else if entry.uri.is_empty() {
        None
    } else {
        Some(entry.uri.clone())
    }
}

fn entry_is_playing_context(entry: &Entry, context: Option<&str>) -> bool {
    if entry.liked {
        context.is_some_and(|context| context.ends_with(":collection"))
    } else {
        !entry.uri.is_empty() && context == Some(entry.uri.as_str())
    }
}

fn cover_play_button(
    app: &mut App,
    ui: &mut egui::Ui,
    entry: &Entry,
    index: usize,
    cover_rect: Rect,
    parent: &egui::Response,
    current_context: bool,
) -> bool {
    let Some(uri) = entry_play_uri(app, entry) else {
        return false;
    };
    // The control pauses only while this context is actually playing; a
    // paused one keeps the play glyph, but pressing it resumes in place
    // instead of restarting the context.
    let playing = current_context && app.believed_playing();
    let play = ui.interact(
        cover_rect,
        ui.scope_id().with(("library-cover-play", index)),
        Sense::click(),
    );
    let play_hover = play.hovered();
    if play_hover || parent.hovered() {
        let radius = if entry.round {
            (cover_rect.width() / 2.0).min(127.0) as u8
        } else {
            6
        };
        ui.painter().rect_filled(
            cover_rect,
            CornerRadius::same(radius),
            egui::Color32::from_black_alpha(120),
        );
        let icon = if playing {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        };
        let icon_size = (cover_rect.width() * 0.24).clamp(18.0, 26.0);
        icon.image(
            if play_hover {
                app.palette.accent
            } else {
                egui::Color32::WHITE
            },
            icon_size,
        )
        .paint_at(
            ui,
            Rect::from_center_size(
                cover_rect.center() + theme::play_glyph_offset(icon, icon_size),
                Vec2::splat(icon_size),
            ),
        );
    }
    if !play.clicked() {
        return false;
    }
    // The first click of a double click plays; the second must not play again.
    if !play.double_clicked() {
        if current_context {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri,
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    true
}

fn grid_play_rect(cover_rect: Rect) -> Rect {
    let size = (cover_rect.width() * 0.3).clamp(32.0, 44.0);
    let inset = LIBRARY_ITEM_PADDING + size / 2.0;
    Rect::from_center_size(
        pos2(cover_rect.right() - inset, cover_rect.bottom() - inset),
        Vec2::splat(size),
    )
}

fn grid_pin_rect(cover_rect: Rect) -> Rect {
    Rect::from_center_size(cover_rect.left_top() + Vec2::splat(12.0), Vec2::splat(20.0))
}

fn grid_play_button(
    app: &mut App,
    ui: &mut egui::Ui,
    entry: &Entry,
    cover_rect: Rect,
    parent: &egui::Response,
    playing_here: bool,
) -> bool {
    let Some(uri) = entry_play_uri(app, entry) else {
        return false;
    };
    let rect = grid_play_rect(cover_rect);
    let size = rect.width();
    let button = ui.interact(
        rect,
        ui.scope_id().with("library-grid-play"),
        Sense::click(),
    );
    let playing = playing_here && app.believed_playing();
    let label = if playing {
        // Translators: The play button on a Library card. {name} is the playlist, album, artist, or podcast.
        gettext(app.locale, "Pause {name}")
    } else {
        // Translators: The play button on a Library card. {name} is the playlist, album, artist, or podcast.
        gettext(app.locale, "Play {name}")
    }
    .replace("{name}", &entry.name);
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label.clone())
    });
    if parent.hovered() || playing_here || button.has_focus() {
        let fill = if button.hovered() {
            app.palette.accent_hover
        } else {
            app.palette.accent
        };
        ui.painter().add(
            egui::epaint::Shadow {
                offset: [0, 4],
                blur: 12,
                spread: 0,
                color: egui::Color32::from_black_alpha(90),
            }
            .as_shape(rect, egui::CornerRadius::same(127)),
        );
        ui.painter().circle_filled(rect.center(), size / 2.0, fill);
        let icon = if playing {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        };
        let icon_size = size * 0.42;
        icon.image(app.palette.on_accent, icon_size).paint_at(
            ui,
            Rect::from_center_size(
                rect.center() + theme::play_glyph_offset(icon, icon_size),
                Vec2::splat(icon_size),
            ),
        );
    }
    if !button.clicked() {
        return false;
    }
    if playing_here {
        app.actions.push(Action::TogglePlay);
    } else {
        app.actions.push(Action::PlayContext {
            uri,
            offset_uri: None,
            offset_index: None,
        });
    }
    true
}

fn finish_entry_interaction(
    app: &mut App,
    ui: &mut egui::Ui,
    response: &egui::Response,
    entry: &Entry,
    cover_took_click: bool,
    custom_order: bool,
    drop_allowed: bool,
) {
    if response.hovered()
        && let Some(image) = &entry.image
    {
        app.actions.push(Action::PrepareTint(image.clone()));
    }
    if !entry.ordering_key(app).is_empty() && response.drag_started_by(egui::PointerButton::Primary)
    {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            DragEntry {
                uri: entry.ordering_key(app).to_string(),
                title: entry.name.clone(),
                image: entry.image.clone(),
            },
        );
    }
    if drop_allowed
        && (entry.liked || entry.editable)
        && egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx())
        && let Some(track) = response.dnd_release_payload::<DragTrack>()
    {
        if entry.liked {
            app.actions.push(Action::SetSavedMany {
                uris: track
                    .items
                    .iter()
                    .map(|item| item.uri().to_string())
                    .collect(),
                saved: true,
            });
        } else if let Some(Page::Playlist(id)) = &entry.page {
            app.actions.push(Action::AddToPlaylist {
                playlist_id: id.clone(),
                playlist_name: entry.name.clone(),
                items: track.items.clone(),
            });
        }
    }
    theme::focus_ring(ui, response);
    if response.clicked() && !cover_took_click {
        if let Some((folder_id, _, _)) = &entry.folder {
            app.actions
                .push(Action::ToggleLibraryFolder(folder_id.clone()));
        } else if let Some(page) = &entry.page {
            app.actions.push(Action::Open(page.clone()));
        }
    }
    if !app.settings.sidebar_grid
        && response.double_clicked()
        && entry.folder.is_none()
        && !cover_took_click
        && let Some(uri) = entry_play_uri(app, entry)
    {
        app.actions.push(Action::PlayContext {
            uri,
            offset_uri: None,
            offset_index: None,
        });
    }
    entry_menu(app, response, entry, custom_order);
    crate::autoscroll::row(ui, response);
}

fn liked_entry(app: &App) -> Entry {
    let subtitle = match app.library.liked.total {
        Some(total) => app.locale.liked_song_count(total),
        None => gettext(app.locale, "Playlist").into_owned(),
    };
    let grid_subtitle = app
        .library
        .liked
        .total
        .map_or_else(String::new, |total| app.locale.song_count(total));
    Entry {
        image: None,
        grid_image: None,
        name: gettext(app.locale, "Liked Songs").into_owned(),
        subtitle,
        grid_subtitle,
        page: Some(Page::LikedSongs),
        uri: String::new(),
        round: false,
        liked: true,
        owned: false,
        editable: false,
        source: Source::Inline,
        folder: None,
        depth: 0,
        added_at: None,
    }
}

pub(crate) fn selected_sort(app: &App, shelf: Filter) -> LibrarySort {
    if let Some(sort) = app.settings.library_sort.get(&shelf).copied()
        && sort.supports(shelf)
    {
        return sort;
    }
    if shelf != Filter::Playlists {
        LibrarySort::Library
    } else if !app.settings.sidebar_order.is_empty() {
        LibrarySort::Local
    } else if app
        .rootlist
        .iter()
        .any(|row| matches!(row, crate::player::RootlistEntry::FolderStart { .. }))
    {
        LibrarySort::Spotify
    } else {
        LibrarySort::RecentlyPlayed
    }
}

/// Offer only the sort modes supported by this shelf and queue the selected change.
fn sort_menu(app: &mut App, ui: &mut egui::Ui, shelf: Filter, selected: LibrarySort) {
    let locale = app.locale;
    let labels = [
        (LibrarySort::Library, gettext(locale, "Library order")),
        (
            LibrarySort::RecentlyPlayed,
            gettext(locale, "Recently played"),
        ),
        (LibrarySort::Name, gettext(locale, "Name")),
        (
            LibrarySort::RecentlyAdded,
            gettext(locale, "Recently added"),
        ),
        (LibrarySort::Local, gettext(locale, "Local custom order")),
        (
            LibrarySort::Spotify,
            gettext(locale, "Spotify custom order"),
        ),
    ];
    let label = &labels
        .iter()
        .find(|(sort, _)| *sort == selected)
        .expect("sort label")
        .1;
    let response = ui.add(
        egui::Button::image_and_text(
            Icon::ChevronDown.image(app.palette.text, 15.0),
            egui::RichText::new(label.as_ref()).font(theme::medium(13.0)),
        )
        .wrap()
        .fill(app.palette.surface)
        .corner_radius(12)
        .min_size(vec2(0.0, 28.0)),
    );
    fastframe_ui::Menu::new().show(&response, |ui| {
        for (sort, label) in &labels {
            if !sort.supports(shelf)
                || (*sort == LibrarySort::Library && shelf == Filter::Playlists)
                || (*sort == LibrarySort::Local && app.settings.sidebar_order.is_empty())
            {
                continue;
            }
            if ui
                .add(fastframe_ui::MenuItem::new(label.as_ref()).checked(*sort == selected))
                .clicked()
            {
                app.actions
                    .push(Action::SetLibrarySort { shelf, sort: *sort });
            }
        }
    });
}

fn saved_time(value: Option<&str>) -> Option<i64> {
    value
        .and_then(|text| text.parse::<jiff::Timestamp>().ok())
        .map(|time| time.as_millisecond())
}

/// Build the ranks once per frame, keeping the first occurrence just as
/// `position` did. Searching the whole order from a sort comparator makes
/// scrolling a large library quadratic even when only visible rows are drawn.
fn first_ranks<'a>(
    keys: impl Iterator<Item = &'a str>,
) -> std::collections::HashMap<&'a str, usize> {
    let mut ranks = std::collections::HashMap::new();
    for (rank, key) in keys.enumerate() {
        ranks.entry(key).or_insert(rank);
    }
    ranks
}

/// Applies the selected library order, then places pins first in their saved
/// order. New playlists precede a saved local arrangement, and pinned playlists
/// are shown at the top level rather than inside their folders.
fn sorted_indices(app: &App, sort: LibrarySort, entries: &[Entry]) -> Vec<usize> {
    let mut order: Vec<_> = (0..entries.len()).collect();
    match sort {
        LibrarySort::Name => {
            // Own each normalized name once, borrowing the existing identifiers.
            let keys: Vec<_> = entries
                .iter()
                .map(|entry| {
                    let id = entry
                        .folder
                        .as_ref()
                        .map_or_else(|| entry.row_uri(app), |f| f.0.as_str());
                    (entry.row_name(app).to_lowercase(), id)
                })
                .collect();
            if entries.iter().all(|e| e.folder.is_none()) {
                order.sort_by(|&a, &b| keys[a].cmp(&keys[b]));
            } else {
                // Sort siblings, then walk the tree iteratively. Storing the full
                // path for every row used quadratic memory in a deep tree.
                let root = entries.len();
                let mut children = vec![Vec::new(); root + 1];
                let mut parents = Vec::new();
                for (i, entry) in entries.iter().enumerate() {
                    parents.truncate(entry.depth);
                    let parent = parents.last().copied().unwrap_or(root);
                    children[parent].push(i);
                    if entry.folder.is_some() {
                        parents.push(i);
                    }
                }
                for siblings in &mut children {
                    siblings.sort_by(|&a, &b| keys[a].cmp(&keys[b]));
                }
                let mut pending = children.pop().unwrap_or_default();
                pending.reverse();
                order.clear();
                while let Some(i) = pending.pop() {
                    order.push(i);
                    pending.extend(children[i].iter().rev().copied());
                }
            }
        }
        LibrarySort::RecentlyPlayed => {
            let ranks = first_ranks(app.recent_contexts.iter().map(String::as_str));
            let liked_uri = app.user_id().map(crate::link::liked_songs_uri);
            order.sort_by_cached_key(|&i| {
                let entry = &entries[i];
                let key = if entry.liked {
                    liked_uri.as_deref()
                } else {
                    Some(entry.row_uri(app))
                };
                key.and_then(|key| ranks.get(key))
                    .copied()
                    .unwrap_or(usize::MAX)
            });
        }
        LibrarySort::RecentlyAdded => order.sort_by_key(|&i| {
            (
                entries[i].added_at.is_none(),
                std::cmp::Reverse(entries[i].added_at),
            )
        }),
        LibrarySort::Local => {
            let ranks = first_ranks(app.settings.sidebar_order.iter().map(String::as_str));
            order.sort_by_cached_key(|&i| {
                let entry = &entries[i];
                match ranks.get(entry.ordering_key(app)) {
                    Some(&rank) => (1, rank),
                    None if !entry.liked
                        && entry.playlist_index().is_none()
                        && entry.folder.is_none() =>
                    {
                        (2, 0)
                    }
                    None => (0, entry.playlist_index().unwrap_or(0)),
                }
            });
        }
        LibrarySort::Spotify if !entries.iter().any(|entry| entry.folder.is_some()) => {
            let ranks = first_ranks(app.rootlist.iter().filter_map(|row| match row {
                crate::player::RootlistEntry::Playlist(uri) => Some(uri.as_str()),
                _ => None,
            }));
            order.sort_by_cached_key(|&i| {
                let entry = &entries[i];
                (
                    entry.liked,
                    ranks.get(entry.row_uri(app)).copied().unwrap_or(usize::MAX),
                )
            });
        }
        LibrarySort::Spotify => order.sort_by_key(|&i| entries[i].liked),
        LibrarySort::Library => {}
    }
    let pins = app.settings.library_pins();
    if pins.is_empty() {
        return order;
    }
    let ranks = first_ranks(pins.iter().map(String::as_str));
    order.sort_by_cached_key(|&i| {
        let entry = &entries[i];
        ranks
            .get(entry.ordering_key(app))
            .copied()
            .unwrap_or(usize::MAX)
    });
    order
}

/// The flat playlist prefix is visited during projection. Hash its actual
/// output in that pass instead of resolving every source index again.
/// Other shelves and sort modes keep their full set of dependency keys.
#[derive(Default, Clone, Copy, Hash)]
struct PlaylistPrefix {
    len: usize,
    hash: u64,
}

// Retain only one permutation per window, never cover URLs, titles, or
// duplicate library rows. Sorting runs outside the egui data lock.
fn cached_indices(
    ctx: &egui::Context,
    app: &App,
    sort: LibrarySort,
    entries: &[Entry],
    prefix: PlaylistPrefix,
) -> std::sync::Arc<Vec<usize>> {
    use std::hash::{Hash, Hasher};
    use std::sync::Arc;
    let mut key = std::collections::hash_map::DefaultHasher::new();
    std::mem::discriminant(&sort).hash(&mut key);
    app.settings.pinned_contexts.hash(&mut key);
    app.settings.liked_songs_pinned.hash(&mut key);
    match sort {
        LibrarySort::RecentlyPlayed => {
            app.user_id().hash(&mut key);
            app.recent_contexts.hash(&mut key);
        }
        LibrarySort::Local => app.settings.sidebar_order.hash(&mut key),
        LibrarySort::Spotify => {
            for row in &app.rootlist {
                if let crate::player::RootlistEntry::Playlist(uri) = row {
                    uri.hash(&mut key);
                }
            }
        }
        _ => {}
    }
    prefix.hash(&mut key);
    for e in &entries[prefix.len..] {
        e.liked.hash(&mut key);
        e.row_uri(app).hash(&mut key);
        e.folder.as_ref().map(|f| &f.0).hash(&mut key);
        match sort {
            LibrarySort::Name => {
                e.depth.hash(&mut key);
                e.row_name(app).hash(&mut key);
            }
            LibrarySort::RecentlyAdded => e.added_at.hash(&mut key),
            LibrarySort::Local => e.playlist_index().hash(&mut key),
            _ => {}
        }
    }
    let stamp = key.finish();
    let id = egui::Id::unique("library-sort-order");
    if let Some((previous, indices)) = ctx.data(|d| d.get_temp::<(u64, Arc<Vec<usize>>)>(id))
        && previous == stamp
        && entries.len() == indices.len()
    {
        return indices;
    }
    let indices = Arc::new(sorted_indices(app, sort, entries));
    ctx.data_mut(|d| d.insert_temp(id, (stamp, indices.clone())));
    indices
}

fn order_entries(app: &App, shelf: Filter, sort: LibrarySort, entries: &mut [Entry]) {
    let order = sorted_indices(app, sort, entries);
    apply_order(app, shelf, entries, &order);
}

fn apply_order(app: &App, shelf: Filter, entries: &mut [Entry], order: &[usize]) {
    if !order.iter().copied().eq(0..entries.len()) {
        permute(entries, order);
    }
    if shelf == Filter::Playlists && !app.settings.pinned_contexts.is_empty() {
        for entry in entries {
            if app
                .settings
                .pinned_contexts
                .iter()
                .any(|key| key == entry.row_uri(app))
            {
                entry.depth = 0;
            }
        }
    }
}

/// Puts `entries[order[i]]` at position `i`.
fn permute<T>(entries: &mut [T], order: &[usize]) {
    let mut place: Vec<usize> = vec![0; order.len()];
    for (to, &from) in order.iter().enumerate() {
        place[from] = to;
    }
    for start in 0..entries.len() {
        while place[start] != start {
            let to = place[start];
            entries.swap(start, to);
            place.swap(start, to);
        }
    }
}

/// Width of the collapsed icon-only Spotify Library column.
pub(super) const COLLAPSED_WIDTH: f32 = 72.0 + theme::SHELL_GAP as f32;

/// Both the window minimum and the automatic right panel use this width.
pub(super) fn minimum_width(app: &App) -> f32 {
    if !app.settings.sidebar_visible {
        0.0
    } else if app.library_rail {
        COLLAPSED_WIDTH
    } else {
        super::SIDEBAR_MIN_WIDTH
    }
}

pub(super) fn room_for_art(ctx: &egui::Context) -> bool {
    // Reserve room for the filters and a usable list below the toolbar.
    ctx.content_rect().height()
        >= theme::top_bar_height()
            + theme::PLAYER_BAR_HEIGHT
            + super::player_bar::CONNECT_FOOTER_HEIGHT
            + 20.0
            + LIBRARY_CONTROLS
            + MIN_ART
            + EXPANDED_ART_GAP
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let single = app.compact_library && !super::library_fits(app, ui.ctx());
    let collapsed = !single && (app.library_rail || !super::library_fits(app, ui.ctx()));
    if collapsed || app.settings.sidebar_grid {
        app.sidebar_rows.shifts.finish_frame();
    }
    let expanded_art = !collapsed
        && !single
        && room_for_art(ui.ctx())
        && ui.available_height() >= LIBRARY_CONTROLS + MIN_ART + EXPANDED_ART_GAP + 12.0
        && has_expanded_art(app);
    let floating_art = app.settings.sidebar_grid && expanded_art;
    let beside = if app.show_queue_panel
        || app.show_lyrics_panel
        || app.show_friends_panel
        || super::now_playing::visible(app, ui.ctx())
    {
        theme::SIDE_PANEL_MIN_WIDTH
    } else {
        0.0
    };
    let outer_frame = Frame::new().fill(palette.window).inner_margin(Margin {
        left: theme::SHELL_GAP,
        right: 0,
        top: 0,
        bottom: 0,
    });

    if collapsed {
        egui::Panel::left("sidebar")
            .exact_size(COLLAPSED_WIDTH)
            .resizable(false)
            .show_separator_line(false)
            .frame(outer_frame)
            .show(ui, |ui| {
                Frame::new()
                    .fill(palette.panel)
                    .corner_radius(CornerRadius::same(theme::RADIUS))
                    .inner_margin(Margin::symmetric(8, 12))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        super::short_panel(ui, "library-icons", |ui| collapsed_contents(app, ui));
                    });
            });
        return;
    }

    let fit = if single {
        super::PanelFit::single(ui)
    } else {
        super::yielding_panel(
            ui,
            "sidebar",
            super::SIDEBAR_MIN_WIDTH..=600.0,
            app.settings.sidebar_width,
            ui.available_width() - super::PAGE_MIN_WIDTH - beside,
        )
    };
    let panel = egui::Panel::left("sidebar")
        .resizable(!fit.single)
        .default_size(app.settings.sidebar_width)
        .size_range(fit.range.clone())
        .show_separator_line(false)
        .frame(outer_frame);
    let response = panel.show(ui, |ui| {
        Frame::new()
            .fill(palette.panel)
            .corner_radius(CornerRadius::same(theme::RADIUS))
            .inner_margin(Margin {
                left: 10,
                right: 8,
                top: 12,
                bottom: if expanded_art { 0 } else { 8 },
            })
            .show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let art_rect = expanded_art.then(|| expanded_art_rect(ui));
                if let Some(rect) = art_rect.filter(|_| !floating_art) {
                    reserve_expanded_art(ui, rect);
                }
                // In short windows the wrapped filters and search would
                // consume the entire viewport. Scroll them with the rows.
                if ui.available_height() < LIBRARY_CONTROLS && art_rect.is_none() {
                    library_scroll(ui, "library-with-header", |ui| {
                        contents(app, ui, None, true)
                    });
                } else {
                    contents(app, ui, art_rect.filter(|_| floating_art), false);
                }
                if let Some(rect) = art_rect {
                    if floating_art {
                        paint_grid_art_mask(app, ui, rect);
                    }
                    paint_expanded_art(app, ui, rect);
                }
            });
    });
    let width = response.response.rect.width();
    if (width - app.settings.sidebar_width).abs() > 1.0
        && super::panel_width_chosen(ui, "sidebar", &fit)
    {
        app.settings.sidebar_width = width;
        app.actions.push(Action::SettingsChanged);
    }
}

/// Official Spotify Desktop "Your Library" icon: two vertical bars + outlined book/panel rect.
fn spotify_library_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    tooltip: &str,
    collapsed: bool,
) -> egui::Response {
    let (_, rect) = ui.allocate_space(Vec2::splat(30.0));
    // The button changes parents when the library collapses. Keep the same
    // target so a keyboard user can reverse the action without tabbing back.
    let id = egui::Id::unique("library-rail-toggle");
    // egui turns every repeated Enter into a click on the focused
    // widget. Consume only those repeats, leaving fresh presses and clicks.
    if ui.memory(|m| m.has_focus(id)) {
        ui.input_mut(|input| {
            input.events.retain(|event| {
                !matches!(
                    event,
                    egui::Event::Key {
                        key: egui::Key::Enter,
                        pressed: true,
                        repeat: true,
                        ..
                    }
                )
            });
        });
    }
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tooltip));
    if ui.is_rect_visible(rect) {
        let c = rect.center();
        if response.hovered() || response.has_focus() {
            let stroke = egui::Stroke::new(1.7, palette.text);
            let dir = if collapsed { 1.0 } else { -1.0 };
            ui.painter().rect_stroke(
                Rect::from_center_size(c, Vec2::splat(18.0)),
                2,
                stroke,
                egui::StrokeKind::Middle,
            );
            ui.painter().line_segment(
                [c + vec2(-3.0 * dir, -8.0), c + vec2(-3.0 * dir, 8.0)],
                stroke,
            );
            ui.painter().add(egui::Shape::line(
                vec![
                    c + vec2(1.5 * dir, -3.0),
                    c + vec2(4.5 * dir, 0.0),
                    c + vec2(1.5 * dir, 3.0),
                ],
                stroke,
            ));
            theme::focus_ring(ui, &response);
            return response.on_hover_text(tooltip);
        }
        let color = palette.secondary;
        let top = c.y - 8.5;
        let bot = c.y + 8.5;
        let stroke = egui::Stroke::new(1.8, color);
        ui.painter()
            .line_segment([pos2(c.x - 8.0, top), pos2(c.x - 8.0, bot)], stroke);
        ui.painter()
            .line_segment([pos2(c.x - 3.5, top), pos2(c.x - 3.5, bot)], stroke);
        let box_rect = Rect::from_min_max(pos2(c.x + 1.0, top), pos2(c.x + 8.5, bot));
        ui.painter().rect_stroke(
            box_rect,
            CornerRadius::same(2),
            stroke,
            egui::StrokeKind::Middle,
        );
    }
    response.on_hover_text(tooltip)
}

/// Official Spotify Desktop collapsed icon-only Library rail (72 px wide).
fn collapsed_contents(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        if spotify_library_button(ui, &palette, &gettext(locale, "Expand Your Library"), true)
            .clicked()
        {
            app.actions.push(Action::ToggleLibraryRail);
        }
        if theme::icon_button(
            ui,
            Icon::Plus,
            18.0,
            palette.secondary,
            palette.text,
            &gettext(locale, "Create a playlist"),
        )
        .clicked()
        {
            app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
                name: String::new(),
                public: false,
                add_uris: Default::default(),
            }));
        }
    });
    ui.add_space(6.0);

    let mut entries = app.sidebar_rows.take();
    let sort = app
        .settings
        .library_sort
        .get(&Filter::Playlists)
        .copied()
        .unwrap_or(LibrarySort::Spotify);
    if !app.library.artists.loading
        && app.library.artists.error.is_none()
        && !app.library.artists.loaded_once
    {
        app.actions.push(Action::LoadMore(Page::Artists));
    }
    if !app.library.albums.loading
        && app.library.albums.error.is_none()
        && !app.library.albums.loaded_once
    {
        app.actions.push(Action::LoadMore(Page::Albums));
    }
    all_library_rows(app, sort, "", &mut entries);
    entries.retain(|entry| entry.folder.is_none());
    let active_page = app.page().clone();
    let row_height = 56.0;
    egui::ScrollArea::vertical()
        .id_salt("sidebar-collapsed-scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_height, entries.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for entry in &mut entries[range] {
                entry.prepare_visible(app);
                let (rect, response) = ui.allocate_exact_size(vec2(56.0, 52.0), Sense::click());
                let active = entry.page.as_ref() == Some(&active_page);
                if active || response.hovered() {
                    let fill = if active {
                        palette.surface_active
                    } else {
                        palette.surface_hover
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
                }
                let cover = Rect::from_center_size(rect.center(), Vec2::splat(44.0));
                if entry.liked {
                    liked_cover(ui, cover, 4.0);
                } else {
                    let radius = if entry.round { 22.0 } else { 4.0 };
                    super::widgets::paint_cover(
                        ui,
                        &palette,
                        entry.image.as_deref(),
                        cover,
                        radius,
                        Icon::Music,
                        Some(app.backend.art()),
                    );
                }
                if response
                    .on_hover_text(format!("{}\n{}", entry.name, entry.subtitle))
                    .clicked()
                    && let Some(page) = &entry.page
                {
                    app.actions.push(Action::Open(page.clone()));
                }
            }
        });
    app.sidebar_rows.recycle(entries);
}

fn expanded_art_rect(ui: &egui::Ui) -> Rect {
    let side = expanded_art_side(ui);
    Rect::from_min_size(
        pos2(
            ui.max_rect().left(),
            ui.max_rect().bottom() - EXPANDED_ART_GAP - side,
        ),
        Vec2::splat(side),
    )
}

fn reserve_expanded_art(ui: &mut egui::Ui, rect: Rect) {
    egui::Panel::bottom("sidebar-art-space")
        .exact_size(rect.height() + EXPANDED_ART_GAP)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new())
        .show(ui, |_| {});
}

/// In grid mode content continues behind the shared fixed artwork.
fn paint_grid_art_mask(app: &App, ui: &egui::Ui, rect: Rect) {
    let bottom_fade_rect = Rect::from_min_max(
        pos2(ui.max_rect().left(), rect.bottom() - 64.0),
        pos2(ui.max_rect().right(), rect.bottom()),
    );
    super::widgets::paint_vertical_gradient(
        ui,
        bottom_fade_rect,
        egui::Color32::TRANSPARENT,
        app.palette.panel,
    );
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(ui.max_rect().left(), rect.bottom()),
            ui.max_rect().right_bottom(),
        ),
        0.0,
        app.palette.panel,
    );
}

fn has_expanded_art(app: &App) -> bool {
    app.settings.art_expanded
        && app
            .now_playing()
            .is_some_and(|now| now.art_url.is_some() || now.art_small.is_some())
}

fn expanded_art_side(ui: &egui::Ui) -> f32 {
    ui.max_rect()
        .width()
        .min(ui.max_rect().height() * 0.45)
        .min(ui.max_rect().height() - LIBRARY_CONTROLS - EXPANDED_ART_GAP)
        .max(MIN_ART)
}

fn paint_expanded_art(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let Some(now) = app.playback_snapshot() else {
        return;
    };
    let Some(url) = now.art_url.clone().or_else(|| now.art_small.clone()) else {
        return;
    };
    let album_id = now.album_id.clone();
    let show_id = now.show_id.clone();
    let palette = app.palette;
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, 0],
            blur: 28,
            spread: 0,
            color: egui::Color32::from_black_alpha(if palette.dark { 120 } else { 40 }),
        }
        .as_shape(rect, egui::CornerRadius::same(8)),
    );
    super::widgets::playing_cover(
        ui,
        &palette,
        app.backend.art(),
        "sidebar-art",
        Some(&url),
        rect,
        8.0,
    );
    let art = ui.interact(rect, egui::Id::unique("sidebar-art"), Sense::click());
    let chevron_rect = Rect::from_center_size(
        pos2(rect.right() - 16.0, rect.top() + 16.0),
        Vec2::splat(20.0),
    );
    let over_chevron = ui.rect_contains_pointer(chevron_rect);
    if art.hovered() || over_chevron {
        let chevron = ui.interact(
            chevron_rect,
            egui::Id::unique("sidebar-art-collapse"),
            Sense::click(),
        );
        ui.painter().circle_filled(
            chevron_rect.center(),
            10.0,
            palette.panel.gamma_multiply(0.9),
        );
        Icon::ChevronDown.image(palette.text, 14.0).paint_at(
            ui,
            Rect::from_center_size(chevron_rect.center(), Vec2::splat(14.0)),
        );
        if chevron.clicked() {
            app.settings.art_expanded = false;
            app.actions.push(Action::SettingsChanged);
        }
    }
    if art.clicked() && !over_chevron {
        if let Some(id) = album_id {
            app.actions.push(Action::Open(Page::Album(id)));
        } else if let Some(id) = show_id {
            app.actions.push(Action::Open(Page::Show(id)));
        }
    }
}

/// A flat unfiltered shelf has a known size. Avoid repeated growth of the
/// entry buffer, but never reserve an entire collection for a narrow search
/// or for a tree that may consist almost entirely of collapsed folders.
fn reserve_library_rows(
    app: &App,
    sort: LibrarySort,
    needle: &str,
    entries: &mut Vec<Entry>,
    extra: usize,
) {
    if !needle.is_empty() {
        return;
    }
    let tree = !app.rootlist.is_empty() && matches!(sort, LibrarySort::Name | LibrarySort::Spotify);
    if !tree && !app.settings.library_by_you {
        let playlists = app.library.playlists.get().map_or(0, Vec::len);
        entries.reserve_exact(1 + playlists + extra);
    }
}

/// Project the playlist shelf without changing its saved order or pins.
/// The Spotify order keeps the folder tree; ownership filtering then hides
/// playlists the account does not own and folders left empty, with counts
/// reflecting the visible rows. Text search stays flat so matches in
/// collapsed folders remain reachable. Liked Songs belongs to the account.
fn playlist_rows(
    app: &App,
    sort: LibrarySort,
    needle: &str,
    entries: &mut Vec<Entry>,
) -> PlaylistPrefix {
    use std::hash::{Hash, Hasher};
    let liked = liked_entry(app);
    if needle.is_empty() || liked.name.to_lowercase().contains(needle) {
        entries.push(liked);
    }
    let user_id = app.user_id().filter(|id| !id.is_empty());
    // Name keeps playlists inside their folders, as Spotify does, and sorts
    // each folder on its own (#651).
    let folders = match sort {
        LibrarySort::Spotify => true,
        LibrarySort::Name => app
            .rootlist
            .iter()
            .any(|row| matches!(row, crate::player::RootlistEntry::FolderStart { .. })),
        _ => false,
    };
    if folders && needle.is_empty() && !app.rootlist.is_empty() {
        folder_rows(app, user_id.unwrap_or(""), entries);
    } else if let Some(playlists) = app.library.playlists.get() {
        let stamp = sort == LibrarySort::RecentlyPlayed
            && playlists.len() >= 32
            && (!app.recent_contexts.is_empty() || !app.settings.pinned_contexts.is_empty());
        let mut key = std::collections::hash_map::DefaultHasher::new();
        entries.len().hash(&mut key); // Liked Songs may be filtered out.
        for (index, playlist) in playlists.iter().enumerate() {
            if app.settings.library_by_you && !user_id.is_some_and(|id| playlist.owned_by(id)) {
                continue;
            }
            if !needle.is_empty() && !playlist.name.to_lowercase().contains(needle) {
                continue;
            }
            if stamp {
                playlist.uri.hash(&mut key);
            }
            entries.push(playlist_entry(
                playlist,
                index,
                user_id.unwrap_or(""),
                app.can_edit_playlist(playlist),
                0,
            ));
        }
        if stamp {
            return PlaylistPrefix {
                len: entries.len(),
                hash: key.finish(),
            };
        }
    }
    PlaylistPrefix::default()
}

/// Playlist rows in account order, including collapsible folders (#95).
/// With the By You filter only owned playlists are shown; folders left
/// empty are hidden and their counts reflect the visible rows.
fn folder_rows(app: &App, user_id: &str, entries: &mut Vec<Entry>) {
    use crate::player::RootlistEntry;
    let Some(playlists) = app.library.playlists.get() else {
        return;
    };
    let by_uri: std::collections::HashMap<&str, (usize, &crate::api::models::Playlist)> = playlists
        .iter()
        .enumerate()
        .map(|(index, playlist)| (playlist.uri.as_str(), (index, playlist)))
        .collect();
    let by_you = app.settings.library_by_you;
    let owner = app.user_id().filter(|id| !id.is_empty());
    let visible = |playlist: &crate::api::models::Playlist| {
        !by_you || owner.is_some_and(|id| playlist.owned_by(id))
    };
    let mut counts = folder_counts(&app.rootlist, |uri| {
        !by_you || by_uri.get(uri).is_some_and(|(_, p)| visible(p))
    })
    .into_iter();
    let mut depth = 0usize;
    // Rows inside a rolled-up folder stay off the list; the stack knows
    // how deep the rolled-up one sits.
    let mut hidden_from: Option<usize> = None;
    // Folders emptied by the ownership filter are skipped with their whole
    // subtree; the depth below remembers where the skipped folder started.
    let mut skipped_from: Option<usize> = None;
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for row in &app.rootlist {
        match row {
            RootlistEntry::FolderStart { id, name } => {
                // Consume even the openings hidden by a collapsed ancestor.
                let count = counts.next().unwrap_or_default();
                if skipped_from.is_some() || hidden_from.is_some() {
                    depth += 1;
                    continue;
                }
                if by_you && count == 0 {
                    skipped_from = Some(depth);
                    depth += 1;
                    continue;
                }
                let collapsed = app.collapsed_folders.contains(id);
                entries.push(Entry {
                    image: None,
                    grid_image: None,
                    name: if name.is_empty() {
                        gettext(app.locale, "Folder").into_owned()
                    } else {
                        name.clone()
                    },
                    subtitle: app.locale.folder_playlist_count(count as u32),
                    grid_subtitle: app.locale.playlist_count(count as u32),
                    page: None,
                    uri: String::new(),
                    round: false,
                    liked: false,
                    owned: false,
                    editable: false,
                    source: Source::Inline,
                    folder: Some((id.clone(), collapsed, count)),
                    depth,
                    added_at: None,
                });
                if collapsed {
                    hidden_from = Some(depth);
                }
                depth += 1;
            }
            RootlistEntry::FolderEnd => {
                depth = depth.saturating_sub(1);
                if skipped_from == Some(depth) {
                    skipped_from = None;
                }
                if hidden_from == Some(depth) {
                    hidden_from = None;
                }
            }
            RootlistEntry::Playlist(uri) => {
                if skipped_from.is_some() {
                    continue;
                }
                let Some((index, playlist)) = by_uri.get(uri.as_str()) else {
                    continue;
                };
                if !visible(playlist) {
                    continue;
                }
                if !seen.insert(uri.as_str()) {
                    continue;
                }
                if hidden_from.is_some() && !app.settings.pinned_contexts.contains(uri) {
                    continue;
                }
                entries.push(playlist_entry(
                    playlist,
                    *index,
                    user_id,
                    app.can_edit_playlist(playlist),
                    depth,
                ));
            }
        }
    }
    // Playlists the rootlist has not met yet, the newly followed, wait at
    // the end rather than vanish.
    for (index, playlist) in playlists.iter().enumerate() {
        if !visible(playlist) {
            continue;
        }
        if !seen.contains(playlist.uri.as_str()) {
            entries.push(playlist_entry(
                playlist,
                index,
                user_id,
                app.can_edit_playlist(playlist),
                0,
            ));
        }
    }
}

/// Counts in opening order. A running total includes nested occurrences without
/// rescanning a subtree for every folder. Unclosed folders extend to the end.
fn folder_counts(
    rootlist: &[crate::player::RootlistEntry],
    visible: impl Fn(&str) -> bool,
) -> Vec<usize> {
    use crate::player::RootlistEntry;
    let mut counts = Vec::new();
    let mut open = Vec::new();
    let mut total = 0;
    for row in rootlist {
        match row {
            RootlistEntry::FolderStart { .. } => {
                open.push(counts.len());
                counts.push(total);
            }
            RootlistEntry::FolderEnd => {
                if let Some(index) = open.pop() {
                    counts[index] = total - counts[index];
                }
            }
            RootlistEntry::Playlist(uri) => {
                if !open.is_empty() && visible(uri) {
                    total += 1;
                }
            }
        }
    }
    for index in open {
        counts[index] = total - counts[index];
    }
    counts
}

/// The artwork widths a row and a grid card ask for on this display.
#[derive(Clone, Copy)]
struct EntryArt {
    row: u32,
    grid: Option<u32>,
}

impl EntryArt {
    fn of(app: &App) -> Self {
        Self {
            row: app.art_px(ROW_ART),
            grid: app
                .settings
                .sidebar_grid
                .then(|| app.art_px(super::widgets::CARD_ART)),
        }
    }

    /// The grid falls back to the row URL. Avoid a second owned copy
    /// when both sizes resolve to the same image, or no grid is visible.
    fn urls<'a>(self, pick: impl Fn(u32) -> Option<&'a str>) -> (Option<String>, Option<String>) {
        let row = pick(self.row);
        let grid = self.grid.and_then(pick).filter(|url| Some(*url) != row);
        (row.map(str::to_owned), grid.map(str::to_owned))
    }
}

/// Keep the sort and interaction keys independent of the visible artwork.
/// A frame owns these rows, so no extra library snapshot survives scrolling.
fn playlist_entry(
    playlist: &crate::api::models::Playlist,
    index: usize,
    user_id: &str,
    editable: bool,
    depth: usize,
) -> Entry {
    Entry {
        image: None,
        grid_image: None,
        name: String::new(),
        subtitle: String::new(),
        grid_subtitle: String::new(),
        page: None,
        uri: String::new(),
        round: false,
        liked: false,
        owned: playlist.owned_by(user_id),
        editable,
        source: Source::Playlist(index),
        folder: None,
        depth,
        added_at: None,
    }
}

impl Entry {
    /// Called only inside the visible range of a list, grid or collapsed rail.
    fn prepare_visible(&mut self, app: &App) {
        let art = EntryArt::of(app);
        (self.image, self.grid_image) = match self.source {
            Source::Inline => return,
            Source::Playlist(i) => {
                let Some(playlist) = app.library.playlists.get().and_then(|list| list.get(i))
                else {
                    return;
                };
                self.name.clone_from(&playlist.name);
                self.uri.clone_from(&playlist.uri);
                self.page = Some(Page::Playlist(playlist.id.clone()));
                // Translators: {owner} is the name of the playlist's owner.
                self.subtitle = gettext(app.locale, "Playlist • {owner}")
                    .replace("{owner}", playlist.owner_name());
                if art.grid.is_some() {
                    self.grid_subtitle = playlist.owner_name().to_owned();
                }
                art.urls(|target| playlist.cover_image(target))
            }
            Source::Artist(i) => {
                let artist = &app.library.artists.items[i];
                self.name.clone_from(&artist.name);
                self.uri.clone_from(&artist.uri);
                self.page = Some(Page::Artist(artist.id.clone()));
                self.subtitle = gettext(app.locale, "Artist").into_owned();
                art.urls(|target| pick_image(&artist.images, target))
            }
            Source::Album(i) => {
                let album = &app.library.albums.items[i].album;
                self.name.clone_from(&album.name);
                self.uri.clone_from(&album.uri);
                self.page = Some(Page::Album(album.id.clone()));
                let artists = crate::api::models::join_names(
                    album.artists.iter().map(|artist| artist.name.as_str()),
                );
                self.subtitle = format!("{} • {artists}", app.album_kind_label(album));
                self.grid_subtitle = artists;
                art.urls(|target| pick_image(&album.images, target))
            }
            Source::Show(i) => {
                let show = &app.library.shows.items[i].show;
                self.name.clone_from(&show.name);
                self.uri.clone_from(&show.uri);
                self.page = Some(Page::Show(show.id.clone()));
                // Translators: {publisher} is the podcast's publisher.
                self.subtitle = gettext(app.locale, "Podcast • {publisher}")
                    .replace("{publisher}", &show.publisher);
                if art.grid.is_some() {
                    self.grid_subtitle.clone_from(&show.publisher);
                }
                art.urls(|target| pick_image(&show.images, target))
            }
        };
    }
}

fn artist_rows(app: &App, needle: &str, entries: &mut Vec<Entry>) {
    for (i, artist) in app.library.artists.items.iter().enumerate() {
        if needle.is_empty() || artist.name.to_lowercase().contains(needle) {
            entries.push(Entry {
                source: Source::Artist(i),
                round: true,
                ..Default::default()
            });
        }
    }
}

fn album_rows(app: &App, needle: &str, entries: &mut Vec<Entry>) {
    for (i, saved) in app.library.albums.items.iter().enumerate() {
        let album = &saved.album;
        if needle.is_empty()
            || album.name.to_lowercase().contains(needle)
            || album
                .artists
                .iter()
                .any(|a| a.name.to_lowercase().contains(needle))
        {
            entries.push(Entry {
                source: Source::Album(i),
                added_at: saved_time(saved.added_at.as_deref()),
                ..Default::default()
            });
        }
    }
}

/// Unified "All" Library rows matching official Spotify Desktop: Liked Songs,
/// all saved playlists, all followed artists (circular avatars), and saved albums.
fn all_library_rows(
    app: &App,
    sort: LibrarySort,
    needle: &str,
    entries: &mut Vec<Entry>,
) -> PlaylistPrefix {
    reserve_library_rows(
        app,
        sort,
        needle,
        entries,
        app.library.artists.items.len() + app.library.albums.items.len(),
    );
    let prefix = playlist_rows(app, sort, needle, entries);
    artist_rows(app, needle, entries);
    album_rows(app, needle, entries);
    prefix
}

/// Draw Library header, shelf controls, search, and the visible rows.
/// Playlist ownership and text filters are applied before ordering and pin placement.
fn contents(app: &mut App, ui: &mut egui::Ui, grid_art: Option<Rect>, scroll_header: bool) {
    let palette = app.palette;
    let locale = app.locale;

    let filter_id = egui::Id::unique("sidebar-filter-opt");
    let mut active_filter = ui
        .data(|data| data.get_temp::<Option<Filter>>(filter_id))
        .unwrap_or(None);
    let show_search_id = egui::Id::unique("sidebar-show-search");
    let mut show_search = ui
        .data(|data| data.get_temp::<bool>(show_search_id))
        .unwrap_or(false);

    let mut focus_search = false;

    ui.horizontal(|ui| {
        ui.add_space(4.0);
        if spotify_library_button(
            ui,
            &palette,
            &gettext(locale, "Collapse Your Library"),
            false,
        )
        .clicked()
        {
            app.actions.push(Action::ToggleLibraryRail);
        }
        ui.add_space(2.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if ui.max_rect().width() > 244.0
                && theme::icon_button(
                    ui,
                    Icon::PanelLeft,
                    16.0,
                    palette.secondary,
                    palette.text,
                    super::keys::platform_shortcut(
                        &gettext(locale, "Hide sidebar (Ctrl+B)"),
                        &gettext(locale, "Hide sidebar (Cmd+B)"),
                    ),
                )
                .clicked()
            {
                app.actions.push(Action::ToggleSidebar);
            }
            let grid = app.settings.sidebar_grid;
            let (icon, label) = if grid {
                (Icon::LayoutList, gettext(locale, "Show as list"))
            } else {
                (Icon::LayoutGrid, gettext(locale, "Show as grid"))
            };
            if theme::icon_button(ui, icon, 16.0, palette.secondary, palette.text, &label).clicked()
            {
                app.actions.push(Action::SetLibraryGrid(!grid));
            }
            // One item never deserved a menu: the plus creates directly.
            if theme::icon_button(
                ui,
                Icon::Plus,
                16.0,
                palette.secondary,
                palette.text,
                &gettext(locale, "Create a playlist"),
            )
            .clicked()
            {
                app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
                    name: String::new(),
                    public: false,
                    add_uris: Default::default(),
                }));
            }
            if theme::icon_button(
                ui,
                Icon::Search,
                16.0,
                palette.secondary,
                palette.text,
                &gettext(locale, "Search Your Library"),
            )
            .clicked()
            {
                show_search = !show_search;
                if show_search {
                    focus_search = true;
                } else {
                    app.library.filter.clear();
                }
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let heading = gettext(locale, "Library");
                let room = ui.available_width() - 6.0;
                let fits = [15.0, 14.0, 13.0].into_iter().find(|&size| {
                    ui.painter()
                        .layout_no_wrap(heading.to_string(), theme::bold(size), palette.text)
                        .size()
                        .x
                        <= room
                });
                if let Some(size) = fits {
                    theme::text(ui, heading, theme::bold(size), palette.text);
                }
            });
        });
    });
    ui.add_space(6.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        if active_filter.is_some()
            && theme::icon_button(
                ui,
                Icon::X,
                14.0,
                palette.secondary,
                palette.text,
                &gettext(locale, "Clear"),
            )
            .clicked()
        {
            active_filter = None;
        }
        let has_podcasts = !app.library.shows.items.is_empty();
        let chips: Vec<(Filter, std::borrow::Cow<'static, str>)> = if has_podcasts {
            vec![
                (Filter::Playlists, gettext(locale, "Playlists")),
                (Filter::Artists, gettext(locale, "Artists")),
                (Filter::Albums, gettext(locale, "Albums")),
                (Filter::Podcasts, gettext(locale, "Podcasts")),
            ]
        } else {
            vec![
                (Filter::Playlists, gettext(locale, "Playlists")),
                (Filter::Artists, gettext(locale, "Artists")),
                (Filter::Albums, gettext(locale, "Albums")),
            ]
        };
        for (value, label) in chips {
            let selected = active_filter == Some(value);
            let chip = theme::soft_button(ui, &palette, None, &label, selected);
            chip.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, &*label)
            });
            if chip.clicked() {
                active_filter = if selected { None } else { Some(value) };
            }
        }
    });
    let filter = active_filter.unwrap_or(Filter::Playlists);
    let sort = selected_sort(app, filter);
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        sort_menu(app, ui, filter, sort);
        if active_filter == Some(Filter::Playlists) {
            // Translators: Library filter for playlists created by the signed-in user.
            let label = gettext(locale, "By You");
            let by_you = app.settings.library_by_you;
            let response = theme::soft_button(ui, &palette, None, &label, by_you);
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), by_you, &*label)
            });
            if response.clicked() {
                app.actions.push(Action::SetLibraryByYou(!by_you));
            }
        }
    });
    ui.data_mut(|data| {
        data.insert_temp(filter_id, active_filter);
        data.insert_temp(show_search_id, show_search);
    });
    if show_search {
        ui.add_space(4.0);
        let response = super::widgets::search_field(
            ui,
            &palette,
            app.locale,
            egui::Id::unique("sidebar-search"),
            &mut app.library.filter,
            &gettext(locale, "Search in Your Library"),
            ui.available_width() - 4.0,
        );
        if focus_search {
            response.request_focus();
        }
    }
    ui.add_space(6.0);

    // Make sure the selected shelf(s) are loading.
    match active_filter {
        None => {
            if !app.library.artists.loading
                && app.library.artists.error.is_none()
                && !app.library.artists.loaded_once
            {
                app.actions.push(Action::LoadMore(Page::Artists));
            }
            if !app.library.albums.loading
                && app.library.albums.error.is_none()
                && !app.library.albums.loaded_once
            {
                app.actions.push(Action::LoadMore(Page::Albums));
            }
        }
        Some(Filter::Playlists) => {}
        Some(Filter::Albums) => {
            if !app.library.albums.loading
                && app.library.albums.error.is_none()
                && (!app.library.albums.loaded_once
                    || (sort != LibrarySort::Library && app.library.albums.can_load_more()))
            {
                app.actions.push(Action::LoadMore(Page::Albums));
            }
        }
        Some(Filter::Artists) => {
            if !app.library.artists.loading
                && app.library.artists.error.is_none()
                && (!app.library.artists.loaded_once
                    || (sort != LibrarySort::Library && app.library.artists.can_load_more()))
            {
                app.actions.push(Action::LoadMore(Page::Artists));
            }
        }
        Some(Filter::Podcasts) => {
            if !app.library.shows.loading
                && app.library.shows.error.is_none()
                && (!app.library.shows.loaded_once
                    || (sort != LibrarySort::Library && app.library.shows.can_load_more()))
            {
                app.actions.push(Action::LoadMore(Page::Podcasts));
            }
        }
    }

    let needle = app.library.filter.trim().to_lowercase();
    let mut entries = app.sidebar_rows.take();
    let mut loading = false;
    let mut error: Option<String> = None;
    let mut more_page: Option<Page> = None;
    let mut prefix = PlaylistPrefix::default();
    match active_filter {
        None => {
            prefix = all_library_rows(app, sort, &needle, &mut entries);
            loading = matches!(
                app.library.playlists,
                Loadable::Loading | Loadable::NotLoaded
            ) && entries.len() <= 1;
        }
        Some(Filter::Playlists) => {
            reserve_library_rows(app, sort, &needle, &mut entries, 0);
            prefix = playlist_rows(app, sort, &needle, &mut entries);
            match &app.library.playlists {
                Loadable::Loaded(_) => {}
                Loadable::Loading | Loadable::NotLoaded => loading = true,
                Loadable::Failed(message) => error = Some(message.clone()),
            }
        }
        Some(Filter::Albums) => {
            album_rows(app, &needle, &mut entries);
            loading = app.library.albums.loading && app.library.albums.items.is_empty();
            error = app.library.albums.error.clone();
            if app.library.albums.error.is_none() && app.library.albums.can_load_more() {
                more_page = Some(Page::Albums);
            }
        }
        Some(Filter::Artists) => {
            artist_rows(app, &needle, &mut entries);
            loading = app.library.artists.loading && app.library.artists.items.is_empty();
            error = app.library.artists.error.clone();
            if app.library.artists.error.is_none() && app.library.artists.can_load_more() {
                more_page = Some(Page::Artists);
            }
        }
        Some(Filter::Podcasts) => {
            for (i, saved) in app.library.shows.items.iter().enumerate() {
                let show = &saved.show;
                // Audiobooks arrive as shows, but librespot can't play them.
                if app.audiobook_shows.contains(&show.uri) {
                    continue;
                }
                if !needle.is_empty() && !show.name.to_lowercase().contains(&needle) {
                    continue;
                }
                entries.push(Entry {
                    source: Source::Show(i),
                    added_at: saved_time(saved.added_at.as_deref()),
                    ..Default::default()
                });
            }
            loading = app.library.shows.loading && app.library.shows.items.is_empty();
            error = app.library.shows.error.clone();
            if app.library.shows.error.is_none() && app.library.shows.can_load_more() {
                more_page = Some(Page::Podcasts);
            }
        }
    }

    // Bound the retained order to 256 KiB; small collections are cheaper
    // to arrange directly.
    // Liked Songs, if included, is already first in the projected order.
    let natural = sort == LibrarySort::Library
        || (sort == LibrarySort::RecentlyPlayed && app.recent_contexts.is_empty());
    if !natural || !app.settings.pinned_contexts.is_empty() {
        if (32..=32_768).contains(&entries.len()) {
            let order = cached_indices(ui.ctx(), app, sort, &entries, prefix);
            apply_order(app, filter, &mut entries, &order);
        } else {
            order_entries(app, filter, sort, &mut entries);
        }
    }
    let custom_order = filter == Filter::Playlists && sort == LibrarySort::Local;
    let pins = app.settings.library_pins();
    let pinned_rows = entries
        .iter()
        .take_while(|entry| pins.iter().any(|key| key == entry.ordering_key(app)))
        .count();
    let playing_context = app.playing_context_uri();
    let context_playing = app.believed_playing();
    let current_page = app.page().clone();

    library_rows(ui, scroll_header, |ui| {
        if egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx())
            || egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx())
        {
            super::widgets::scroll_during_drag(ui);
        }
        if loading {
            super::widgets::loading_row(ui, &palette, app.locale);
        }
        if let Some(error) = &error {
            super::widgets::error_row(ui, app, error, None);
        }
        if entries.is_empty() && !loading && error.is_none() {
            ui.add_space(12.0);
            theme::subtle(
                ui,
                &palette,
                &if needle.is_empty() {
                    gettext(app.locale, "Nothing here yet.")
                } else {
                    gettext(app.locale, "No matches.")
                },
            );
        }
        if app.settings.sidebar_grid {
            library_grid(
                app,
                ui,
                &mut entries,
                filter,
                custom_order,
                pinned_rows,
                grid_art,
            );
            if let Some(page) = more_page {
                super::widgets::load_more_when_near_end(ui, app, page, true);
            }
            ui.add_space(grid_art.map_or(0.0, |rect| ui.max_rect().bottom() - rect.top()));
            return;
        }

        let compact = app.settings.sidebar_compact;
        let row_height = if compact {
            COMPACT_ROW_HEIGHT
        } else {
            DEFAULT_ROW_HEIGHT
        };
        // Calculate drop positions from fixed row height because rows shift
        // before drawing.
        let list_top = ui.cursor().top();
        let pointer = ui.ctx().pointer_latest_pos().filter(|pos| {
            ui.clip_rect().contains(*pos) && ui.rect_contains_pointer(ui.clip_rect())
        });
        // Tracks may drop on Liked Songs or playlists that take songs
        // from this account.
        let dragging_song = egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx());
        let drop_target = dragging_song
            .then_some(pointer)
            .flatten()
            .map(|pos| ((pos.y - list_top) / row_height).floor())
            .filter(|row| *row >= 0.0 && *row < entries.len() as f32)
            .map(|row| row as usize)
            .filter(|row| entries[*row].liked || entries[*row].editable);
        // Sidebar entries, including Liked Songs, drop between rows.
        let reordering = egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx());
        let reorder_slot = reordering.then_some(pointer).flatten().map(|pos| {
            (((pos.y - list_top) / row_height).round().max(0.0) as usize).min(entries.len())
        });
        let now = ui.input(|i| i.time);
        let reduced =
            app.budget == crate::power::Budget::Background || crate::motion::reduced(ui.ctx());
        super::widgets::virtual_rows(ui, entries.len(), row_height, |ui, index| {
            entries[index].prepare_visible(app);
            let entry = &entries[index];
            let droppable = entry.liked || entry.editable;
            let drop_hover = drop_target == Some(index);
            let active = entry.folder.is_none() && entry.page.as_ref() == Some(&current_page);
            // Liked Songs has no URI of its own here; Spotify plays it
            // as the account's collection context.
            let current = entry_is_playing_context(entry, playing_context.as_deref());
            let playing = context_playing && current;
            let pinned = pins.iter().any(|key| key == entry.ordering_key(app));
            let (_, rect) = ui.allocate_space(vec2(ui.available_width(), row_height));
            let id = ui.scope_id().with((
                "library-row",
                &entry.uri,
                entry.liked,
                entry.folder.as_ref().map(|(id, _, _)| id),
            ));
            let response = ui.interact(rect, id, Sense::click_and_drag());
            // Only an intended navigation needs the enlarged placeholder.
            // Scrolling through rows must not decode every cover twice.
            if !app.settings.sidebar_compact
                && !dragging_song
                && !reordering
                && (response.hovered() || response.has_focus())
                && let Some(image) = &entry.image
            {
                app.softened_covers
                    .texture(ui.ctx(), app.backend.art(), image);
            }
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::Button,
                    ui.is_enabled(),
                    active,
                    if let Some((_, collapsed, _)) = &entry.folder {
                        app.locale.folder_state_label(&entry.name, *collapsed)
                    } else {
                        entry.name.clone()
                    },
                )
            });
            // Animate rows around the current track or entry drop target.
            let shift = app.sidebar_rows.shifts.offset(
                index,
                if let Some(slot) = reorder_slot {
                    if index < slot { -4.0 } else { 4.0 }
                } else {
                    match drop_target {
                        Some(target) if index < target => -4.0,
                        Some(target) if index > target => 4.0,
                        _ => 0.0,
                    }
                },
                now,
                reduced,
            );
            let rect = rect.translate(vec2(0.0, shift));
            // Set when the cover play button takes a click, so a double
            // click on it does not also play from the row.
            let mut cover_took_click = false;
            if ui.is_rect_visible(rect) {
                if active {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(6), palette.surface);
                } else if response.hovered() {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(6),
                        palette.surface_hover.gamma_multiply(0.6),
                    );
                }
                if drop_hover {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(6),
                        palette.accent.gamma_multiply(0.18),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(6),
                        egui::Stroke::new(1.5, palette.accent),
                        egui::StrokeKind::Inside,
                    );
                }
                let name_color = if playing {
                    palette.accent
                } else {
                    palette.text
                };
                let indent = (entry.depth as f32 * 14.0).min((rect.width() - 112.0).max(0.0));
                let text_left = if let Some((_, collapsed, _)) = &entry.folder {
                    let chevron = if *collapsed {
                        Icon::ChevronRight
                    } else {
                        Icon::ChevronDown
                    };
                    let left = rect.left() + LIBRARY_ITEM_PADDING + indent;
                    chevron.image(palette.secondary, 16.0).paint_at(
                        ui,
                        Rect::from_center_size(
                            pos2(left + 8.0, rect.center().y),
                            Vec2::splat(16.0),
                        ),
                    );
                    Icon::Library.image(palette.secondary, 20.0).paint_at(
                        ui,
                        Rect::from_center_size(
                            pos2(left + 30.0, rect.center().y),
                            Vec2::splat(20.0),
                        ),
                    );
                    left + 46.0
                } else if compact {
                    rect.left() + LIBRARY_ITEM_PADDING + indent
                } else {
                    let cover_rect = Rect::from_center_size(
                        pos2(
                            rect.left() + LIBRARY_ITEM_PADDING + indent + 22.0,
                            rect.center().y,
                        ),
                        Vec2::splat(ROW_ART),
                    );
                    if entry.liked {
                        liked_cover(ui, cover_rect, 6.0);
                    } else {
                        super::widgets::paint_cover(
                            ui,
                            &palette,
                            entry.image.as_deref(),
                            cover_rect,
                            if entry.round { 22.0 } else { 6.0 },
                            if entry.round { Icon::User } else { Icon::Music },
                            Some(app.backend.art()),
                        );
                    }
                    // Hovering the art offers to play right from here.
                    cover_took_click =
                        cover_play_button(app, ui, entry, index, cover_rect, &response, current);
                    cover_rect.right() + 12.0
                };
                // In the full list the pin belongs to the subtitle, leaving
                // the trailing edge free for the playing indicator.
                let inline_pin = pinned && !compact && !entry.subtitle.is_empty();
                let trailing_pin = pinned && !inline_pin;
                let text_right = rect.right()
                    - match (playing, trailing_pin) {
                        (true, true) => 48.0,
                        (true, false) | (false, true) => 28.0,
                        _ => LIBRARY_ITEM_PADDING,
                    };
                let text_rect = Rect::from_min_max(
                    pos2(text_left, rect.top()),
                    pos2(text_right, rect.bottom()),
                );
                let painter = ui.painter().with_clip_rect(text_rect);
                let name_font = theme::medium(if compact { 13.5 } else { 14.0 });
                if response.hovered()
                    && ui.rect_contains_pointer(text_rect)
                    && painter
                        .layout_no_wrap(entry.name.clone(), name_font.clone(), name_color)
                        .size()
                        .x
                        > text_rect.width().floor()
                {
                    response.clone().on_hover_text(&entry.name);
                }
                crate::bidi::paint_fitted_line(
                    &painter,
                    text_rect,
                    rect.center().y - if compact { 0.0 } else { 9.0 },
                    &entry.name,
                    name_font,
                    name_color,
                );
                if !compact {
                    let mut subtitle = text_rect;
                    if inline_pin {
                        let pin = Rect::from_center_size(
                            pos2(text_left + 6.5, rect.center().y + 10.0),
                            Vec2::splat(13.0),
                        );
                        Icon::Pin.image(palette.accent, 13.0).paint_at(ui, pin);
                        subtitle.min.x += 17.0;
                    }
                    crate::bidi::paint_fitted_line(
                        &painter,
                        subtitle,
                        rect.center().y + 10.0,
                        &entry.subtitle,
                        theme::regular(12.5),
                        palette.secondary,
                    );
                }
                if playing {
                    let icon_rect = Rect::from_center_size(
                        pos2(rect.right() - 16.0, rect.center().y),
                        Vec2::splat(16.0),
                    );
                    Icon::Volume2
                        .image(palette.accent, 16.0)
                        .paint_at(ui, icon_rect);
                }
                if trailing_pin {
                    let inset = if playing { 36.0 } else { 16.0 };
                    let icon_rect = Rect::from_center_size(
                        pos2(rect.right() - inset, rect.center().y),
                        Vec2::splat(13.0),
                    );
                    Icon::Pin
                        .image(palette.secondary, 13.0)
                        .paint_at(ui, icon_rect);
                }
                // Rows that cannot take the song step back a little.
                if dragging_song && !droppable {
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(6),
                        palette.panel.gamma_multiply(0.5),
                    );
                }
            }
            finish_entry_interaction(
                app,
                ui,
                &response,
                entry,
                cover_took_click,
                custom_order,
                true,
            );
        });
        if app.sidebar_rows.shifts.finish_frame() {
            if app.budget == crate::power::Budget::Saver {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(1.0 / 30.0));
            } else {
                ui.ctx().request_repaint();
            }
        }
        if let Some(slot) = reorder_slot {
            // A line in the gap the rows opened, so the eye lands
            // where the row will.
            let y = list_top + slot as f32 * row_height;
            ui.painter().hline(
                ui.max_rect().x_range().shrink(6.0),
                y,
                egui::Stroke::new(2.0, palette.accent),
            );
            if ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
                && let Some(drag) = egui::DragAndDrop::take_payload::<DragEntry>(ui.ctx())
            {
                if filter == Filter::Playlists {
                    drop_playlist_row(app, &entries, pinned_rows, slot, &drag.uri);
                } else {
                    drop_row(app, &entries, pinned_rows, slot, &drag.uri);
                }
            }
        }
        if let Some(page) = more_page {
            super::widgets::load_more_when_near_end(ui, app, page, true);
        }
    });
    app.sidebar_rows.recycle(entries);
}

fn library_rows(ui: &mut egui::Ui, scroll_header: bool, rows: impl FnOnce(&mut egui::Ui)) {
    if scroll_header {
        rows(ui);
    } else {
        library_scroll(ui, "sidebar-list", rows);
    }
}

fn library_scroll(ui: &mut egui::Ui, id: &str, body: impl FnOnce(&mut egui::Ui)) {
    crate::autoscroll::show(
        ui,
        id,
        egui::ScrollArea::vertical()
            .min_scrolled_height(0.0)
            .auto_shrink([false, false]),
        egui::Vec2b::new(false, true),
        body,
    );
}

const LIBRARY_CONTROLS: f32 = 280.0;
const MIN_ART: f32 = 80.0;
const EXPANDED_ART_GAP: f32 = 10.0;
const LIBRARY_ITEM_PADDING: f32 = 8.0;
/// The cover of a list row.
const ROW_ART: f32 = 44.0;
const GRID_MIN_CARD_WIDTH: f32 = 108.0;
const GRID_MAX_COLUMNS: usize = 4;
const GRID_TEXT_HEIGHT: f32 = 44.0;

#[derive(Clone, Copy)]
struct GridLayout {
    columns: usize,
    card_width: f32,
    card_height: f32,
    row_height: f32,
}

fn grid_layout(width: f32) -> GridLayout {
    let columns = ((width / GRID_MIN_CARD_WIDTH).floor() as usize).clamp(2, GRID_MAX_COLUMNS);
    let card_width = (width / columns as f32).max(1.0);
    let card_height = card_width + GRID_TEXT_HEIGHT;
    GridLayout {
        columns,
        card_width,
        card_height,
        row_height: card_height,
    }
}

fn paint_grid_text(
    ui: &egui::Ui,
    rect: Rect,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
) {
    let galley = crate::bidi::layout(
        ui.painter(),
        text,
        font,
        color,
        rect.width(),
        1,
        Some(crate::bidi::ELLIPSIS),
    );
    ui.painter()
        .galley(crate::bidi::galley_pos(rect, &galley), galley, color);
}

fn grid_reorder_slot(
    pointer: egui::Pos2,
    origin: egui::Pos2,
    layout: GridLayout,
    count: usize,
) -> usize {
    let row = ((pointer.y - origin.y) / layout.row_height)
        .floor()
        .max(0.0) as usize;
    let column = ((pointer.x - origin.x) / layout.card_width)
        .floor()
        .max(0.0)
        .min((layout.columns - 1) as f32) as usize;
    let after = pointer.x - origin.x - column as f32 * layout.card_width > layout.card_width / 2.0;
    (row * layout.columns + column + usize::from(after)).min(count)
}

fn library_grid(
    app: &mut App,
    ui: &mut egui::Ui,
    entries: &mut [Entry],
    filter: Filter,
    custom_order: bool,
    pinned_rows: usize,
    grid_art: Option<Rect>,
) {
    if entries.is_empty() {
        return;
    }
    let palette = app.palette;
    let pins = app.settings.library_pins();
    let playing_context = app.playing_context_uri();
    let context_playing = app.believed_playing();
    let current_page = app.page().clone();
    let layout = grid_layout(ui.available_width());
    let origin = ui.cursor().min;
    let pointer = ui.ctx().pointer_latest_pos().filter(|pos| {
        ui.clip_rect().contains(*pos)
            && ui.rect_contains_pointer(ui.clip_rect())
            && !grid_art.is_some_and(|art| art.contains(*pos))
    });
    let dragging_song = egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx());
    let reordering = egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx());
    let reorder_slot = reordering
        .then_some(pointer)
        .flatten()
        .map(|pointer| grid_reorder_slot(pointer, origin, layout, entries.len()));
    let row_count = entries.len().div_ceil(layout.columns);
    let grid_id = ui.unique_id().with("library-grid");

    super::widgets::virtual_rows(ui, row_count, layout.row_height, |ui, row| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let start = row * layout.columns;
            let end = (start + layout.columns).min(entries.len());
            for index in start..end {
                entries[index].prepare_visible(app);
                let entry = &entries[index];
                let entry_id = (
                    entry.ordering_key(app),
                    entry.liked,
                    entry.folder.as_ref().map(|(id, _, _)| id.as_str()),
                );
                ui.scope_builder(
                    egui::UiBuilder::new().scope_id(grid_id.with(entry_id)),
                    |ui| {
                        let active =
                            entry.folder.is_none() && entry.page.as_ref() == Some(&current_page);
                        let playing_here =
                            entry_is_playing_context(entry, playing_context.as_deref());
                        let playing = context_playing && playing_here;
                        let pinned = pins.iter().any(|key| key == entry.ordering_key(app));
                        let droppable = entry.liked || entry.editable;
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(layout.card_width, layout.card_height),
                            Sense::click_and_drag(),
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Button,
                                ui.is_enabled(),
                                active,
                                if let Some((_, collapsed, _)) = &entry.folder {
                                    app.locale.folder_state_label(&entry.name, *collapsed)
                                } else {
                                    entry.name.clone()
                                },
                            )
                        });
                        let cover_rect = Rect::from_min_size(
                            rect.min + Vec2::splat(LIBRARY_ITEM_PADDING),
                            Vec2::splat(layout.card_width - LIBRARY_ITEM_PADDING * 2.0),
                        );
                        let mut cover_took_click = false;
                        if ui.is_rect_visible(rect) {
                            if active {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(6),
                                    palette.surface,
                                );
                            } else if response.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(6),
                                    palette.surface_hover.gamma_multiply(0.6),
                                );
                            }
                            if entry.liked {
                                liked_cover(ui, cover_rect, 6.0);
                            } else if entry.folder.is_some() {
                                ui.painter().rect_filled(
                                    cover_rect,
                                    CornerRadius::same(6),
                                    palette.surface,
                                );
                                Icon::Library
                                    .image(palette.secondary, layout.card_width * 0.3)
                                    .paint_at(
                                        ui,
                                        Rect::from_center_size(
                                            cover_rect.center(),
                                            Vec2::splat(layout.card_width * 0.3),
                                        ),
                                    );
                            } else {
                                super::widgets::paint_cover(
                                    ui,
                                    &palette,
                                    entry.grid_image.as_deref().or(entry.image.as_deref()),
                                    cover_rect,
                                    if entry.round {
                                        layout.card_width / 2.0
                                    } else {
                                        6.0
                                    },
                                    if entry.round { Icon::User } else { Icon::Music },
                                    Some(app.backend.art()),
                                );
                            }

                            cover_took_click = grid_play_button(
                                app,
                                ui,
                                entry,
                                cover_rect,
                                &response,
                                playing_here,
                            );

                            let text_left = rect.left() + LIBRARY_ITEM_PADDING;
                            let text_width = (rect.width() - LIBRARY_ITEM_PADDING * 2.0).max(0.0);
                            paint_grid_text(
                                ui,
                                Rect::from_min_size(
                                    pos2(text_left, cover_rect.bottom() + 4.0),
                                    vec2(text_width, 18.0),
                                ),
                                &entry.name,
                                theme::medium(13.5),
                                if playing {
                                    palette.accent
                                } else {
                                    palette.text
                                },
                            );
                            paint_grid_text(
                                ui,
                                Rect::from_min_size(
                                    pos2(text_left, cover_rect.bottom() + 23.0),
                                    vec2(text_width, 17.0),
                                ),
                                &entry.grid_subtitle,
                                theme::regular(12.0),
                                palette.secondary,
                            );

                            if pinned {
                                let pin_rect = grid_pin_rect(cover_rect);
                                ui.painter().circle_filled(
                                    pin_rect.center(),
                                    pin_rect.width() / 2.0,
                                    egui::Color32::from_black_alpha(170),
                                );
                                Icon::Pin.image(egui::Color32::WHITE, 12.0).paint_at(
                                    ui,
                                    Rect::from_center_size(pin_rect.center(), Vec2::splat(12.0)),
                                );
                            }
                            if dragging_song && !droppable {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(6),
                                    palette.panel.gamma_multiply(0.5),
                                );
                            } else if dragging_song
                                && droppable
                                && pointer.is_some_and(|pos| rect.contains(pos))
                            {
                                ui.painter().rect_stroke(
                                    cover_rect,
                                    CornerRadius::same(6),
                                    egui::Stroke::new(2.0, palette.accent),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if reorder_slot == Some(index) {
                                ui.painter().vline(
                                    rect.left(),
                                    rect.y_range(),
                                    egui::Stroke::new(2.0, palette.accent),
                                );
                            }
                            if index + 1 == entries.len() && reorder_slot == Some(entries.len()) {
                                ui.painter().vline(
                                    rect.right(),
                                    rect.y_range(),
                                    egui::Stroke::new(2.0, palette.accent),
                                );
                            }
                        }

                        finish_entry_interaction(
                            app,
                            ui,
                            &response,
                            entry,
                            cover_took_click,
                            custom_order,
                            pointer.is_some(),
                        );
                    },
                );
            }
        });
    });

    if let Some(slot) = reorder_slot
        && ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(drag) = egui::DragAndDrop::take_payload::<DragEntry>(ui.ctx())
    {
        if filter == Filter::Playlists {
            drop_playlist_row(app, entries, pinned_rows, slot, &drag.uri);
        } else {
            drop_row(app, entries, pinned_rows, slot, &drag.uri);
        }
    }
}

fn entry_menu(app: &mut App, response: &egui::Response, entry: &Entry, custom_order: bool) {
    if !entry.uri.is_empty() {
        let owned_playlist = entry
            .owned
            .then_some(entry.playlist_index())
            .flatten()
            .and_then(|index| {
                app.library
                    .playlists
                    .get()
                    .and_then(|list| list.get(index))
                    .cloned()
            });
        fastframe_ui::Menu::new().show_context(response, |ui| {
            super::widgets::context_menu_items(
                ui,
                app,
                &entry.uri,
                &entry.name,
                owned_playlist.as_ref(),
            );
            pin_menu(app, ui, &entry.uri);
            if custom_order
                && super::widgets::menu_item(
                    ui,
                    &app.palette,
                    Some(Icon::Clock),
                    &gettext(app.locale, "Sort by recently played"),
                )
            {
                app.actions.push(Action::SetLibrarySort {
                    shelf: Filter::Playlists,
                    sort: LibrarySort::RecentlyPlayed,
                });
            }
        });
    } else if entry.liked {
        fastframe_ui::Menu::new().show_context(response, |ui| {
            // The same width as every other menu; without it the menu
            // stretches as wide as the window.
            ui.ui().set_min_width(200.0);
            ui.ui().set_max_width(300.0);
            if super::widgets::menu_item(
                ui,
                &app.palette,
                Some(Icon::Play),
                &gettext(app.locale, "Play"),
            ) && let Some(user) = &app.user
            {
                app.actions.push(Action::PlayContext {
                    uri: crate::link::liked_songs_uri(&user.id),
                    offset_uri: None,
                    offset_index: None,
                });
            }
            pin_menu(app, ui, LIKED_SONGS_KEY);
        });
    }
}

fn pin_menu(app: &mut App, ui: &mut fastframe_ui::MenuUi<'_>, key: &str) {
    let mut pins = app.settings.library_pins();
    let pinned = pins.iter().any(|held| held == key);
    let label = if pinned {
        gettext(app.locale, "Unpin")
    } else {
        gettext(app.locale, "Pin to top")
    };
    if super::widgets::menu_item(
        ui,
        &app.palette,
        Some(if pinned { Icon::PinOff } else { Icon::Pin }),
        &label,
    ) {
        if pinned {
            pins.retain(|held| held != key);
        } else {
            pins.push(key.to_string());
        }
        app.actions.push(Action::ArrangeLibrary {
            pinned: pins,
            playlist_order: None,
        });
    }
}

/// Drops within the pin block arrange pins. Below it, a drop unpins the
/// moved row and saves the full playlist arrangement at the chosen gap.
fn drop_playlist_row(app: &mut App, entries: &[Entry], pinned_rows: usize, slot: usize, key: &str) {
    if key != LIKED_SONGS_KEY
        && !app
            .library
            .playlists
            .get()
            .is_some_and(|playlists| playlists.iter().any(|playlist| playlist.uri == key))
    {
        return;
    }
    let was_pinned = app.settings.library_pins().iter().any(|held| held == key);
    if slot < pinned_rows || (was_pinned && slot == pinned_rows) {
        drop_row(app, entries, pinned_rows, slot, key);
        return;
    }
    let mut pins = app.settings.library_pins();
    pins.retain(|held| held != key);
    let mut order = full_playlist_order(app);
    let anchor = entries
        .iter()
        .skip(slot)
        .find_map(|entry| {
            if let Some((id, _, _)) = &entry.folder {
                // A drop before a collapsed folder precedes its first child
                // when switching to the flat local arrangement.
                let start = app.rootlist.iter().position(|row| matches!(row, crate::player::RootlistEntry::FolderStart { id: found, .. } if found == id))?;
                app.rootlist[start + 1..].iter().find_map(|row| match row {
                    crate::player::RootlistEntry::Playlist(held) if held != key && order.contains(held) => Some(held.as_str()),
                    _ => None,
                })
            } else {
                let held = entry.ordering_key(app);
                (!held.is_empty() && held != key).then_some(held)
            }
        })
        .map(str::to_string);
    order.retain(|held| held != key);
    let at = anchor
        .and_then(|anchor| order.iter().position(|held| *held == anchor))
        .unwrap_or(order.len());
    order.insert(at, key.to_string());
    app.actions.push(Action::ArrangeLibrary {
        pinned: pins,
        playlist_order: Some(order),
    });
}

/// Every unpinned loaded playlist in the selected shelf order, including
/// rows hidden by a search or collapsed folder. A drag snapshots this
/// whole arrangement before applying its new local position.
fn full_playlist_order(app: &App) -> Vec<String> {
    let Some(playlists) = app.library.playlists.get() else {
        return Vec::new();
    };
    let mut entries: Vec<_> = playlists
        .iter()
        .enumerate()
        .map(|(index, playlist)| {
            playlist_entry(playlist, index, app.user_id().unwrap_or(""), false, 0)
        })
        .collect();
    entries.push(liked_entry(app));
    order_entries(
        app,
        Filter::Playlists,
        selected_sort(app, Filter::Playlists),
        &mut entries,
    );
    let pins = app.settings.library_pins();
    entries
        .iter()
        .map(|entry| entry.ordering_key(app).to_string())
        .filter(|key| !pins.contains(key))
        .collect()
}

/// Reorders the pin block without disturbing pins on another shelf.
fn drop_row(app: &mut App, entries: &[Entry], pinned_rows: usize, slot: usize, key: &str) {
    let mut pins = app.settings.library_pins();
    pins.retain(|held| held != key);
    if slot <= pinned_rows {
        let anchor = entries[..pinned_rows]
            .iter()
            .skip(slot)
            .map(|entry| entry.ordering_key(app))
            .find(|held| *held != key);
        let at = anchor
            .and_then(|anchor| pins.iter().position(|held| held == anchor))
            .unwrap_or(pins.len());
        pins.insert(at, key.to_string());
    }
    app.actions.push(Action::ArrangeLibrary {
        pinned: pins,
        playlist_order: None,
    });
}

/// The purple-to-blue Liked Songs tile.
pub fn liked_cover(ui: &egui::Ui, rect: Rect, radius: f32) {
    let texture_id = egui::Id::unique("liked-cover-gradient");
    let texture = ui
        .data(|data| data.get_temp::<egui::TextureHandle>(texture_id))
        .unwrap_or_else(|| {
            let size = 64;
            let lerp = |a: u8, b: u8, t: f32| (a as f32 + (b as f32 - a as f32) * t) as u8;
            let top_left = [0x45, 0x0a, 0xf5];
            let top_right = [0x6a, 0x3a, 0xe8];
            let bottom_left = [0x8e, 0x9f, 0xe5];
            let bottom_right = [0xc4, 0xef, 0xd9];
            let pixels = (0..size)
                .flat_map(|y| {
                    let y = y as f32 / (size - 1) as f32;
                    (0..size).map(move |x| {
                        let x = x as f32 / (size - 1) as f32;
                        egui::Color32::from_rgb(
                            lerp(
                                lerp(top_left[0], top_right[0], x),
                                lerp(bottom_left[0], bottom_right[0], x),
                                y,
                            ),
                            lerp(
                                lerp(top_left[1], top_right[1], x),
                                lerp(bottom_left[1], bottom_right[1], x),
                                y,
                            ),
                            lerp(
                                lerp(top_left[2], top_right[2], x),
                                lerp(bottom_left[2], bottom_right[2], x),
                                y,
                            ),
                        )
                    })
                })
                .collect();
            let texture = ui.ctx().load_texture(
                "liked-cover-gradient",
                egui::ColorImage::new([size, size], pixels),
                egui::TextureOptions::LINEAR,
            );
            ui.data_mut(|data| data.insert_temp(texture_id, texture.clone()));
            texture
        });
    egui::Image::new(&texture)
        .corner_radius(CornerRadius::same(radius.min(127.0) as u8))
        .paint_at(ui, rect);
    let size = rect.width() * 0.45;
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size));
    Icon::HeartFilled
        .image(egui::Color32::WHITE, size)
        .paint_at(ui, icon_rect);
}

#[cfg(all(test, feature = "demo"))]
mod ordering_tests {
    use super::*;
    use crate::api::models::Playlist;
    use crate::settings::Settings;

    #[test]
    fn sidebar_reuses_only_empty_bounded_row_storage() {
        let mut app = app("row-buffer");
        let mut rows = Vec::with_capacity(64);
        rows.push(liked_entry(&app));
        let capacity = rows.capacity();
        app.sidebar_rows.recycle(rows);
        rows = app.sidebar_rows.take();
        assert_eq!(rows.capacity(), capacity);
        assert!(rows.is_empty());
        app.sidebar_rows.recycle(rows);
        app.trim_memory_caches(true);
        assert_eq!(app.sidebar_rows.take().capacity(), 0, "tray");
        app.sidebar_rows.recycle(Vec::with_capacity(512));
        assert_eq!(app.sidebar_rows.take().capacity(), 0, "filter shrank");
        app.sidebar_rows
            .recycle(Vec::with_capacity(RowBuffer::LIMIT + 1));
        assert_eq!(app.sidebar_rows.take().capacity(), 0, "oversize shelf");
    }

    /// Create an isolated demo application with deliberately nonalphabetical rows
    /// and known recent plays so ordering tests can distinguish each sort mode.
    fn app(name: &str) -> App {
        let mut app = crate::app::tests::isolated_app(&crate::backend::Waker::default(), name);
        crate::demo::populate(&mut app);
        app.library.playlists = Loadable::Loaded(
            [
                ("a", "Zebra"),
                ("b", "Alpha"),
                ("c", "alpha"),
                ("d", "Beta"),
            ]
            .into_iter()
            .map(|(id, name)| Playlist {
                id: id.into(),
                name: name.into(),
                uri: format!("spotify:playlist:{id}"),
                ..Default::default()
            })
            .collect(),
        );
        app.recent_contexts = vec![uri("d"), uri("a")];
        app
    }

    /// Drain queued UI actions through the real handler before checking the
    /// resulting saved order, pin state, or filter preference.
    fn apply_actions(app: &mut App) {
        for action in std::mem::take(&mut app.actions) {
            app.apply(action, &egui::Context::default());
        }
    }

    /// Give a fixture playlist the same URI key used by rootlist order and pins.
    fn uri(id: &str) -> String {
        format!("spotify:playlist:{id}")
    }

    /// Project every fixture playlist as a flat row, retaining its library index
    /// and leaving ownership and edit permissions disabled for ordering-only tests.
    fn rows(app: &App) -> Vec<Entry> {
        app.library
            .playlists
            .get()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(index, playlist)| {
                let mut entry = playlist_entry(playlist, index, "", false, 0);
                entry.prepare_visible(app);
                entry
            })
            .collect()
    }

    /// Extract compact playlist IDs in display order for assertions.
    /// Liked Songs has an empty URI, so its position is represented by an empty ID.
    fn ids(entries: &[Entry]) -> Vec<&str> {
        entries
            .iter()
            .map(|entry| entry.uri.rsplit(':').next().unwrap())
            .collect()
    }

    /// Build a mixed library with two owned playlists, a foreign collaborative
    /// playlist, and an unknown owner, retaining their original library indices.
    fn ownership_app(name: &str) -> App {
        let mut app = app(name);
        let id = app.user_id().unwrap().to_string();
        let playlists = app.library.playlists.get_mut().unwrap();
        playlists[0].owner.id = Some(id.clone());
        playlists[1].owner.id = Some("someone-else".into());
        playlists[1].collaborative = true;
        playlists[2].owner.id = Some(id);
        // The last playlist has no known owner.
        app
    }

    /// Run the production playlist projection and ordering together so assertions
    /// observe the same filtered, sorted, and pinned rows as the sidebar.
    fn projected(app: &App, needle: &str) -> Vec<Entry> {
        let mut entries = Vec::new();
        playlist_rows(
            app,
            selected_sort(app, Filter::Playlists),
            needle,
            &mut entries,
        );
        order_entries(
            app,
            Filter::Playlists,
            selected_sort(app, Filter::Playlists),
            &mut entries,
        );
        for entry in &mut entries {
            entry.prepare_visible(app);
        }
        entries
    }

    /// Verify that ownership filtering composes with search and pins while
    /// retaining source indices, sort selection, and the saved local arrangement.
    #[test]
    fn by_you_uses_account_ownership_and_composes_with_search_sort_and_pins() {
        let mut app = ownership_app("by-you");
        app.settings.sidebar_order = [uri("b"), uri("c"), uri("a"), uri("d")].to_vec();
        app.settings.pinned_contexts = [uri("b"), uri("a")].to_vec();
        app.apply(Action::SetLibraryByYou(true), &egui::Context::default());
        let entries = projected(&app, "");
        assert!(entries.iter().any(|entry| entry.liked));
        assert_eq!(
            ids(&entries)
                .into_iter()
                .filter(|id| !id.is_empty())
                .collect::<Vec<_>>(),
            ["a", "c"]
        );
        assert_eq!(
            entries
                .iter()
                .find(|entry| entry.uri == uri("c"))
                .unwrap()
                .playlist_index(),
            Some(2)
        );
        assert_eq!(ids(&projected(&app, "alpha")), ["c"]);
        assert!(projected(&app, "no match").is_empty());
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        assert_eq!(ids(&projected(&app, "alpha")), ["c"]);
        app.settings.pinned_contexts.clear();
        let named = projected(&app, "");
        assert_eq!(
            named
                .iter()
                .filter(|entry| !entry.liked)
                .map(|entry| entry.uri.as_str())
                .collect::<Vec<_>>(),
            [uri("c"), uri("a")]
        );
        app.apply(Action::SetLibraryByYou(false), &egui::Context::default());
        assert_eq!(projected(&app, "").len(), 5);
        assert_eq!(
            app.settings.sidebar_order,
            [uri("b"), uri("c"), uri("a"), uri("d")]
        );
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Name);
        app.backend.shutdown();
    }

    /// Ensure changing accounts reevaluates ownership and that missing or empty
    /// account identities never match playlists whose owners are unknown.
    #[test]
    fn by_you_rechecks_ownership_after_account_changes_and_keeps_missing_owners_out() {
        let mut app = ownership_app("by-you-account");
        app.settings.library_by_you = true;
        app.user.as_mut().unwrap().id = "someone-else".into();
        assert_eq!(ids(&projected(&app, "alpha")), ["b"]);
        app.user = None;
        assert!(projected(&app, "").iter().all(|entry| entry.liked));
        app.library.playlists.get_mut().unwrap()[3].owner.id = Some(String::new());
        assert!(projected(&app, "beta").is_empty());
        app.backend.shutdown();
    }

    #[test]
    fn folder_counts_follow_occurrences_and_tolerate_partial_trees() {
        use crate::player::RootlistEntry::*;
        let folder = || FolderStart {
            id: "same".into(),
            name: String::new(),
        };
        let rows = [
            FolderEnd,
            folder(),
            Playlist(uri("a")),
            folder(),
            Playlist(uri("b")),
            Playlist(uri("b")),
            FolderEnd,
            FolderEnd,
            folder(),
            Playlist(uri("c")),
        ];
        assert_eq!(folder_counts(&rows, |_| true), [3, 2, 1]);
        assert_eq!(folder_counts(&rows, |u| u == uri("b")), [2, 2, 0]);
        let mut app = app("deep-folders");
        app.rootlist = (0..300).map(|_| folder()).collect();
        app.rootlist.push(Playlist(uri("a")));
        let mut entries = Vec::new();
        playlist_rows(&app, LibrarySort::Spotify, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert!(
            entries
                .iter()
                .any(|e| e.depth == 300 && e.row_uri(&app) == uri("a"))
        );
        app.backend.shutdown();
    }

    /// Ensure the owned view keeps collapsed folders collapsed, hides folders
    /// left empty, and disabling it restores the tree without changing
    /// folder expansion state.
    #[test]
    fn by_you_keeps_collapsed_folders_and_hides_emptied_ones() {
        use crate::player::RootlistEntry;
        let mut app = ownership_app("by-you-folders");
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            RootlistEntry::Playlist(uri("c")),
            RootlistEntry::FolderEnd,
            RootlistEntry::FolderStart {
                id: "empty".into(),
                name: "Empty".into(),
            },
            RootlistEntry::Playlist(uri("b")),
            RootlistEntry::FolderEnd,
        ];
        app.collapsed_folders = vec!["folder".into()];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        assert!(
            projected(&app, "")
                .iter()
                .any(|entry| entry.folder.is_some())
        );
        assert!(
            !projected(&app, "")
                .iter()
                .any(|entry| entry.uri == uri("c"))
        );
        app.settings.library_by_you = true;
        let entries = projected(&app, "");
        let folder = entries
            .iter()
            .find(|entry| {
                entry
                    .folder
                    .as_ref()
                    .is_some_and(|folder| folder.0 == "folder")
            })
            .expect("owned folder stays");
        assert_eq!(folder.folder.as_ref().unwrap().2, 1);
        assert_eq!(folder.depth, 0);
        assert!(!entries.iter().any(|entry| {
            entry
                .folder
                .as_ref()
                .is_some_and(|folder| folder.0 == "empty")
        }));
        // The collapsed folder keeps hiding its owned playlist; the other
        // owned playlist waits at the top level.
        assert!(
            !entries.iter().any(|entry| entry.uri == uri("c")),
            "collapsed folders stay collapsed"
        );
        let top = entries
            .iter()
            .find(|entry| entry.uri == uri("a"))
            .expect("owned top-level playlist stays");
        assert_eq!(top.depth, 0);
        assert!(entries.iter().any(|entry| entry.liked));
        // Expanding reveals the owned playlist inside its folder.
        app.collapsed_folders.clear();
        let expanded = projected(&app, "");
        let inside = expanded
            .iter()
            .find(|entry| entry.uri == uri("c"))
            .expect("owned playlist in its folder");
        assert_eq!(inside.depth, 1);
        app.collapsed_folders = vec!["folder".into()];
        app.settings.library_by_you = false;
        let restored = projected(&app, "");
        assert!(restored.iter().any(|entry| {
            entry
                .folder
                .as_ref()
                .is_some_and(|folder| folder.0 == "empty")
        }));
        assert_eq!(app.collapsed_folders, ["folder"]);
        app.backend.shutdown();
    }

    /// Verify the owned Spotify order keeps folders, uses the first duplicate
    /// rootlist entry, keeps unlisted playlists visible, and applies pins
    /// without rewriting data.
    #[test]
    fn by_you_spotify_order_keeps_folders_first_occurrences_missing_rows_and_pins() {
        use crate::player::RootlistEntry;
        let mut app = ownership_app("by-you-rootlist-index");
        let owner = app.user_id().unwrap().to_string();
        app.library.playlists.get_mut().unwrap()[3].owner.id = Some(owner);
        app.settings.library_by_you = true;
        app.settings.liked_songs_pinned = false;
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            RootlistEntry::Playlist(uri("c")),
            RootlistEntry::Playlist(uri("b")),
            RootlistEntry::FolderEnd,
            RootlistEntry::Playlist(uri("a")),
            RootlistEntry::Playlist(uri("c")),
        ];
        let rootlist = app.rootlist.clone();
        let entries = projected(&app, "");
        let folder = entries
            .iter()
            .find(|entry| entry.folder.is_some())
            .expect("folder stays with the filter on");
        assert_eq!(folder.folder.as_ref().unwrap().2, 1);
        assert_eq!(folder.depth, 0);
        assert_eq!(
            entries
                .iter()
                .find(|entry| entry.uri == uri("c"))
                .expect("owned playlist stays in its folder")
                .depth,
            1
        );
        assert!(!entries.iter().any(|entry| entry.uri == uri("b")));
        assert_eq!(ids(&entries), ["", "c", "a", "d", ""]);
        app.settings.pinned_contexts = vec![uri("a")];
        assert_eq!(ids(&projected(&app, "")), ["a", "", "c", "d", ""]);
        assert_eq!(app.rootlist, rootlist);
        assert_eq!(
            app.library
                .playlists
                .get()
                .unwrap()
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c", "d"]
        );
        app.backend.shutdown();
    }

    /// Check that pre-filter settings load with By You disabled and an enabled
    /// preference survives serialization without requiring a settings migration.
    #[test]
    fn by_you_defaults_off_in_older_settings_and_round_trips() {
        let mut settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(!settings.library_by_you);
        settings.library_by_you = true;
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(restored.library_by_you);
    }

    #[test]
    fn only_visible_rows_prepare_the_correct_playlist_after_sorting() {
        let mut app = app("visible-playlists");
        app.library.playlists.get_mut().unwrap()[0]
            .owner
            .display_name = Some("Zed".into());
        let mut entries = Vec::new();
        playlist_rows(&app, LibrarySort::Name, "", &mut entries);
        entries.retain(|e| e.playlist_index().is_some());
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert!(entries.iter().all(|e| e.subtitle.is_empty()
            && e.uri.is_empty()
            && e.name.is_empty()
            && e.page.is_none()));
        let index = entries
            .iter()
            .position(|e| e.row_uri(&app) == uri("a"))
            .unwrap();
        assert_ne!(index, 0);
        entries[index].prepare_visible(&app);
        assert_eq!(entries[index].name, "Zebra");
        assert_eq!(entries[index].uri, uri("a"));
        assert_eq!(entries[index].page, Some(Page::Playlist("a".into())));
        assert!(entries[index].subtitle.contains("Zed"));
        assert_eq!(entries.iter().filter(|e| !e.subtitle.is_empty()).count(), 1);
        app.backend.shutdown();
    }

    #[test]
    fn unpainted_playlists_keep_their_drag_anchor_and_sort_keys() {
        let mut app = app("unpainted-anchor");
        app.settings.liked_songs_pinned = false;
        app.settings.pinned_contexts.clear();
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        app.settings.sidebar_order = ["a", "b", "c", "d"].map(uri).to_vec();
        let mut entries = Vec::new();
        playlist_rows(&app, LibrarySort::Local, "", &mut entries);
        entries.retain(|e| !e.liked);
        let ctx = egui::Context::default();
        let order = cached_indices(
            &ctx,
            &app,
            LibrarySort::Name,
            &entries,
            PlaylistPrefix::default(),
        );
        app.library.playlists.get_mut().unwrap()[0].name = "000".into();
        let renamed = cached_indices(
            &ctx,
            &app,
            LibrarySort::Name,
            &entries,
            PlaylistPrefix::default(),
        );
        assert_ne!(order, renamed);
        assert_eq!(renamed[0], 0);
        entries[3].prepare_visible(&app);
        drop_playlist_row(&mut app, &entries, 0, 1, &uri("d"));
        apply_actions(&mut app);
        let order = full_playlist_order(&app);
        let d = order.iter().position(|key| key == &uri("d")).unwrap();
        assert_eq!(order[d + 1], uri("b"));
        app.backend.shutdown();
    }

    #[test]
    fn offscreen_library_rows_keep_only_indices_until_painted() {
        let mut app = app("visible-library");
        let artist = app.library.artists.items[0].clone();
        let album = app.library.albums.items[0].clone();
        app.library.artists.items = vec![artist; 2048];
        app.library.albums.items = vec![album; 2048];
        let mut entries = Vec::new();
        artist_rows(&app, "", &mut entries);
        album_rows(&app, "", &mut entries);
        assert_eq!(entries.len(), 4096);
        assert!(entries.iter().all(|row| row.page.is_none()
            && row.name.capacity() == 0
            && row.uri.capacity() == 0
            && row.subtitle.capacity() == 0
            && row.grid_subtitle.capacity() == 0
            && row.image.is_none()
            && row.grid_image.is_none()));
        for i in [0, 2047, 2048, 4095] {
            let row = &mut entries[i];
            let expected = (row.row_name(&app).to_owned(), row.row_uri(&app).to_owned());
            row.prepare_visible(&app);
            assert_eq!((&row.name, &row.uri), (&expected.0, &expected.1));
            assert!(!row.subtitle.is_empty());
            assert_eq!(row.round, i < 2048);
            assert!(matches!(
                (&row.page, row.round),
                (Some(Page::Album(_)), false) | (Some(Page::Artist(_)), true)
            ));
        }
        assert_eq!(entries.iter().filter(|row| row.page.is_some()).count(), 4);
        app.backend.shutdown();
    }

    #[test]
    fn filtered_album_and_show_use_original_indices_after_sorting() {
        let mut app = app("visible-keys");
        app.library.albums.items[3].album.artists[0].name = "Unique Guest".into();
        let mut entries = Vec::new();
        album_rows(&app, "unique guest", &mut entries);
        assert_eq!(entries.len(), 1);
        entries.push(Entry {
            source: Source::Show(2),
            ..Default::default()
        });
        let show = &app.library.shows.items[2].show;
        app.settings.pinned_contexts = vec![show.uri.clone()];
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert_eq!(entries[0].row_uri(&app), show.uri);
        for row in &mut entries {
            row.prepare_visible(&app);
        }
        assert_eq!(entries[0].page, Some(Page::Show(show.id.clone())));
        assert_eq!(
            entries[1].page,
            Some(Page::Album(app.library.albums.items[3].album.id.clone()))
        );
        assert!(entries[1].subtitle.contains("Unique Guest"));
        app.backend.shutdown();
    }

    #[test]
    fn library_uses_the_square_cover_even_when_only_the_banner_meets_the_target() {
        let mut app = app("grid-square-art");
        let playlist = Playlist {
            images: vec![
                crate::api::models::Image {
                    url: "https://art/square".into(),
                    width: Some(64),
                    height: Some(64),
                },
                crate::api::models::Image {
                    url: "https://art/banner".into(),
                    width: Some(1800),
                    height: Some(600),
                },
            ],
            ..Default::default()
        };
        let mut entry = playlist_entry(&playlist, 0, "", false, 0);
        app.library.playlists = Loadable::Loaded(vec![playlist]);
        app.settings.sidebar_grid = true;
        entry.prepare_visible(&app);
        assert_eq!(entry.image.as_deref(), Some("https://art/square"));
        assert!(entry.grid_image.is_none());
        app.backend.shutdown();
    }

    #[test]
    fn grid_cards_use_smaller_art_than_page_headers() {
        // A 44-point row skips the compressed 64px rendition at 1x.
        let images = [64, 128, 300, 640]
            .map(|width| crate::api::models::Image {
                url: width.to_string(),
                width: Some(width),
                height: Some(width),
            })
            .to_vec();
        let playlist = Playlist {
            images: images.clone(),
            ..Default::default()
        };
        let mut entry = playlist_entry(&playlist, 0, "", false, 0);
        assert!(entry.image.is_none() && entry.grid_image.is_none() && entry.subtitle.is_empty());
        let mut app = app("grid-art");
        app.library.playlists = Loadable::Loaded(vec![playlist.clone()]);
        app.settings.sidebar_grid = true;
        entry.prepare_visible(&app);
        assert_eq!(entry.image.as_deref(), Some("128"));
        assert_eq!(entry.grid_image.as_deref(), Some("300"));
        assert!(
            EntryArt::of(&app)
                .urls(|target| pick_image(&images[..1], target))
                .1
                .is_none()
        );
        assert_eq!(pick_image(&images, 64), Some("64"));
        app.settings.sidebar_grid = false;
        let mut row = playlist_entry(&playlist, 0, "", false, 0);
        row.prepare_visible(&app);
        assert!(row.grid_image.is_none() && row.grid_subtitle.is_empty());
        assert_eq!(row.image, entry.image);
        assert_eq!(pick_image(&images, 640), Some("640"));
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_adds_columns_as_the_sidebar_grows() {
        let narrow = grid_layout(230.0);
        let medium = grid_layout(360.0);
        let wide = grid_layout(500.0);
        assert_eq!(narrow.columns, 2);
        assert_eq!(medium.columns, 3);
        assert_eq!(wide.columns, 4);
        for (width, layout) in [(230.0, narrow), (360.0, medium), (500.0, wide)] {
            let filled = layout.card_width * layout.columns as f32;
            assert!((filled - width).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn grid_pin_and_play_controls_keep_opposite_corners() {
        let cover = Rect::from_min_size(pos2(10.0, 20.0), Vec2::splat(GRID_MIN_CARD_WIDTH));
        let pin = grid_pin_rect(cover);
        let play = grid_play_rect(cover);
        assert!(pin.center().x < cover.center().x && pin.center().y < cover.center().y);
        assert!(play.center().x > cover.center().x && play.center().y > cover.center().y);
        assert!(!pin.intersects(play));
    }

    #[test]
    fn grid_drop_positions_follow_visual_row_order() {
        let layout = grid_layout(360.0);
        let origin = pos2(20.0, 40.0);
        assert_eq!(grid_reorder_slot(pos2(21.0, 41.0), origin, layout, 8), 0);
        assert_eq!(
            grid_reorder_slot(
                pos2(origin.x + layout.card_width, origin.y + 1.0),
                origin,
                layout,
                8,
            ),
            1
        );
        assert_eq!(
            grid_reorder_slot(
                pos2(origin.x + 1.0, origin.y + layout.row_height + 1.0),
                origin,
                layout,
                8,
            ),
            3
        );
    }

    #[test]
    fn recent_playlist_prefix_tracks_reorders_filters_and_pins() {
        let ctx = egui::Context::default();
        let mut app = app("prefix");
        app.library.playlists = Loadable::Loaded(
            (0..40)
                .map(|i| Playlist {
                    name: format!("Mix {i}"),
                    uri: uri(&i.to_string()),
                    ..Default::default()
                })
                .collect(),
        );
        app.recent_contexts = vec![uri("37"), uri("1")];
        let check = |app: &App, needle: &str| {
            let mut rows = Vec::new();
            let sort = LibrarySort::RecentlyPlayed;
            let prefix = all_library_rows(app, sort, needle, &mut rows);
            assert!(prefix.len > 0);
            let held = cached_indices(&ctx, app, sort, &rows, prefix);
            assert_eq!(held.as_ref(), &sorted_indices(app, sort, &rows));
            held
        };
        let first = check(&app, "");
        assert!(std::sync::Arc::ptr_eq(&first, &check(&app, "")));
        app.library.playlists.get_mut().unwrap().swap(1, 37);
        assert_ne!(first, check(&app, ""));
        app.settings.pinned_contexts = vec![uri("3")];
        check(&app, "mix");
        app.recent_contexts.reverse();
        check(&app, "mix");
        app.backend.shutdown();
    }

    #[test]
    fn library_order_reuses_only_matching_inputs() {
        use std::sync::Arc;
        let mut app = app("sort-memo");
        let ctx = egui::Context::default();
        let mut entries = rows(&app);
        let first = cached_indices(
            &ctx,
            &app,
            LibrarySort::Name,
            &entries,
            PlaylistPrefix::default(),
        );
        let next = cached_indices(
            &ctx,
            &app,
            LibrarySort::Name,
            &entries,
            PlaylistPrefix::default(),
        );
        assert!(Arc::ptr_eq(&first, &next));
        entries[0].name = "000".to_owned();
        let changed = cached_indices(
            &ctx,
            &app,
            LibrarySort::Name,
            &entries,
            PlaylistPrefix::default(),
        );
        assert!(!Arc::ptr_eq(&first, &changed));
        assert_eq!(changed[0], 0);
        app.settings.pinned_contexts = vec![uri("c")];
        let pinned = cached_indices(
            &ctx,
            &app,
            LibrarySort::Name,
            &entries,
            PlaylistPrefix::default(),
        );
        assert_eq!(pinned[0], 2);
        for sort in [
            LibrarySort::Local,
            LibrarySort::RecentlyAdded,
            LibrarySort::RecentlyPlayed,
            LibrarySort::Spotify,
            LibrarySort::Library,
        ] {
            let order = cached_indices(&ctx, &app, sort, &entries, PlaylistPrefix::default());
            assert_eq!(order.as_ref(), &sorted_indices(&app, sort, &entries));
            entries.reverse();
            let reversed = cached_indices(&ctx, &app, sort, &entries, PlaylistPrefix::default());
            assert_eq!(reversed.as_ref(), &sorted_indices(&app, sort, &entries));
        }
        app.backend.shutdown();
    }

    #[test]
    fn name_and_recent_sorts_keep_pins_and_do_not_rewrite_library_data() {
        let mut app = app("sorts");
        let mut entries = rows(&app);
        order_entries(
            &app,
            Filter::Playlists,
            LibrarySort::RecentlyPlayed,
            &mut entries,
        );
        assert_eq!(ids(&entries), ["d", "a", "b", "c"]);
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert_eq!(ids(&entries), ["b", "c", "d", "a"]);
        app.settings.pinned_contexts = vec![uri("a")];
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert_eq!(ids(&entries), ["a", "b", "c", "d"]);
        assert_eq!(ids(&rows(&app)), ["a", "b", "c", "d"]);
        app.backend.shutdown();
    }

    /// Duplicate saved keys keep their first rank, while rows absent from
    /// the saved order keep their relative positions without changing source data.
    #[test]
    fn ranked_sorts_keep_first_duplicate_and_stable_order_for_missing_entries() {
        use crate::player::RootlistEntry;

        let mut app = app("ranked-sorts");
        app.settings.liked_songs_pinned = false;
        app.settings.pinned_contexts.clear();
        app.recent_contexts = ["c", "a", "c"].map(uri).to_vec();
        app.settings.sidebar_order = ["c", "a", "c"].map(uri).to_vec();
        app.rootlist = ["c", "a", "c"]
            .map(|id| RootlistEntry::Playlist(uri(id)))
            .to_vec();

        for (sort, expected) in [
            (LibrarySort::RecentlyPlayed, ["c", "a", "b", "d"]),
            (LibrarySort::Local, ["b", "d", "c", "a"]),
            (LibrarySort::Spotify, ["c", "a", "b", "d"]),
        ] {
            let mut entries = rows(&app);
            order_entries(&app, Filter::Playlists, sort, &mut entries);
            assert_eq!(ids(&entries), expected, "{sort:?}");
        }

        app.settings.pinned_contexts = ["c", "a", "c"].map(uri).to_vec();
        let mut entries = rows(&app);
        order_entries(&app, Filter::Playlists, LibrarySort::Library, &mut entries);
        assert_eq!(ids(&entries), ["c", "a", "b", "d"]);
        assert_eq!(ids(&rows(&app)), ["a", "b", "c", "d"]);
        app.backend.shutdown();
    }

    #[test]
    fn switching_sort_and_filtered_drag_preserve_the_full_local_arrangement() {
        let mut app = app("saved");
        app.settings.sidebar_order = ["c", "a", "b", "d"].map(uri).to_vec();
        let saved = app.settings.sidebar_order.clone();
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        assert_eq!(full_playlist_order(&app), ["b", "c", "d", "a"].map(uri));
        assert_eq!(app.settings.sidebar_order, saved);
        app.rootlist = vec![crate::player::RootlistEntry::Playlist(uri("d"))];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        assert_eq!(
            full_playlist_order(&app),
            saved,
            "a late rootlist cannot replace the chosen local order"
        );
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        let filtered: Vec<_> = rows(&app)
            .into_iter()
            .filter(|row| row.uri == uri("c") || row.uri == uri("a"))
            .rev()
            .collect();
        drop_playlist_row(&mut app, &filtered, 0, 0, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.sidebar_order, ["b", "a", "c", "d"].map(uri));
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        drop_playlist_row(&mut app, &filtered, 0, 0, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.sidebar_order, ["b", "a", "c", "d"].map(uri));
        assert_eq!(
            selected_sort(&app, Filter::Playlists),
            LibrarySort::Local,
            "recreating a saved arrangement still leaves the automatic sort"
        );
        app.backend.shutdown();
    }

    #[test]
    fn spotify_order_keeps_nested_folders_and_pins_visible_when_collapsed() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folders");
        app.rootlist = vec![
            FolderStart {
                id: "outer".into(),
                name: "Outer".into(),
            },
            Playlist(uri("a")),
            FolderStart {
                id: "inner".into(),
                name: "Inner".into(),
            },
            Playlist(uri("b")),
            Playlist(uri("c")),
            FolderEnd,
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("b")),
        ];
        app.collapsed_folders = vec!["inner".into()];
        app.settings.pinned_contexts = vec![uri("b")];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert_eq!(
            entries
                .iter()
                .map(|row| (row.row_name(&app), row.depth))
                .collect::<Vec<_>>(),
            [
                ("Alpha", 0),
                ("Outer", 0),
                ("Zebra", 1),
                ("Inner", 1),
                ("Beta", 0)
            ]
        );
        app.collapsed_folders.clear();
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert_eq!(
            entries
                .iter()
                .map(|row| (row.row_name(&app), row.depth))
                .collect::<Vec<_>>(),
            [
                ("Alpha", 0),
                ("Outer", 0),
                ("Zebra", 1),
                ("Inner", 1),
                ("alpha", 2),
                ("Beta", 0)
            ]
        );
        app.backend.shutdown();
    }

    /// Name keeps playlists in their folders, as Spotify does: each folder's
    /// rows follow it in name order, folders sort among their siblings by
    /// name, and a pin still comes out of its folder to the top (#651).
    #[test]
    fn name_order_sorts_within_each_folder() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("name-folders");
        app.settings.liked_songs_pinned = false;
        app.settings.pinned_contexts.clear();
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        app.rootlist = vec![
            FolderStart {
                id: "outer".into(),
                name: "Outer".into(),
            },
            Playlist(uri("a")),
            FolderStart {
                id: "inner".into(),
                name: "Inner".into(),
            },
            Playlist(uri("c")),
            Playlist(uri("b")),
            FolderEnd,
            FolderEnd,
            Playlist(uri("d")),
        ];
        let rows = |app: &App| {
            projected(app, "")
                .iter()
                .map(|row| (row.name.clone(), row.depth))
                .collect::<Vec<_>>()
        };
        let expected = |rows: &[(&str, usize)]| {
            rows.iter()
                .map(|(name, depth)| (name.to_string(), *depth))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rows(&app),
            expected(&[
                ("Beta", 0),
                ("Liked Songs", 0),
                ("Outer", 0),
                ("Inner", 1),
                ("Alpha", 2),
                ("alpha", 2),
                ("Zebra", 1),
            ])
        );
        app.settings.pinned_contexts = vec![uri("b")];
        assert_eq!(
            rows(&app),
            expected(&[
                ("Alpha", 0),
                ("Beta", 0),
                ("Liked Songs", 0),
                ("Outer", 0),
                ("Inner", 1),
                ("alpha", 2),
                ("Zebra", 1),
            ])
        );
        // A search still lists matching playlists flat.
        assert!(projected(&app, "a").iter().all(|row| row.depth == 0));
        app.backend.shutdown();
    }

    #[test]
    fn permute_places_each_entry_at_its_rank() {
        let mut items = ['a', 'b', 'c', 'd', 'e'];
        permute(&mut items, &[3, 0, 4, 1, 2]);
        assert_eq!(items, ['d', 'a', 'e', 'b', 'c']);
    }

    #[test]
    fn dragging_before_a_collapsed_folder_and_unpinning_keep_the_drop_position() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folder-drop");
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            Playlist(uri("b")),
            Playlist(uri("c")),
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("a")),
        ];
        app.collapsed_folders = vec!["folder".into()];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        drop_playlist_row(&mut app, &entries, 0, 0, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.sidebar_order, ["a", "b", "c", "d"].map(uri));
        app.settings.sidebar_order.clear();
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        app.settings.pinned_contexts = vec![uri("a")];
        let mut entries = rows(&app);
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        drop_playlist_row(&mut app, &entries, 1, 2, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.library_pins(), [LIKED_SONGS_KEY]);
        assert_eq!(app.settings.sidebar_order, ["b", "a", "c", "d"].map(uri));
        app.backend.shutdown();
    }

    #[test]
    fn folder_names_and_subtitles_follow_the_locale() {
        use crate::i18n::Locale;
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folder-locale");
        app.locale = Locale::German;
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: String::new(),
            },
            Playlist(uri("a")),
            Playlist(uri("b")),
            FolderEnd,
        ];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        assert_eq!(entries[0].name, "Ordner");
        assert_eq!(entries[0].subtitle, "Ordner • 2 Playlists");
        assert_eq!(entries[0].grid_subtitle, "2 Playlists");
        app.backend.shutdown();
    }

    #[test]
    fn added_sort_uses_actual_instants_and_keeps_missing_dates_last() {
        let mut app = app("dates");
        let mut entries = rows(&app);
        for (row, value) in entries.iter_mut().zip([
            Some("2026-09-09T09:00:00Z"),
            Some("2026-09-09T10:00:00+02:00"),
            None,
            Some("unknown"),
        ]) {
            row.added_at = saved_time(value);
        }
        entries.swap(0, 1);
        order_entries(
            &app,
            Filter::Albums,
            LibrarySort::RecentlyAdded,
            &mut entries,
        );
        assert_eq!(ids(&entries), ["a", "b", "c", "d"]);
        assert!(!LibrarySort::RecentlyAdded.supports(Filter::Playlists));
        assert!(!LibrarySort::RecentlyAdded.supports(Filter::Artists));
        assert!(LibrarySort::RecentlyAdded.supports(Filter::Podcasts));
        app.backend.shutdown();
    }

    #[test]
    fn preferences_round_trip_and_new_playlists_still_precede_saved_order() {
        let mut app = app("migration");
        app.settings = serde_json::from_str(
            r#"{"sidebar_order":["spotify:playlist:c","spotify:playlist:a","spotify:playlist:b"]}"#,
        )
        .unwrap();
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        assert_eq!(selected_sort(&app, Filter::Albums), LibrarySort::Library);
        assert_eq!(full_playlist_order(&app), ["d", "c", "a", "b"].map(uri));
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.settings
            .library_sort
            .insert(Filter::Albums, LibrarySort::RecentlyAdded);
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&app.settings).unwrap()).unwrap();
        assert_eq!(restored, app.settings);
        app.backend.shutdown();
    }

    #[test]
    fn dropping_at_the_end_of_the_pin_block_keeps_the_item_pinned() {
        let mut app = app("pin-boundary");
        app.settings.pinned_contexts = [uri("d"), uri("a")].to_vec();
        let mut entries = rows(&app);
        entries.push(liked_entry(&app));
        order_entries(
            &app,
            Filter::Playlists,
            selected_sort(&app, Filter::Playlists),
            &mut entries,
        );

        drop_playlist_row(&mut app, &entries, 3, 3, LIKED_SONGS_KEY);
        apply_actions(&mut app);

        assert_eq!(
            app.settings.library_pins(),
            [uri("d"), uri("a"), LIKED_SONGS_KEY.into()]
        );
        app.backend.shutdown();
    }

    #[test]
    fn liked_songs_moves_among_pins_and_retains_its_local_position() {
        let mut app = app("liked-position");
        app.settings.pinned_contexts = [uri("d"), uri("a")].to_vec();
        let ordered = |app: &App| {
            let mut entries = rows(app);
            entries.push(liked_entry(app));
            order_entries(
                app,
                Filter::Playlists,
                selected_sort(app, Filter::Playlists),
                &mut entries,
            );
            entries
        };
        let entries = ordered(&app);
        assert_eq!(entries[0].ordering_key(&app), LIKED_SONGS_KEY);
        drop_playlist_row(&mut app, &entries, 3, 2, LIKED_SONGS_KEY);
        assert_eq!(
            app.settings.library_pins()[0],
            LIKED_SONGS_KEY,
            "the view only emits an action"
        );
        apply_actions(&mut app);
        assert_eq!(
            app.settings.library_pins(),
            [uri("d"), LIKED_SONGS_KEY.into(), uri("a")]
        );
        assert!(app.settings.sidebar_order.is_empty());
        let entries = ordered(&app);
        drop_playlist_row(&mut app, &entries, 3, 4, LIKED_SONGS_KEY);
        apply_actions(&mut app);
        assert!(!app.settings.liked_songs_pinned);
        let saved = [uri("b"), LIKED_SONGS_KEY.into(), uri("c")];
        assert_eq!(full_playlist_order(&app), saved);
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        assert_eq!(
            full_playlist_order(&app),
            [uri("b"), uri("c"), LIKED_SONGS_KEY.into()]
        );
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        app.rootlist = vec![crate::player::RootlistEntry::Playlist(uri("c"))];
        app.user.as_mut().unwrap().id = "another-account".into();
        app.settings =
            serde_json::from_str(&serde_json::to_string(&app.settings).unwrap()).unwrap();
        assert_eq!(
            full_playlist_order(&app),
            saved,
            "restart and account/rootlist changes preserve the local placement"
        );
        let filtered: Vec<_> = ordered(&app)
            .into_iter()
            .filter(|entry| entry.uri == uri("c") || entry.uri == uri("b"))
            .collect();
        drop_playlist_row(&mut app, &filtered, 0, 0, &uri("c"));
        apply_actions(&mut app);
        assert_eq!(
            full_playlist_order(&app),
            [uri("c"), uri("b"), LIKED_SONGS_KEY.into()],
            "a hidden Liked Songs keeps its place in the full arrangement"
        );
        assert!(
            liked_entry(&app).uri.is_empty(),
            "the ordering key is never a Spotify URI"
        );
        app.backend.shutdown();
    }

    #[test]
    fn unpinned_liked_songs_follows_recent_play_and_spotify_order_without_entering_folders() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("liked-sorts");
        app.settings.liked_songs_pinned = false;
        app.recent_contexts = vec![
            uri("a"),
            format!("spotify:user:{}:collection", app.user_id().unwrap()),
            uri("c"),
        ];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::RecentlyPlayed);
        assert_eq!(
            full_playlist_order(&app),
            [
                uri("a"),
                LIKED_SONGS_KEY.into(),
                uri("c"),
                uri("b"),
                uri("d")
            ]
        );
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            Playlist(uri("c")),
            FolderEnd,
            Playlist(uri("a")),
        ];
        app.collapsed_folders = vec!["folder".into()];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        let mut entries = vec![liked_entry(&app)];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert!(entries.last().unwrap().liked);
        assert_eq!(entries.last().unwrap().depth, 0);
        drop_playlist_row(&mut app, &entries, 0, 0, LIKED_SONGS_KEY);
        apply_actions(&mut app);
        assert_eq!(
            full_playlist_order(&app),
            [
                LIKED_SONGS_KEY.into(),
                uri("c"),
                uri("a"),
                uri("b"),
                uri("d")
            ]
        );
        let mut entries = rows(&app);
        entries.push(liked_entry(&app));
        let end = entries.len();
        drop_playlist_row(&mut app, &entries, 0, end, LIKED_SONGS_KEY);
        apply_actions(&mut app);
        assert_eq!(full_playlist_order(&app).last().unwrap(), LIKED_SONGS_KEY);
        app.backend.shutdown();
    }
}
