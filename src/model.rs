//! UI state, loaded data, and pending actions.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use crate::api::models::*;

/// One table row: the playable, when it was added, who added it.
pub type TableItem = (PlayableItem, Option<String>, Option<String>);

#[derive(Clone)]
pub struct TableCache {
    pub sort: Option<TableSort>,
    pub needle: String,
    pub items_revision: u64,
    pub user_names_revision: u64,
    /// Which scan of the local files folder decided the playable rows.
    pub local_files: usize,
    /// The play counts a plays sort ordered by, from `plays_order`, so it
    /// redoes itself as counts arrive or change.
    pub plays_order: u64,
    pub visible: Arc<[usize]>,
    pub view_uris: Option<Arc<[String]>>,
    pub plays_shown_rows: bool,
    /// One-based playback positions in `view_uris`, by item index: a finite table's
    /// rows are server slots, not view rows. Unplayable and filtered-out
    /// items have no position. This keeps one machine word per slot.
    pub view_positions: Arc<[Option<std::num::NonZeroUsize>]>,
}

/// Cached track-table rows for one page.
///
/// Lives on the app, not in egui temp data, so it dies with page eviction,
/// sign-out, and `reset_data`. A generation token stops a recreated page
/// from reusing a stale copy that still has the old revision number.
pub struct TableRowsCache {
    pub generation: u64,
    pub items_revision: u64,
    pub user_names_revision: u64,
    pub items: Arc<Vec<TableItem>>,
    /// Playlist rows retain their server slots, including gaps for unavailable items.
    pub playlist_positions: Option<Arc<Vec<usize>>>,
    /// Source rows scanned before unavailable items or other artists are excluded.
    pub source_len: usize,
    /// None when even one source row lacks a known duration.
    pub duration_ms: Option<u64>,
    /// Derived indices and playback URIs share the lifetime of the rows.
    pub view: Option<Arc<TableCache>>,
    pub loose_uris: Option<Arc<[String]>>,
    pub playlist_has_dates: bool,
    pub playlist_owner: Option<(Option<String>, String)>,
    /// Set only when the next revision extends this cached playlist prefix.
    pub playlist_append_revision: Option<u64>,
}

fn uri_list_bytes(uris: &[String]) -> usize {
    std::mem::size_of_val(uris) + uris.iter().map(String::capacity).sum::<usize>()
}

impl TableRowsCache {
    /// Estimate the heap reachable from this cache. Shared tracks and episodes
    /// are counted for every row so this also covers eviction of the source page.
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.view.as_ref().map_or(0, |view| {
                std::mem::size_of::<TableCache>()
                    + view.needle.capacity()
                    + std::mem::size_of_val(view.visible.as_ref())
                    + std::mem::size_of_val(view.view_positions.as_ref())
                    + view.view_uris.as_deref().map_or(0, uri_list_bytes)
            })
            + self.loose_uris.as_deref().map_or(0, uri_list_bytes)
            + self.items.capacity() * std::mem::size_of::<TableItem>()
            + self.playlist_positions.as_ref().map_or(0, |positions| {
                positions.capacity() * std::mem::size_of::<usize>()
            })
            + self.playlist_owner.as_ref().map_or(0, |(id, name)| {
                id.as_ref().map_or(0, String::len) + name.len()
            })
            + self
                .items
                .iter()
                .map(|(item, added, by)| {
                    playable_retained_bytes(item)
                        + added.as_ref().map(String::len).unwrap_or(0)
                        + by.as_ref().map(String::len).unwrap_or(0)
                })
                .sum::<usize>()
    }
}

fn playable_retained_bytes(item: &PlayableItem) -> usize {
    match item {
        PlayableItem::Track(track) => track_retained_bytes(track),
        PlayableItem::Episode(episode) => episode_retained_bytes(episode),
    }
}

fn artist_ref_retained_bytes(artist: &ArtistRef) -> usize {
    artist.name.len()
        + artist.id.as_ref().map(String::len).unwrap_or(0)
        + artist.uri.as_ref().map(String::len).unwrap_or(0)
}

fn image_retained_bytes(images: &[Image]) -> usize {
    images.iter().map(|image| image.url.len()).sum()
}

fn album_retained_bytes(album: &Album) -> usize {
    album.id.len()
        + album.name.len()
        + album.uri.len()
        + album.album_type.as_ref().map(String::len).unwrap_or(0)
        + album.release_date.as_ref().map(String::len).unwrap_or(0)
        + image_retained_bytes(&album.images)
        + album
            .artists
            .iter()
            .map(artist_ref_retained_bytes)
            .sum::<usize>()
}

fn track_retained_bytes(track: &Track) -> usize {
    std::mem::size_of::<Track>()
        + track.name.len()
        + track.uri.len()
        + track.id.as_ref().map(String::len).unwrap_or(0)
        + track
            .artists
            .iter()
            .map(artist_ref_retained_bytes)
            .sum::<usize>()
        + track.album.as_ref().map(album_retained_bytes).unwrap_or(0)
}

fn episode_retained_bytes(episode: &Episode) -> usize {
    std::mem::size_of::<Episode>()
        + episode.id.len()
        + episode.name.len()
        + episode.uri.len()
        + episode.description.len()
        + image_retained_bytes(&episode.images)
}

/// A full grid backed by the same data as its Home shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HomeSection {
    MadeForYou,
    TopMixes,
    Recent,
    TopArtists,
}

/// Every screen the central panel can show.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    HomeSection(HomeSection),
    TopSongs,
    /// The songs of the latest releases from followed artists.
    NewReleases,
    Search,
    LikedSongs,
    /// A local view over saved tracks, keyed by the credited artist's ID.
    LikedByArtist(String),
    Albums,
    Artists,
    Podcasts,
    Episodes,
    Playlist(String),
    Album(String),
    Artist(String),
    User(String),
    Show(String),
    /// Spotify's radio seeded by a song, playlist, album, or artist, by the
    /// seed's URI.
    Radio(String),
    Queue,
    Settings,
}

impl Page {
    pub fn is_liked(&self) -> bool {
        matches!(self, Self::LikedSongs | Self::LikedByArtist(_))
    }

    pub fn encode(&self) -> String {
        match self {
            Page::Home => "home".into(),
            Page::HomeSection(section) => match section {
                HomeSection::MadeForYou => "home:made-for-you",
                HomeSection::TopMixes => "home:top-mixes",
                HomeSection::Recent => "home:recent",
                HomeSection::TopArtists => "home:top-artists",
            }
            .into(),
            Page::TopSongs => "top-songs".into(),
            Page::NewReleases => "new-releases".into(),
            Page::Search => "search".into(),
            Page::LikedSongs => "liked".into(),
            Page::LikedByArtist(id) => format!("liked-artist:{id}"),
            Page::Albums => "albums".into(),
            Page::Artists => "artists".into(),
            Page::Podcasts => "podcasts".into(),
            Page::Episodes => "episodes".into(),
            Page::Playlist(id) => format!("playlist:{id}"),
            Page::Album(id) => format!("album:{id}"),
            Page::Artist(id) => format!("artist:{id}"),
            Page::User(id) => format!("user:{id}"),
            Page::Show(id) => format!("show:{id}"),
            Page::Radio(seed) => format!("radio:{seed}"),
            Page::Queue => "queue".into(),
            Page::Settings => "settings".into(),
        }
    }

    pub fn decode(text: &str) -> Option<Self> {
        Some(match text {
            "home" => Page::Home,
            "home:made-for-you" => Page::HomeSection(HomeSection::MadeForYou),
            "home:top-mixes" => Page::HomeSection(HomeSection::TopMixes),
            "home:recent" => Page::HomeSection(HomeSection::Recent),
            "home:top-artists" => Page::HomeSection(HomeSection::TopArtists),
            "top-songs" => Page::TopSongs,
            "new-releases" => Page::NewReleases,
            "search" => Page::Search,
            "liked" => Page::LikedSongs,
            "albums" => Page::Albums,
            "artists" => Page::Artists,
            "podcasts" => Page::Podcasts,
            "episodes" => Page::Episodes,
            "queue" => Page::Queue,
            "settings" => Page::Settings,
            other => {
                let (kind, id) = other.split_once(':')?;
                match kind {
                    "playlist" => Page::Playlist(id.into()),
                    "album" => Page::Album(id.into()),
                    "artist" => Page::Artist(id.into()),
                    "liked-artist" if crate::link::is_id(id) => Page::LikedByArtist(id.into()),
                    "user" if crate::link::user_id(id) => Page::User(id.into()),
                    "show" => Page::Show(id.into()),
                    "radio" if crate::util::station_uri(id).is_some() => Page::Radio(id.into()),
                    _ => return None,
                }
            }
        })
    }

    /// Opens whatever a Spotify URI points at.
    pub fn from_uri(uri: &str) -> Option<Self> {
        let mut parts = uri.split(':');
        let _ = parts.next()?;
        let kind = parts.next()?;
        let id = parts.next()?.to_string();
        Some(match kind {
            "playlist" => Page::Playlist(id),
            "album" => Page::Album(id),
            "artist" => Page::Artist(id),
            "user" if parts.next().is_none() && crate::link::user_id(&id) => Page::User(id),
            "show" => Page::Show(id),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum QueueTab {
    #[default]
    Queue,
    Recents,
}

impl QueueTab {
    pub fn encode(self) -> &'static str {
        match self {
            Self::Queue => "queue",
            Self::Recents => "recents",
        }
    }

    pub fn decode(text: &str) -> Option<Self> {
        match text {
            "queue" => Some(Self::Queue),
            "recents" => Some(Self::Recents),
            // Backward compatibility with the old tab name.
            "recently_played" => Some(Self::Recents),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Loadable<T> {
    #[default]
    NotLoaded,
    Loading,
    Loaded(T),
    Failed(String),
}

impl<T> Loadable<T> {
    pub fn get(&self) -> Option<&T> {
        match self {
            Loadable::Loaded(value) => Some(value),
            _ => None,
        }
    }

    pub fn get_mut(&mut self) -> Option<&mut T> {
        match self {
            Loadable::Loaded(value) => Some(value),
            _ => None,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Loadable::Loading)
    }

    pub fn needs_load(&self) -> bool {
        matches!(self, Loadable::NotLoaded | Loadable::Failed(_))
    }

    pub fn from_result<E: std::fmt::Display>(result: Result<T, E>) -> Self {
        match result {
            Ok(value) => Loadable::Loaded(value),
            Err(error) => Loadable::Failed(error.to_string()),
        }
    }

    /// Keeps an already loaded value when a refresh fails.
    pub fn refresh<E: std::fmt::Display>(&mut self, result: Result<T, E>) {
        if result.is_ok() || self.get().is_none() {
            *self = Self::from_result(result);
        }
    }
}

/// An offset-paginated list that loads on demand as the user scrolls.
#[derive(Clone, Debug)]
pub struct PagedList<T> {
    pub items: Vec<T>,
    /// Spotify offset of the first item. Nonzero for a directly opened page.
    pub base_offset: u32,
    pub windows: std::collections::BTreeMap<u32, Vec<T>>,
    pub window_request: Option<u32>,
    pub total: Option<u32>,
    pub next_offset: Option<u32>,
    pub loading: bool,
    pub error: Option<String>,
    pub loaded_once: bool,
    pub revision: u64,
}

impl<T> Default for PagedList<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            base_offset: 0,
            windows: Default::default(),
            window_request: None,
            total: None,
            next_offset: Some(0),
            loading: false,
            error: None,
            loaded_once: false,
            revision: 0,
        }
    }
}

impl<T> PagedList<T> {
    /// Select a cached window, or reserve a direct request for the visible row.
    /// Adjacent windows merge on arrival, so a viewport can cross page edges.
    pub fn window_at(&mut self, position: u32, size: u32) -> Option<u32> {
        if self.loading
            || self.error.is_some()
            || size == 0
            || self.total.is_none_or(|total| position >= total)
            || (self.base_offset..self.base_offset.saturating_add(self.items.len() as u32))
                .contains(&position)
        {
            return None;
        }
        let cached = self
            .windows
            .range(..=position)
            .next_back()
            .filter(|(start, items)| position < start.saturating_add(items.len() as u32))
            .map(|(start, _)| *start);
        if let Some(start) = cached {
            self.save_window();
            self.items = self.windows.remove(&start).unwrap();
            self.base_offset = start;
            self.loaded_once = true;
            self.join_windows();
            self.revision = self.revision.wrapping_add(1);
            return None;
        }
        let offset = position / size * size;
        let end = self.base_offset.saturating_add(self.items.len() as u32);
        // Adjacent reads extend the visible window; only a distant jump swaps it.
        if offset > end || offset.saturating_add(size) < self.base_offset {
            self.save_window();
            self.base_offset = offset;
            self.loaded_once = false;
            self.next_offset = Some(offset);
            self.revision = self.revision.wrapping_add(1);
        }
        self.window_request = Some(offset);
        self.loading = true;
        Some(offset)
    }

    fn save_window(&mut self) {
        if !self.items.is_empty() {
            self.windows
                .insert(self.base_offset, std::mem::take(&mut self.items));
        }
    }

    /// Edits or refreshes invalidate other windows' server positions.
    pub fn clear_windows(&mut self) {
        self.windows.clear();
        self.window_request = None;
    }

    fn join_windows(&mut self) {
        // The incoming page wins overlaps; retain cached rows on either side.
        loop {
            let end = self.base_offset.saturating_add(self.items.len() as u32);
            let adjacent = self
                .windows
                .iter()
                .find(|(start, items)| {
                    **start <= end && start.saturating_add(items.len() as u32) >= self.base_offset
                })
                .map(|(start, _)| *start);
            let Some(start) = adjacent else {
                break;
            };
            let mut other = self.windows.remove(&start).unwrap();
            let other_end = start.saturating_add(other.len() as u32);
            if start < self.base_offset {
                let tail = if other_end > end {
                    other.split_off((end - start) as usize)
                } else {
                    Vec::new()
                };
                other.truncate((self.base_offset - start) as usize);
                other.append(&mut self.items);
                other.extend(tail);
                self.items = other;
                self.base_offset = start;
            } else if other_end > end {
                self.items
                    .extend(other.into_iter().skip((end - start) as usize));
            }
        }
        self.next_offset = Some(self.base_offset.saturating_add(self.items.len() as u32))
            .filter(|end| self.total.is_some_and(|total| *end < total));
    }

    pub fn reset(&mut self) {
        *self = Self {
            revision: self.revision.wrapping_add(1),
            ..Default::default()
        };
    }

    pub fn can_load_more(&self) -> bool {
        !self.loading && (self.window_request.is_some() || self.next_offset.is_some())
    }

    pub fn is_complete(&self) -> bool {
        self.loaded_once && self.base_offset == 0 && self.next_offset.is_none()
    }

    pub fn absorb(&mut self, offset: u32, page: Page_<T>) {
        let window = self.window_request.take().is_some();
        let next_offset = page.next_offset();
        if window {
            if self.total.is_some_and(|total| total != page.total) {
                self.clear_windows();
                self.items.clear();
            } else {
                self.save_window();
            }
            self.base_offset = offset;
            self.items = page.items;
        } else {
            if offset == 0 {
                self.clear_windows();
                self.items.clear();
                self.base_offset = 0;
            } else if !self.loaded_once {
                self.items.clear();
                self.base_offset = offset;
            }
            let relative = offset.saturating_sub(self.base_offset) as usize;
            if relative < self.items.len() {
                self.items.truncate(relative);
            }
            self.items.extend(page.items);
        }
        self.total = Some(page.total);
        self.next_offset = next_offset;
        if window || !self.windows.is_empty() {
            self.join_windows();
        }
        self.loading = false;
        self.error = None;
        self.loaded_once = true;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn retain<F>(&mut self, f: F)
    where
        F: FnMut(&T) -> bool,
    {
        self.items.retain(f);
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn reorder(&mut self, from: usize, to: usize) {
        if from < self.items.len() && to <= self.items.len() {
            let item = self.items.remove(from);
            let insert_at = if to > from { to - 1 } else { to };
            self.items.insert(insert_at.min(self.items.len()), item);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Adopt a disk prefix without replacing a distant viewport or its request.
    pub fn adopt_cached_prefix(&mut self, items: Vec<T>, total: u32, next_offset: Option<u32>) {
        if self.base_offset == 0 && self.window_request.is_none() {
            self.restore_cached(items, total, next_offset);
        } else {
            if self.base_offset == 0 {
                self.items = items;
                self.next_offset = next_offset;
                self.loaded_once = true;
            } else {
                self.windows.insert(0, items);
            }
            self.total = Some(total);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn restore_cached(&mut self, items: Vec<T>, total: u32, next_offset: Option<u32>) {
        self.clear_windows();
        self.items = items;
        self.base_offset = 0;
        self.total = Some(total);
        self.next_offset = next_offset;
        self.loading = false;
        self.loaded_once = true;
        self.error = None;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn fail(&mut self, error: String) {
        self.loading = false;
        self.error = Some(error);
        self.loaded_once = true;
    }

    pub fn reset_at(&mut self, offset: u32) {
        self.reset();
        self.base_offset = offset;
        self.next_offset = Some(offset);
    }
}

type Page_<T> = crate::api::models::Page<T>;

/// Selected track-table rows for batch actions.
///
/// Selection belongs to one page and clears when sorting, filtering, or paging
/// changes the row order.
#[derive(Clone, Debug, Default)]
pub struct RowSelection {
    pub rows: std::collections::BTreeSet<usize>,
    /// Row used as the anchor for shift-click ranges.
    pub anchor: Option<usize>,
}

/// Selection behavior for a row click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowPick {
    /// Select only this row.
    Only,
    /// Toggle this row.
    Toggle,
    /// Everything from the anchor to here.
    Range,
}

/// A cursor-paginated list (followed artists).
#[derive(Clone, Debug)]
pub struct CursorList<T> {
    pub items: Vec<T>,
    pub after: Option<String>,
    pub loading: bool,
    pub error: Option<String>,
    pub loaded_once: bool,
    pub complete: bool,
}

impl<T> Default for CursorList<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            after: None,
            loading: false,
            error: None,
            loaded_once: false,
            complete: false,
        }
    }
}

impl<T> CursorList<T> {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn can_load_more(&self) -> bool {
        !self.loading && !self.complete
    }
}

#[derive(Default)]
pub struct Library {
    pub playlists: Loadable<Vec<Playlist>>,
    pub playlists_next: Option<u32>,
    /// Which load of the playlists the pages on their way belong to. Every
    /// load from the top takes a new one, so a page asked for by an earlier
    /// load is not taken into the new list, even at the same offset.
    pub playlists_generation: u64,
    /// The later playlist page on its way, so a second answer for a page
    /// already taken adds nothing.
    pub playlists_asked: Option<u32>,
    /// When the load on its way began, or `None` when none is.
    pub playlists_loading_since: Option<Instant>,
    /// The pages of a reload while the previous list stays shown. The new
    /// list replaces it whole once its last page arrives, so the sidebar
    /// never shrinks to the first page and grows back.
    pub playlists_incoming: Option<Vec<Playlist>>,
    /// Playlists created or removed here, held over loads that may not
    /// show the change yet.
    pub playlists_edits: Vec<PlaylistEdit>,
    /// When a load that Spotify turned away is asked for again.
    pub playlists_retry_at: Option<Instant>,
    /// The list shown is whole: every page of one load, or a restored
    /// cache. Only a whole list is saved for the next start.
    pub playlists_whole: bool,
    /// The latest load was asked for with the playback session up. Before
    /// it, a personal app answers alone and leaves out Spotify's own
    /// playlists, so the list is read again once the session comes (#1500).
    pub playlists_over_session: bool,
    pub liked: PagedList<SavedTrack>,
    /// Nonempty filters for Liked Songs and artist subsets in navigation history.
    pub liked_filters: HashMap<Page, String>,
    pub albums: PagedList<SavedAlbum>,
    pub artists: CursorList<Artist>,
    pub shows: PagedList<SavedShow>,
    pub episodes: PagedList<SavedEpisode>,
    pub filter: String,
}

/// A playlist created or removed here, shown that way whatever a load that
/// began before Spotify confirmed it says.
#[derive(Clone, Debug)]
pub struct PlaylistEdit {
    pub uri: String,
    /// The playlist to list, or `None` when it was removed.
    pub added: Option<Playlist>,
    /// The first load that can tell of the change: one asked for after
    /// Spotify confirmed it. `None` while it is unconfirmed.
    pub settled_by: Option<u64>,
}

/// Time range for top tracks affinity rankings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TopPeriod {
    #[default]
    ShortTerm,
    MediumTerm,
    LongTerm,
}

impl TopPeriod {
    pub const ALL: [TopPeriod; 3] = [Self::ShortTerm, Self::MediumTerm, Self::LongTerm];

    pub fn as_spotify(self) -> &'static str {
        match self {
            Self::ShortTerm => "short_term",
            Self::MediumTerm => "medium_term",
            Self::LongTerm => "long_term",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::ShortTerm => 0,
            Self::MediumTerm => 1,
            Self::LongTerm => 2,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::MediumTerm,
            2 => Self::LongTerm,
            _ => Self::ShortTerm,
        }
    }

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            Self::ShortTerm => gettext(locale, "Last 4 weeks"),
            Self::MediumTerm => gettext(locale, "Last 6 months"),
            Self::LongTerm => gettext(locale, "Past year"),
        }
    }

    pub fn subtitle(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            Self::ShortTerm => gettext(
                locale,
                "Calculated from your listening over approximately the last 4 weeks.",
            ),
            Self::MediumTerm => gettext(
                locale,
                "Calculated from your listening over approximately the last 6 months.",
            ),
            Self::LongTerm => gettext(
                locale,
                "Calculated from several years of listening history.",
            ),
        }
    }
}

#[derive(Default)]
pub struct HomeData {
    pub recently_played: Loadable<Vec<PlayHistory>>,
    pub top_artists: Loadable<Vec<Artist>>,
    /// Active period selected for top songs.
    pub top_period: TopPeriod,
    /// Whether the user has chosen a period during this session, preventing
    /// late cache restoration from overriding their selection.
    pub top_period_selected: bool,
    /// The 20-track preview shown on Home for the active period.
    pub top_tracks: Loadable<Vec<Track>>,
    /// Cached 20-track previews for each period.
    pub top_tracks_by_period: [Loadable<Vec<Track>>; 3],
    /// Generations for each period's Home top tracks requests.
    pub top_tracks_generations: [u64; 3],
    /// The separately loaded, complete ranking shown by the Top Songs page for the active period.
    pub top_songs: Loadable<Vec<Track>>,
    /// Cached complete rankings for each period.
    pub top_songs_by_period: [Loadable<Vec<Track>>; 3],
    pub top_songs_loading: bool,
    pub top_songs_complete: bool,
    pub top_songs_by_period_loading: [bool; 3],
    pub top_songs_by_period_complete: [bool; 3],
    pub recommendations: Loadable<Vec<Track>>,
    pub made_for_you: Loadable<Vec<Playlist>>,
    /// Whether the displayed cards came from the personalized session route.
    pub made_for_you_personalized: bool,
    /// Independent request serial: playback readiness can supersede a fallback.
    pub made_for_you_generation: u64,
    /// One outstanding shelf answer counts toward the Home refresh.
    pub made_for_you_loading: bool,
    /// Whether playback was ready when the current shelf request began.
    pub made_for_you_session_requested: bool,
    pub top_mixes: Loadable<Vec<Playlist>>,
    /// The latest releases from followed artists, newest first.
    pub new_releases: Loadable<Vec<Album>>,
    pub new_releases_generation: u64,
    /// One outstanding New releases answer counts toward the Home refresh.
    pub new_releases_loading: bool,
    /// The songs of `new_releases`, for the New releases page, and the
    /// releases they were read for.
    pub new_release_tracks: Loadable<Vec<Track>>,
    pub new_release_tracks_for: Vec<String>,
    pub new_release_tracks_generation: u64,
    /// Only accepted rows can change the table cache key during a refresh.
    pub new_release_tracks_revision: u64,
    pub new_release_tracks_error: Option<String>,
    pub refresh_release_tracks: bool,
    /// Saved podcasts with their newest episodes, in library order, for the
    /// podcast shelf. A refresh replaces them only once it answers.
    pub podcasts: Vec<(Show, Vec<Episode>)>,
    /// The Home generation whose podcast episodes were last asked for.
    pub podcasts_generation: u64,
    pub generation: u64,
    pub top_songs_generation: u64,
    pub top_songs_generations: [u64; 3],
    pub requested: bool,
    pub loaded_at: Option<Instant>,
    /// Answers the current refresh still waits for.
    pub awaiting: usize,
    /// An answer of the current refresh failed, so the shelves may show
    /// older, cached rows: the network coming back reads them again.
    pub refresh_failed: bool,
    /// Spotify answered for the podcasts, or there are none to ask about,
    /// so a late cache does not bring back what it showed before.
    pub podcasts_answered: bool,
}

/// What the top bar's spinner says the app is waiting for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundActivity {
    /// The playlist list or Home is being read again behind what it shows.
    Library,
    /// A check for a newer release.
    Updates,
    /// Any other request to Spotify.
    Spotify,
}

/// What Home last showed for one account, shown at the next start while
/// Home is read again.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HomeSnapshot {
    /// `None` for a shelf Spotify had not answered for, so it loads again
    /// at the next start instead of showing as empty.
    pub recently_played: Option<Vec<PlayHistory>>,
    pub top_artists: Option<Vec<Artist>>,
    /// Last 4 weeks top tracks preview (retained for backward compatibility).
    pub top_tracks: Option<Vec<Track>>,
    /// Last 6 months top tracks preview.
    pub top_tracks_medium: Option<Vec<Track>>,
    /// Past year top tracks preview.
    pub top_tracks_long: Option<Vec<Track>>,
    /// Active period selected for top songs.
    pub top_period: TopPeriod,
    /// The ordered shelf and its origin, retained across restarts.
    pub made_for_you: Option<Vec<Playlist>>,
    pub made_for_you_personalized: bool,
    pub top_mixes: Option<Vec<Playlist>>,
    pub new_releases: Option<Vec<Album>>,
    /// Legacy search shelves, read for compatibility with older cache files.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub discover: std::collections::BTreeMap<String, Vec<Playlist>>,
    pub podcasts: Vec<(Show, Vec<Episode>)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchFilter {
    #[default]
    All,
    Songs,
    Artists,
    Albums,
    Playlists,
    Podcasts,
    Episodes,
    Profiles,
}

impl SearchFilter {
    pub const ALL: [SearchFilter; 8] = [
        Self::All,
        Self::Songs,
        Self::Artists,
        Self::Albums,
        Self::Playlists,
        Self::Profiles,
        Self::Podcasts,
        Self::Episodes,
    ];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::{gettext, pgettext};
        match self {
            Self::All => pgettext(locale, "filter", "All"),
            Self::Songs => gettext(locale, "Songs"),
            Self::Artists => gettext(locale, "Artists"),
            Self::Albums => gettext(locale, "Albums"),
            Self::Playlists => gettext(locale, "Playlists"),
            Self::Podcasts => gettext(locale, "Podcasts"),
            Self::Episodes => gettext(locale, "Episodes"),
            Self::Profiles => gettext(locale, "Profiles"),
        }
    }

    /// The kind of result the filter shows, as the search request's `type`
    /// names it. All shows a few of each, and loads no more.
    pub fn kind(self) -> Option<&'static str> {
        match self {
            Self::All | Self::Profiles => None,
            Self::Songs => Some("track"),
            Self::Artists => Some("artist"),
            Self::Albums => Some("album"),
            Self::Playlists => Some("playlist"),
            Self::Podcasts => Some("show"),
            Self::Episodes => Some("episode"),
        }
    }
}

pub(crate) struct ProfileMatch {
    pub show_id: bool,
    pub id: String,
    pub name: String,
    pub image: Option<String>,
}

#[derive(Default)]
pub struct SearchState {
    pub(crate) profiles: Option<(u64, Arc<[ProfileMatch]>)>,
    pub query: String,
    pub committed: String,
    pub serial: u64,
    /// Drawing a frame borrows a snapshot. Only incoming pages change the catalogue.
    pub results: Loadable<Arc<SearchResults>>,
    pub results_serial: u64,
    pub catalogue_pending: bool,
    pub playlists_pending: bool,
    /// The kind and offset of a further page of results being loaded.
    pub more: Option<(&'static str, u32)>,
    /// Failed continuations stop automatic paging only for their own category.
    pub failed_pages: Vec<String>,
    pub error: Option<String>,
    pub filter: SearchFilter,
    pub typed_at: Option<Instant>,
    /// Counts runs of typing in the search field. A run ends when the field
    /// is emptied, its selected text is typed over, or the query is
    /// submitted.
    pub edit_run: u64,
    /// The run the committed query came from, and whether it is still being
    /// typed. None for a recent search or a link.
    pub committed_run: Option<(u64, bool)>,
    /// The Recent searches entry a run recorded. A pause while typing commits
    /// a prefix; the next query of the same run replaces it.
    pub typed_entry: Option<(u64, String)>,
    pub focus_requested: bool,
}

#[derive(Default)]
pub struct PlaylistPage {
    pub generation: u64,
    /// Generation that produced the rows, which may lag during refresh.
    pub items_generation: u64,
    pub playlist: Loadable<Playlist>,
    pub items: PagedList<PlaylistItem>,
    pub filter: String,
    /// Contributor IDs from loaded pages and a sample of the final page.
    pub contributors: std::collections::BTreeSet<String>,
    /// Whether contributors were sampled from the final page.
    pub tail_checked: bool,
    /// Whether this generation's disk cache read has finished.
    pub cache_checked: bool,
    /// The generation whose disk cache read was asked for. Pages are made
    /// sure of on every frame, so one read per generation keeps a page whose
    /// songs never arrive from reading the disk, and logging, each frame.
    pub cache_requested: Option<u64>,
    /// The Spotify offset through which this snapshot is saved on disk.
    pub cache_saved_through: Option<u32>,
    pub cache_saved_total: Option<u32>,
    /// Number of rows in that checkpoint. Spotify offsets may skip positions.
    pub cache_saved_rows: usize,
    /// Identifies an in-flight checkpoint across generation resets until it completes.
    /// One checkpoint at a time lets failed appends be retried safely.
    pub cache_write_pending: Option<PlaylistCachePending>,
    /// False when existing rows may have changed since the saved checkpoint.
    pub cache_append_valid: bool,
    /// End of the prefix restored for this generation. An initial response
    /// below it is stale and must not replace the longer cached prefix.
    pub cache_restored_through: Option<u32>,
    /// Items read from disk, waiting for the live snapshot to confirm.
    pub pending_cache: Option<PlaylistCache>,
    /// Songs added here that may sit beyond the loaded prefix. They are known
    /// members immediately, even before Spotify's next read catches up.
    pub local_additions: std::collections::BTreeSet<String>,
    /// Snapshot returned by the latest successful write. A lagging metadata
    /// read must not replace it with the snapshot from before that write.
    pub optimistic_snapshot: Option<String>,
    /// Writes still awaiting a result. Keep their optimistic rows in memory
    /// even when navigation moves beyond the usual page-cache limit.
    pub pending_writes: usize,
    /// A manual refresh waiting for pending writes and their snapshot to be
    /// confirmed before requesting replacement rows.
    pub refresh_after_write: bool,
    /// Number of metadata reads made while Spotify still reported the
    /// pre-write snapshot.
    pub snapshot_rechecks: u8,
    /// When to read the metadata again while Spotify still reports the
    /// pre-write snapshot.
    pub snapshot_recheck_at: Option<Instant>,
}

/// A contiguous playlist prefix on disk, valid for exactly one snapshot.
#[derive(Clone, Debug)]
pub struct PlaylistCache {
    pub snapshot: String,
    pub items: Vec<PlaylistItem>,
    pub total: u32,
    pub next_offset: Option<u32>,
    /// The on-disk prefix can accept new blocks without a full rewrite.
    pub appendable: bool,
}

pub struct PlaylistCachePending {
    pub generation: u64,
    pub snapshot: String,
    pub through: u32,
    pub rows: usize,
    pub total: u32,
    pub replacing: bool,
}

#[derive(Default)]
pub struct AlbumPage {
    pub generation: u64,
    pub album: Loadable<Album>,
    pub prerelease: Option<crate::prerelease::Prerelease>,
    pub tracks: PagedList<Track>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiscographyFilter {
    #[default]
    All,
    Albums,
    Singles,
    Compilations,
    AppearsOn,
}

impl DiscographyFilter {
    pub const ALL: [DiscographyFilter; 5] = [
        Self::All,
        Self::Albums,
        Self::Singles,
        Self::Compilations,
        Self::AppearsOn,
    ];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::{gettext, pgettext};
        match self {
            Self::All => pgettext(locale, "filter", "All"),
            Self::Albums => gettext(locale, "Albums"),
            Self::Singles => gettext(locale, "Singles & EPs"),
            Self::Compilations => gettext(locale, "Compilations"),
            Self::AppearsOn => gettext(locale, "Appears On"),
        }
    }

    pub fn groups(self) -> &'static str {
        match self {
            Self::All => "album,single,compilation",
            Self::Albums => "album",
            Self::Singles => "single",
            Self::Compilations => "compilation",
            Self::AppearsOn => "appears_on",
        }
    }
}

/// Keep popular rows and their playback order together for the lifetime of
/// an artist response. Drawing another frame only borrows them.
#[derive(Debug, PartialEq)]
pub struct ArtistTopTracks {
    pub items: Box<[PlayableItem]>,
    pub context: RowContext,
}

impl From<Vec<Track>> for ArtistTopTracks {
    fn from(tracks: Vec<Track>) -> Self {
        let uris = tracks.iter().map(|track| track.uri.clone()).collect();
        Self {
            items: tracks.into_iter().map(PlayableItem::from).collect(),
            context: RowContext::Uris(uris),
        }
    }
}

pub struct ProfileConnections {
    /// Only reads interrupted by startup or a lost network can retry automatically.
    pub retry_after_connect: bool,
    pub kind: crate::session_reads::ConnectionKind,
    pub generation: u64,
    pub rows: Loadable<Vec<crate::session_reads::ProfileConnection>>,
    pub filter: ProfileFilter,
}

/// Connectivity and the transport result can arrive in either order.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ProfileRecovery {
    #[default]
    Idle,
    /// The request failed before we observed a network outage.
    WaitForDisconnect,
    /// A disconnect has been observed. Wait for a failed read and a visible page.
    Interrupted,
}

#[derive(Default)]
pub struct ProfilePage {
    pub connections: Option<ProfileConnections>,
    pub owner: String,
    pub generation: u64,
    pub playlists: PagedList<Playlist>,
    /// Retry an inconclusive first read once when the session connects.
    pub awaiting_session: bool,
    pub recovery: ProfileRecovery,
    /// Keep a failed read's library preview visible while retrying. Never
    /// retain a second copy of the account's playlists.
    pub retrying_unavailable: bool,
    pub filter: ProfileFilter,
    /// Only a count explicitly scoped to public playlists belongs in the header.
    pub public_total: Option<u32>,
    pub followers: Option<u64>,
    pub following: Option<u64>,
    /// The overview reached its row limit without a trustworthy total.
    pub shelf_capped: bool,
    /// Refresh the prefix the listener already opened, including filtered cards.
    pub loaded_shelf_limit: Option<u32>,
    /// A filtered library response has more pages but no visible rows yet.
    /// The first visible page replaces the old list, even at a nonzero offset.
    pub replacing_after_hidden: bool,
    /// Next larger prefix to request. None means to use catalog paging.
    pub next_shelf_limit: Option<u32>,
    /// The public shelf and the paged catalog have independent orderings.
    pub catalog_started: bool,
    /// Bound the search through duplicates to three pages per explicit click.
    pub empty_pages_left: u8,
}

impl ProfilePage {
    /// Larger public prefixes use the session. Once those run out, the
    /// catalog can only list our library or use a connected shared grant.
    pub fn can_expand(&self, catalog_available: bool) -> bool {
        (self.next_shelf_limit.is_some() || catalog_available)
            && !self.catalog_started
            && self.playlists.next_offset.is_none()
            && !self.playlists.loading
            && self.public_total.map_or(self.shelf_capped, |total| {
                total as usize > self.playlists.items.len()
            })
    }

    pub fn requested_shelf(&self) -> Option<u32> {
        if self.catalog_started {
            self.next_shelf_limit
        } else {
            Some(
                self.loaded_shelf_limit
                    .unwrap_or(crate::session_reads::PUBLIC_SHELF_LIMIT),
            )
        }
    }

    pub fn finish_shelf(&mut self, grew: bool) {
        let limit = self.requested_shelf().unwrap_or_default();
        if grew {
            self.loaded_shelf_limit = Some(limit);
        }
        let max = crate::session_reads::MAX_PUBLIC_SHELF;
        self.next_shelf_limit = (grew && limit > 0 && limit < max).then(|| (limit * 2).min(max));
        self.catalog_started = false;
    }

    pub fn is_continuation(&self) -> bool {
        self.catalog_started || self.playlists.next_offset.is_some_and(|offset| offset > 0)
    }

    /// Keep the shelf order. Server offsets refer to unfiltered catalog rows,
    /// never to the shorter list of cards visible on the profile.
    pub fn append_catalog(&mut self, page: Page_<Playlist>) -> bool {
        let list = &mut self.playlists;
        let next = page.next_offset();
        let before = list.items.len();
        let known: std::collections::HashSet<_> =
            list.items.iter().map(|p| p.id.as_str()).collect();
        let additions: Vec<_> = page
            .items
            .into_iter()
            .filter(|item| !known.contains(item.id.as_str()))
            .collect();
        list.items.extend(additions);
        list.revision = list.revision.wrapping_add(1);
        list.loading = false;
        list.error = None;
        if self
            .public_total
            .is_some_and(|n| (n as usize) < list.items.len())
        {
            // A stale overview must never show more loaded cards than the total.
            self.public_total = None;
        }
        list.total = self.public_total;
        // An older public total must not cut off a newer continuation.
        list.next_offset = next;
        before == list.items.len() && self.advance_past_hidden()
    }

    /// The server may page through private, followed or duplicate rows.
    /// Share a single automatic request budget from the first page onward.
    pub fn advance_past_hidden(&mut self) -> bool {
        if self.playlists.next_offset.is_some() && self.empty_pages_left > 0 {
            self.empty_pages_left -= 1;
            return true;
        }
        false
    }
}

/// Drop the query and matched rows with the profile that owns them.
#[derive(Default)]
pub struct ProfileFilter {
    pub query: String,
    cached: Option<(u64, String, Arc<[usize]>)>,
}

impl ProfileFilter {
    pub fn matches(&mut self, list: &PagedList<Playlist>) -> Option<Arc<[usize]>> {
        self.match_names(list.revision, list.items.iter().map(|p| p.name.as_str()))
    }

    pub fn match_names<'a>(
        &mut self,
        version: u64,
        names: impl Iterator<Item = &'a str>,
    ) -> Option<Arc<[usize]>> {
        let query = self.query.trim();
        if query.is_empty() {
            self.cached = None;
            return None;
        }
        if let Some((revision, previous, rows)) = &self.cached
            && *revision == version
            && query == previous
        {
            return Some(Arc::clone(rows));
        }
        let needle = query.to_lowercase();
        let rows: Arc<[usize]> = names
            .enumerate()
            .filter_map(|(i, p)| p.to_lowercase().contains(&needle).then_some(i))
            .collect();
        self.cached = Some((version, query.to_owned(), Arc::clone(&rows)));
        Some(rows)
    }
}

pub struct ArtistCatalogRead {
    pub generation: u64,
    pub playback_session: u64,
}

#[derive(Default)]
pub struct ArtistPage {
    pub artist: Loadable<Artist>,
    pub header_generation: u64,
    pub header_retry_at: Option<Instant>,
    pub header_retried: bool,
    pub top_tracks: Loadable<ArtistTopTracks>,
    /// The pending or failed read can be retried once the session is ready.
    pub top_tracks_without_session: bool,
    /// Identity of the current request, allocated outside the page.
    pub top_tracks_generation: u64,
    pub albums: HashMap<String, PagedList<Album>>,
    /// Each filter can finish independently, even after switching tabs.
    pub catalog_reads: HashMap<&'static str, ArtistCatalogRead>,
    pub related: Loadable<Vec<Artist>>,
    pub filter: DiscographyFilter,
    pub show_all_top: bool,
    pub view: crate::artist_view::ArtistView,
}

/// A radio page: the songs Spotify mixed for its seed, which are the songs
/// its Play button plays.
#[derive(Default)]
pub struct RadioPage {
    pub songs: Loadable<Vec<Track>>,
    /// The name and artwork known when the page opened, kept should the
    /// seed's own details be let go while the page stays.
    pub name: Option<String>,
    pub images: Vec<crate::api::models::Image>,
    /// Identifies the request whose answer may fill `songs`.
    pub generation: u64,
    /// A new mix is on its way; the songs shown stay until it arrives.
    pub refreshing: bool,
}

#[derive(Default)]
pub struct ShowPage {
    pub generation: u64,
    pub pending_offset: Option<u32>,
    pub show: Loadable<Show>,
    pub episodes: PagedList<Episode>,
}

/// A table's sort, chosen by clicking a column heading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TableSort {
    pub column: SortColumn,
    pub ascending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SortColumn {
    Title,
    /// Artist or podcast name. Available from the playlist menu.
    Artist,
    Album,
    Added,
    Duration,
    AddedBy,
    /// Spotify's play count, where the list shows one.
    Plays,
    /// The list's own order, for playing it reversed from the # heading.
    Index,
}

/// Playback and action context for a track row.
#[derive(Clone, Debug, PartialEq)]
pub enum RowContext {
    /// A Spotify context (playlist, album) that can be played from an offset.
    Context {
        uri: String,
        /// The playlist id when the user owns it, enabling removal.
        editable_playlist: Option<(String, Option<String>)>,
    },
    /// A loose list of tracks, played as a queue of URIs.
    Uris(Arc<[String]>),
    /// A Next up row. Playing it consumes that row and all rows before it.
    Queue,
    /// A sorted or filtered context view that plays the displayed rows.
    View {
        uris: Arc<[String]>,
        context_uri: String,
        /// The playlist id when the user can edit it, enabling removal.
        /// Screen positions no longer match server positions, so moves
        /// stay disabled; removal is URI-based and safe.
        editable_playlist: Option<(String, Option<String>)>,
    },
}

impl RowContext {
    pub fn source_uri(&self) -> Option<&str> {
        match self {
            Self::Context { uri, .. } => Some(uri),
            Self::View { context_uri, .. } => Some(context_uri),
            Self::Queue | Self::Uris(_) => None,
        }
    }
}

/// Track data held during a drag.
#[derive(Clone, Debug)]
pub struct DragTrack {
    pub title: String,
    /// Cover art for the drag preview.
    pub image: Option<String>,
    /// Full row data, so dropping can update an open playlist immediately.
    /// A picked table row carries the whole selection in table order.
    pub items: Vec<PlayableItem>,
    /// Source playlist ID and row index for moves within an editable playlist.
    pub from: Option<(String, u32)>,
    /// The editable playlist the rows were dragged from, however many there
    /// are. Several rows have no `from`, and dropping them back into their
    /// own playlist must not add copies of them (#669).
    pub source_playlist: Option<String>,
}

/// Where the playing songs come from, as the queue's header names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayingFrom {
    pub name: String,
    /// The page that opens on click, when there is one.
    pub page: Option<Page>,
}

/// Sidebar entry held during a drag.
#[derive(Clone, Debug)]
pub struct DragEntry {
    pub uri: String,
    pub title: String,
    pub image: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Dialog {
    PlaylistDescription(Arc<str>),
    /// A page's header cover, enlarged. Clicking anywhere or Esc closes it.
    CoverArt {
        /// The largest artwork Spotify has.
        url: String,
        /// The header's own artwork, already loaded, shown until `url` is.
        shown: Option<String>,
        title: String,
    },
    CreatePlaylist {
        name: String,
        public: bool,
        add_uris: Arc<Vec<String>>,
    },
    EditPlaylist {
        cover: crate::playlist_cover::Draft,
        id: String,
        name: String,
        description: String,
        /// `None` while nothing has said whether the playlist is public;
        /// left untouched on save unless the switch is used.
        public: Option<bool>,
    },
    ConfirmDeletePlaylist {
        id: String,
        name: String,
        owned: bool,
    },
    ConfirmPlaylistDuplicates {
        playlist_id: String,
        playlist_name: String,
        items: Vec<PlayableItem>,
        position: Option<u32>,
        duplicate_uris: Vec<String>,
    },
    Shortcuts,
    /// The signed-in account is not Premium, so nothing will play.
    PremiumNeeded,
    /// Introduce personal Spotify apps to eligible listeners once.
    PersonalAppIntro,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub created: Instant,
}

impl Toast {
    pub(crate) const LIFETIME: std::time::Duration = std::time::Duration::from_millis(3200);

    /// Wake only at the next fade while the notification is fully opaque.
    pub(crate) fn animation(age: std::time::Duration) -> (f32, std::time::Duration) {
        use std::time::Duration;
        const IN: Duration = Duration::from_millis(150);
        const OUT: Duration = Duration::from_millis(2800);
        const FRAME: Duration = Duration::from_millis(16);
        if age < IN {
            (age.as_secs_f32() / IN.as_secs_f32(), FRAME.min(IN - age))
        } else if age < OUT {
            (1.0, OUT - age)
        } else {
            let left = Self::LIFETIME.saturating_sub(age);
            (
                left.as_secs_f32() / (Self::LIFETIME - OUT).as_secs_f32(),
                FRAME.min(left),
            )
        }
    }
}

/// Actions emitted while drawing and applied afterward to avoid borrow conflicts.
#[derive(Clone, Debug)]
pub enum Action {
    Open(Page),
    /// Resolve a playlist card that provides only the owner's display name.
    OpenPlaylistOwner(String),
    ProfileConnections(Option<crate::session_reads::ConnectionKind>),
    /// Opens the radio of a song shown in a list, after caching the row's
    /// song so the page has its name and cover (#644).
    OpenSongRadio {
        uri: String,
        track: Box<Track>,
    },
    /// Extracts a page's tint while its library row is hovered.
    PrepareTint(String),
    OpenUri(String),
    /// A Spotify link from outside the app: its page opens and the window
    /// comes forward, once the account is signed in.
    OpenLink(String),
    /// Dismiss only the link delivery visible when the user clicked.
    DismissLoginLink(u64),
    Back,
    Forward,
    PlayContext {
        uri: String,
        offset_uri: Option<String>,
        offset_index: Option<u32>,
    },
    /// Search one kind of thing and play the best match, as
    /// `spotifast play-search` asks. Queued like the other play actions so
    /// it takes precedence in the order it was asked for.
    PlaySearch {
        kind: String,
        query: String,
    },
    /// The match a play-search found, played only if nothing has taken
    /// precedence since: a newer play queued in the same frame as the
    /// answer must still win.
    PlaySearchMatch {
        uri: String,
        serial: u64,
    },
    /// Play one episode, from `resume_ms` when the row, card or button
    /// that asked showed it as started.
    PlayEpisode {
        uri: String,
        resume_ms: Option<u32>,
    },
    PlayUris {
        uris: Vec<String>,
        index: u32,
    },
    PlayFromRow {
        context: RowContext,
        uri: String,
        index: u32,
    },
    ShufflePlay(String),
    TogglePlay,
    Next,
    Previous,
    Seek(u32),
    SeekTrack {
        uri: String,
        at: u32,
        target: crate::app::Target,
    },
    PreviewTrack(String),
    LoadTrackCredits(String),
    ToggleLocalOutputOnly,
    SeekBy(i64),
    SetVolume(u8),
    /// Preview volume locally during a drag; send it to Spotify on release.
    PreviewVolume(u8),
    VolumeBy(i8),
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
    SetShuffle(bool),
    SetRepeat(crate::player::RepeatMode),
    AddToQueue {
        uri: String,
        label: String,
    },
    ToggleSaved(String),
    /// Queue several songs in order and show one notification.
    QueueMany {
        songs: Vec<(String, String)>,
    },
    /// Put songs first in the manual queue, in order, only on this computer.
    PlayNext {
        items: Vec<PlayableItem>,
    },
    /// Move a row within the manually queued "Playing next" section, from a
    /// drag dropped back on the queue. Only applied while the local player
    /// is the active target; see [`crate::app::App::queue_locally_reorderable`].
    MoveInQueue {
        from: usize,
        to: usize,
    },
    /// Insert dragged songs into "Playing next" at a position, instead of
    /// always appending like `QueueMany`. Falls back to appending when the
    /// local player is not the active target.
    InsertInQueue {
        items: Vec<PlayableItem>,
        position: usize,
    },
    /// Take rows out of the manually queued "Playing next" section, each
    /// named by its index in the queue and the song it holds there. Only
    /// applied while the local player is the active target; see
    /// [`crate::app::App::queue_locally_reorderable`].
    RemoveFromQueue {
        rows: Vec<(usize, String)>,
    },
    /// Set saved state for several songs explicitly.
    SetSavedMany {
        uris: Vec<String>,
        saved: bool,
    },
    AddToPlaylist {
        playlist_id: String,
        playlist_name: String,
        items: Vec<PlayableItem>,
    },
    /// Copy dragged songs into an open playlist at an absolute position.
    InsertInPlaylist {
        playlist_id: String,
        position: u32,
        items: Vec<PlayableItem>,
    },
    ConfirmAddToPlaylist {
        playlist_id: String,
        playlist_name: String,
        items: Vec<PlayableItem>,
        position: Option<u32>,
    },
    /// Done in the heart's checklist, for all its playlists at once: `item`
    /// goes into each of `add` (id and name) and out of each of `remove`.
    /// Playlists that may hold it already ask in turn, one after another.
    UpdatePlaylists {
        item: Box<PlayableItem>,
        add: Vec<(String, String)>,
        remove: Vec<String>,
    },
    RemoveFromPlaylist {
        playlist_id: String,
        uris: Vec<String>,
        /// The picked rows' server positions, one for each of `uris`, when
        /// the view knows them; empty otherwise. With them, a song the list
        /// holds more than once loses only the picked copies.
        positions: Vec<u32>,
    },
    MoveInPlaylist {
        playlist_id: String,
        from: u32,
        to: u32,
    },
    ShowDialog(Dialog),
    CloseDialog,
    CreatePlaylist {
        name: String,
        public: bool,
        add_uris: Vec<String>,
    },
    ChoosePlaylistCover(String),
    UploadPlaylistCover(String),
    UpdatePlaylist {
        id: String,
        name: String,
        description: String,
        public: Option<bool>,
    },
    DeletePlaylist(String),
    Transfer(String),
    /// Send the account to a receiver found on the local network.
    ActivateReceiver(Box<crate::zeroconf::Receiver>),
    RefreshDevices,
    /// List this computer's audio outputs for the device picker.
    ListOutputDevices,
    /// Start Spotifast when the person logs in, this way, or not at all.
    SetStartWithComputer(Option<fastframe_autostart::Start>),
    /// Play through this output, by name; `None` is the system default.
    SetAudioDevice(Option<String>),
    /// Empty Next up of its queued songs, keeping the context's own.
    ClearQueue,
    /// Save the current and upcoming queue as a playlist.
    SaveQueueAsPlaylist,
    /// Save a radio page's songs to a new playlist, by the seed's URI.
    SaveRadio(String),
    /// Hide a song in one of Spotify's playlists, or show it again (#779).
    SetHiddenInPlaylist {
        playlist_uri: String,
        track_uri: String,
        hidden: bool,
    },
    RefreshQueue,
    CopyLink(String),
    /// Copy plain text, such as a song title or its artists.
    CopyText(String),
    /// Copy picked songs' links, one per line, and remember the songs so a
    /// paste of the same links can show their rows at once.
    CopySongs(Vec<PlayableItem>),
    /// Append the Spotify song links in pasted text to an editable playlist.
    PasteSongs {
        playlist_id: String,
        text: String,
    },
    /// Open a web page in the browser.
    OpenUrl(String),
    /// Read page metadata after drawing, with the existing per-URI retry guard.
    RequestPlayCounts(String),
    SetPrereleaseSaved {
        uri: String,
        saved: bool,
    },
    OpenInSpotify(String),
    Search(String),
    /// The search field was emptied or its selection typed over, so the
    /// next query starts a new run of typing.
    EndSearchRun,
    ForgetSearch(String),
    SetSearchFilter(SearchFilter),
    SetTopPeriod(TopPeriod),
    FocusSearch,
    LoadMore(Page),
    LoadWindow {
        page: Page,
        position: u32,
    },
    RetryWindow(Page),
    LoadMoreRecents,
    ReloadRecents,
    SetQueueTab(QueueTab),
    RetryArtistHeader(String),
    RetryArtistTopTracks(String),
    LoadMoreArtistAlbums(String),
    SetDiscographyFilter {
        artist_id: String,
        filter: DiscographyFilter,
    },
    ToggleShowAllTop(String),
    Reload(Page),
    SignIn(String),
    CancelSignIn,
    ForgetSignInAttempt,
    SignOut,
    /// Add, replace, or remove the optional personal Web API app.
    ConfigurePersonalWebApp,
    OpenPersonalAppSetup,
    /// The listener closed the "Spotify is being slow" banner.
    CloseSlowBanner,
    /// The listener closed the banner saying Spotify refused a song's
    /// audio key.
    CloseAudioKeyBanner,
    /// Opens the device picker, to play on a device that fetches its own
    /// audio. Unlike [`Action::ToggleDevicesPopup`] it never closes it.
    PlayOnAnotherDevice,
    ToggleSidebar,
    ToggleLibraryRail,
    ToggleNowPlayingPanel,
    ToggleQueuePanel,
    ToggleLyricsPanel,
    /// Show or hide what friends are listening to, in the right panel.
    ToggleFriendsPanel,
    SetLyricsFullscreen(bool),
    LyricsLineShown(Option<usize>),
    FollowLyrics,
    PauseLyricsFollow,
    RetryLyrics,
    ToggleDevicesPopup,
    /// Ask GitHub for the latest release and report the result to the user.
    CheckForUpdates,
    ShowUpdate,
    DownloadUpdate,
    InstallUpdate,
    SettingsChanged,
    SetTheme(crate::settings::ThemeChoice),
    /// Draw the interface in this language from the next frame on.
    SetLanguage(crate::settings::LanguageChoice),
    OpenThemesFolder,
    SetCustomTheme(String),
    /// Follow system shows this palette file (or Spotifast's own with
    /// `None`) while the system is in this appearance.
    SetPairTheme(fastframe_theme::Base, Option<String>),
    ReloadThemes,
    SetLibraryByYou(bool),
    SetLibrarySort {
        shelf: crate::settings::LibraryShelf,
        sort: crate::settings::LibrarySort,
    },
    SetLibraryGrid(bool),
    ToggleLibraryFolder(String),
    ArrangeLibrary {
        pinned: Vec<String>,
        /// A drag outside the pin block selects this local playlist order.
        playlist_order: Option<Vec<String>>,
    },
    SetSoloist(bool),
    RetrySoloist,
    StartSoloistSetup,
    EnableSoloist,
    LeaveSoloistSetup,
    FinishSoloistSetup,
    UseBuiltInPlayer,
    RestartEngine,
    /// Rebuild the HTTP client with the proxy in settings. Local playback
    /// restarts only when its HTTP proxy changed.
    ApplyProxy,
    ProxyEdited,
    EnablePlayback,
    ShowWindow,
    HideWindow,
    ClearArtCache,
    ClearAudioCache,
    /// Clear local play history.
    ClearPlayHistory,
    /// Open or close the Winamp window.
    ToggleWinampWindow,
    ToggleMiniPlayer,
    /// The pointer or a key on a view of a Windows Media Player skin.
    WmpInput {
        view: u32,
        input: crate::skin::wmp::runtime::Input,
        modifiers: crate::skin::wmp::runtime::Modifiers,
    },
    /// Select a skin, or the built-in skin for `None`.
    SetSkin(Option<String>),
    /// Install and select a skin file.
    InstallSkin(std::path::PathBuf),
    /// Screen pixels per skin pixel in the Winamp window.
    SetSkinScale(u8),
    ToggleWinampOnTop,
    SetWinampTaskbar(bool),
    /// Windows: draw Spotifast's own title bar instead of the standard one.
    SetCustomTitlebar(bool),
    OpenSkinsFolder,
    /// Pick the folder a playlist's local files play from.
    ChooseLocalFilesFolder,
    /// Stop playing local files.
    ForgetLocalFilesFolder,
    OpenLocalFilesFolder,
    /// Pick a different skin each time the mini player opens.
    SetRandomSkin(bool),
    /// Cycle bars, scope, and off.
    CycleVisualiser,
    /// A click on the player bar's empty space: spectrum, waveform, off.
    CyclePlayerBarVis,
    /// Set the visualizer mode directly.
    SetVisualiser(crate::settings::VisMode),
    /// Open or close the playlist window under the mini player.
    ToggleWinampPlaylist,
    /// The playlist window's height, in skin pixels.
    SetPlaylistHeight(u32),
    /// Open or close the equalizer window under the mini player.
    ToggleWinampEq,
    /// Switch the equalizer's effect on the sound on or off.
    ToggleEq,
    SetEqBand(usize, f32),
    SetEqPreamp(f32),
    /// One of Winamp's presets, by its place in the list.
    ApplyEqPreset(usize),
    /// A preset saved here, by name: its preamp and bands.
    ApplyUserEqPreset(String),
    /// Save the preamp and bands as a preset of this name, replacing one
    /// already saved under it.
    SaveEqPreset(String),
    /// Forget a saved preset, by name.
    DeleteEqPreset(String),
    /// The balance, -1 all left to 1 all right.
    SetBalance(f32),
    ToggleMono,
    /// Roll the playlist window up to its title bar, or down again.
    ToggleWinampPlaylistShade,
    /// Roll the equalizer window up to its title bar, or down again.
    ToggleWinampEqShade,
    /// Close the window the way its close button does: into the tray when
    /// that is on, out of the app otherwise.
    CloseWindow,
    /// Roll the main window up to its title bar, or down again.
    ToggleWinampShade,
    /// Open or close the MilkDrop window.
    ToggleWinampMilkdrop,
    /// Move the MilkDrop picture in the skinned window on or back a preset.
    MilkdropEffect(i32),
    /// Take the skinned MilkDrop window to full screen, in the plain window.
    MilkdropFullscreen,
    /// MilkDrop alone in the window, from full screen lyrics.
    EnterImmersive,
    /// Full screen lyrics back as they were.
    LeaveImmersive,
    /// Puts MilkDrop behind full screen lyrics, or the cover's art back.
    ToggleLyricsMilkdrop,
    /// The size of the picture in the skinned MilkDrop window, in points.
    SetMilkdropPanel(u32),
    /// How long each MilkDrop preset plays, in seconds.
    SetMilkdropSeconds(u32),
    SetMilkdropScale(u32),
    /// How many frames a second the MilkDrop window draws; 0 is uncapped.
    SetMilkdropFps(u32),
    OpenMilkdropFolder,
    /// Fetch one of projectM's preset packs into the folder, by its place
    /// in the list.
    DownloadMilkdropPack(usize),
    Quit,
}

#[cfg(test)]
mod finite_scroll_tests {
    use super::*;

    fn page(offset: u32, count: u32, total: u32) -> Page_<u32> {
        Page_ {
            items: (offset..offset + count).collect(),
            offset,
            limit: count,
            total,
            next: (offset + count < total).then(|| "next".into()),
        }
    }

    #[test]
    fn a_failed_backward_window_can_retry_from_the_end() {
        let mut list = PagedList::default();
        list.absorb(950, page(950, 50, 1000));
        assert_eq!(list.next_offset, None);
        assert_eq!(list.window_at(920, 50), Some(900));
        list.fail("Offline".into());
        assert!(list.can_load_more());
        assert_eq!(list.window_request, Some(900));
    }

    #[test]
    fn late_cache_preserves_an_adjacent_request_and_its_cached_tail() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 1000));
        list.window_at(60, 50);
        list.adopt_cached_prefix((0..500).collect(), 1000, Some(500));
        assert!(list.loading);
        list.absorb(50, page(50, 50, 1000));
        assert_eq!(list.items.len(), 500);
        assert_eq!(list.items[60], 60);
    }

    #[test]
    fn catalog_pages_keep_rows_when_nulls_shorten_a_page() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 49, 100));
        list.absorb(50, page(50, 50, 100));
        assert_eq!(list.base_offset, 0);
        assert_eq!(list.items.len(), 99);
        assert_eq!(list.items[0], 0);
    }

    #[test]
    fn distant_windows_keep_the_total_and_return_without_a_request() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 1000));
        assert_eq!(list.window_at(720, 50), Some(700));
        assert_eq!(list.total, Some(1000));
        list.absorb(700, page(700, 50, 1000));
        assert_eq!(list.items[20], 720);
        assert_eq!(list.window_at(10, 50), None);
        assert_eq!(list.base_offset, 0);
        assert_eq!(list.items[10], 10);
        assert_eq!(list.window_at(720, 50), None);
        assert_eq!(list.base_offset, 700);
    }

    #[test]
    fn adjacent_windows_join_in_both_directions() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 200));
        assert_eq!(list.window_at(55, 50), Some(50));
        list.absorb(50, page(50, 50, 200));
        assert_eq!(list.base_offset, 0);
        assert_eq!(list.items, (0..100).collect::<Vec<_>>());
        assert_eq!(list.window_at(155, 50), Some(150));
        list.absorb(150, page(150, 50, 200));
        assert!(!list.is_complete());
        assert_eq!(list.window_at(120, 50), Some(100));
        list.absorb(100, page(100, 50, 200));
        assert_eq!(list.items, (0..200).collect::<Vec<_>>());
        assert!(list.is_complete());
    }

    #[test]
    fn overlapping_initial_album_page_is_replaced_by_the_full_window() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 20, 200));
        assert_eq!(list.window_at(25, 50), Some(0));
        list.absorb(0, page(0, 50, 200));
        assert!(
            list.windows.is_empty(),
            "superseded prefix must not stay cached"
        );
    }

    #[test]
    fn filling_a_partial_window_keeps_existing_rows_visible() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 49, 1000));
        assert_eq!(list.window_at(49, 50), Some(0));
        assert_eq!(list.items, (0..49).collect::<Vec<_>>());
        list.absorb(0, page(0, 50, 1000));
        assert_eq!(list.items, (0..50).collect::<Vec<_>>());
    }

    #[test]
    fn overlapping_windows_keep_server_positions_after_an_edit() {
        let mut list = PagedList::default();
        list.absorb(701, page(701, 50, 1000));
        assert_eq!(list.window_at(700, 50), Some(700));
        assert_eq!(
            list.items[0], 701,
            "loaded songs stay visible during the request"
        );
        list.absorb(700, page(700, 50, 1000));
        assert_eq!(list.base_offset, 700);
        assert_eq!(list.items, (700..751).collect::<Vec<_>>());
    }

    #[test]
    fn failed_window_does_not_retry_every_frame() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 200));
        assert_eq!(list.window_at(150, 50), Some(150));
        assert_eq!(list.window_at(150, 50), None);
        list.fail("offline".into());
        assert_eq!(list.window_at(150, 50), None);
    }
}
