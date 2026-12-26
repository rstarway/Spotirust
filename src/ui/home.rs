//! The Home page.

use std::sync::Arc;

use egui::{CornerRadius, Rect, Vec2, pos2, vec2};

use crate::api::models::{
    Album, Artist, Episode, PlayHistory, PlayableItem, Playlist, Show, Track, pick_image,
};
use crate::app::App;
use crate::i18n::{gettext, pgettext};
use crate::model::{Action, HomeSection, Loadable, Page, RowContext, TopPeriod};
use crate::theme::{self, Icon};

use super::widgets::{self, ShelfHeading, TrackRow};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum HomeFilter {
    #[default]
    All,
    Music,
    Podcasts,
}

fn home_filter_id() -> egui::Id {
    egui::Id::unique("home-content-filter")
}

fn home_hover_art_id() -> egui::Id {
    egui::Id::unique("home-hover-tile-art")
}

/// Prefer the hovered cover, falling back to the first artwork in the grid.
pub fn tile_art_url(ctx: &egui::Context) -> Option<String> {
    ctx.data(|data| data.get_temp::<Option<String>>(home_hover_art_id()))
        .flatten()
}

pub(super) fn set_tile_art(ctx: &egui::Context, art: Option<String>) {
    if tile_art_url(ctx) != art {
        ctx.data_mut(|data| data.insert_temp(home_hover_art_id(), art));
        // The central panel sampled the previous tile before drawing Home.
        ctx.request_repaint();
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    if !app.network_reachable {
        set_tile_art(ui.ctx(), None);
        let space = ((ui.available_height() - 160.0) / 2.0).max(48.0);
        ui.add_space(space);
        ui.vertical_centered(|ui| {
            theme::icon(ui, Icon::WifiOff, 54.0, palette.dim);
            ui.add_space(16.0);
            theme::text(
                ui,
                gettext(app.locale, "You're offline"),
                theme::bold(28.0),
                palette.text,
            );
            ui.add_space(8.0);
            theme::text(
                ui,
                gettext(
                    app.locale,
                    "Spotifast will reconnect automatically when your connection returns.",
                ),
                theme::regular(14.0),
                palette.secondary,
            );
        });
        return;
    }

    let mut filter = ui
        .ctx()
        .data(|data| data.get_temp::<HomeFilter>(home_filter_id()))
        .unwrap_or_default();

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (value, label) in [
            (HomeFilter::All, pgettext(app.locale, "filter", "All")),
            (HomeFilter::Music, gettext(app.locale, "Music")),
            (HomeFilter::Podcasts, gettext(app.locale, "Podcasts")),
        ] {
            if theme::soft_button(ui, &palette, None, &label, filter == value).clicked() {
                filter = value;
            }
        }
    });
    ui.ctx()
        .data_mut(|data| data.insert_temp(home_filter_id(), filter));

    ui.add_space(14.0);
    if filter != HomeFilter::Podcasts {
        quick_access(app, ui);
        ui.add_space(20.0);
    } else {
        set_tile_art(ui.ctx(), None);
    }

    match filter {
        HomeFilter::All => {
            if app.settings.home.made_for_you.visible {
                shelf(app, ui, HomeSection::MadeForYou);
                shelf(app, ui, HomeSection::TopMixes);
            }
            new_releases(app, ui);
            shelf(app, ui, HomeSection::Recent);
            podcasts(app, ui);
            shelf(app, ui, HomeSection::TopArtists);
            top_tracks(app, ui);
            if app.settings.home.recommendations.visible {
                recommendations(app, ui);
            }
        }
        HomeFilter::Music => {
            if app.settings.home.made_for_you.visible {
                shelf(app, ui, HomeSection::MadeForYou);
                shelf(app, ui, HomeSection::TopMixes);
            }
            new_releases(app, ui);
            shelf(app, ui, HomeSection::Recent);
            shelf(app, ui, HomeSection::TopArtists);
            top_tracks(app, ui);
            if app.settings.home.recommendations.visible {
                recommendations(app, ui);
            }
        }
        HomeFilter::Podcasts => {
            // The Home shelf only includes recent or unfinished episodes.
            // Keep the full library and discovery reachable even when it is empty.
            ui.horizontal_wrapped(|ui| {
                if theme::pill_button(ui, &palette, &gettext(app.locale, "Search"), true).clicked()
                {
                    app.actions.push(Action::SetSearchFilter(
                        crate::model::SearchFilter::Podcasts,
                    ));
                    app.actions.push(Action::FocusSearch);
                }
                if theme::soft_button(ui, &palette, None, &gettext(app.locale, "Episodes"), false)
                    .clicked()
                {
                    app.actions.push(Action::Open(Page::Episodes));
                }
            });
            ui.add_space(12.0);
            podcasts(app, ui);
            super::library::show(app, ui, Page::Podcasts);
        }
    }
}

struct Tile {
    image: Option<String>,
    name: String,
    page: Page,
    uri: Option<String>,
    liked: bool,
    /// Index in the current history for a standalone track. Tiles only live
    /// through this draw pass. Copy the full track if its menu actually opens.
    song: Option<usize>,
}

/// Keep compact windows usable and use the larger two-row layout on wide Home pages.
fn tile_height(available: f32) -> f32 {
    if available >= widgets::WIDE_HOME_MIN {
        80.0
    } else if available >= 1000.0 {
        64.0
    } else {
        48.0
    }
}
/// How many quick-access tiles Home shows, as Spotify does.
const TILES: usize = 8;

/// What was played most recently, as Spotify's Home shows it: the playlists,
/// albums, artists and podcasts songs were played from, Liked Songs, and
/// songs played on their own, newest first (#942). Until Spotify's play
/// history arrives, or when it holds fewer, Liked Songs and the first
/// playlists in the Library fill the rest.
fn quick_access_tiles(app: &App, height: f32) -> Vec<Tile> {
    let tile_art = app.art_px(height);
    let collection = app
        .user
        .as_ref()
        .map(|user| crate::link::liked_songs_uri(&user.id));
    let liked_tile = || Tile {
        image: None,
        name: gettext(app.locale, "Liked Songs").into_owned(),
        page: Page::LikedSongs,
        uri: collection.clone(),
        liked: true,
        song: None,
    };
    let playlist_tile = |playlist: &Playlist| Tile {
        image: playlist.cover_image(tile_art).map(str::to_string),
        name: playlist.name.clone(),
        page: Page::Playlist(playlist.id.clone()),
        uri: Some(playlist.uri.clone()),
        liked: false,
        song: None,
    };
    let mut tiles = Vec::<Tile>::with_capacity(TILES);
    for (index, play) in app
        .home
        .recently_played
        .get()
        .into_iter()
        .flatten()
        .enumerate()
    {
        if tiles.len() == TILES {
            break;
        }
        let track = &play.track;
        let context = play.context.as_ref().map(|context| context.uri.as_str());
        let tile = match context.map(|uri| (uri, uri.rsplit(':').next().unwrap_or(""))) {
            Some((uri, _)) if uri.ends_with(":collection") => Some(liked_tile()),
            Some((uri, id)) if uri.starts_with("spotify:playlist:") => {
                app.known_playlist(id).map(playlist_tile)
            }
            Some((uri, id)) if uri.starts_with("spotify:album:") => app
                .known_album(id)
                .or(track.album.as_ref().filter(|album| album.id == id))
                .map(|album| Tile {
                    image: pick_image(&album.images, tile_art).map(str::to_string),
                    name: album.name.clone(),
                    page: Page::Album(album.id.clone()),
                    uri: Some(uri.to_string()),
                    liked: false,
                    song: None,
                }),
            Some((uri, id)) if uri.starts_with("spotify:artist:") => {
                app.known_artist(id).map(|artist| Tile {
                    image: pick_image(&artist.images, tile_art).map(str::to_string),
                    name: artist.name.clone(),
                    page: Page::Artist(artist.id.clone()),
                    uri: Some(uri.to_string()),
                    liked: false,
                    song: None,
                })
            }
            Some((uri, id)) if uri.starts_with("spotify:show:") => {
                app.known_show(id).map(|show| Tile {
                    image: pick_image(&show.images, tile_art).map(str::to_string),
                    name: show.name.clone(),
                    page: Page::Show(show.id.clone()),
                    uri: Some(uri.to_string()),
                    liked: false,
                    song: None,
                })
            }
            // A song played on its own, or from somewhere Home cannot name.
            _ => track
                .album
                .as_ref()
                .filter(|album| !album.id.is_empty())
                .map(|album| Tile {
                    image: track.image(tile_art).map(str::to_string),
                    name: track.name.clone(),
                    page: Page::Album(album.id.clone()),
                    uri: Some(track.uri.clone()),
                    liked: false,
                    song: Some(index),
                }),
        };
        if let Some(tile) = tile
            && !tiles.iter().any(|other| other.page == tile.page)
        {
            tiles.push(tile);
        }
    }
    let library = app.library.playlists.get().into_iter().flatten();
    for tile in std::iter::once(liked_tile()).chain(library.map(playlist_tile)) {
        if tiles.len() == TILES {
            break;
        }
        if !tiles.iter().any(|other| other.page == tile.page) {
            tiles.push(tile);
        }
    }
    tiles
}

const TILE_GAP: f32 = 8.0;

fn tile_columns(available: f32, count: usize) -> usize {
    let fits = |columns: usize| available >= columns as f32 * (144.0 + TILE_GAP) - TILE_GAP;
    if matches!(count, 3 | 6) && fits(3) {
        3
    } else if count >= 4 && fits(4) {
        4
    } else if count >= 2 && fits(2) {
        2
    } else {
        1
    }
}

fn quick_access(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let available = ui.available_width();
    let height = tile_height(available);
    let gap = if height >= 64.0 { 12.0 } else { TILE_GAP };
    let tiles = quick_access_tiles(app, height);
    let columns = tile_columns(available, tiles.len());
    let tile_width = (available + gap) / columns as f32 - gap;
    let rows = tiles.len().div_ceil(columns);
    let mut hovered_art = None;
    let hover_duration = crate::motion::seconds(ui.ctx(), 0.15);
    for row in 0..rows {
        if row > 0 {
            ui.add_space((gap - ui.spacing().item_spacing.y).max(0.0));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for column in 0..columns {
                let Some(Tile {
                    image,
                    name,
                    page,
                    uri,
                    liked,
                    song,
                }) = tiles.get(row * columns + column)
                else {
                    break;
                };
                let (slot, rect, response) =
                    widgets::card_space(ui, vec2(tile_width, height), (page, uri));
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), name.as_str())
                });
                let mut play_child = false;
                if ui.is_rect_visible(rect) {
                    let hovered = ui.rect_contains_pointer(rect);
                    if hovered {
                        hovered_art = image.clone();
                    }
                    let hover_t = ui.ctx().animate_bool_with_time(
                        slot.with("tile-hover"),
                        hovered,
                        hover_duration,
                    );
                    let base = if palette.dark {
                        egui::Color32::from_white_alpha(18)
                    } else {
                        egui::Color32::from_black_alpha(13)
                    };
                    let hi = if palette.dark {
                        egui::Color32::from_white_alpha(44)
                    } else {
                        egui::Color32::from_black_alpha(30)
                    };
                    let fill = base.lerp_to_gamma(hi, hover_t);
                    ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
                    let cover = Rect::from_min_size(rect.min, Vec2::splat(height));
                    if *liked {
                        super::sidebar::liked_cover(ui, cover, 6.0);
                    } else {
                        widgets::paint_cover(
                            ui,
                            &palette,
                            image.as_deref(),
                            cover,
                            6.0,
                            Icon::Music,
                            Some(app.backend.art()),
                        );
                    }
                    // The cover always opens the page. Only the trailing button plays.
                    // Measure at two widths instead of relaying out text on every animation frame.
                    let show_play = uri.is_some() && (hovered || hover_t > 0.0);
                    let play_size = if tile_width < 180.0 {
                        32.0
                    } else {
                        (height - 8.0).min(48.0)
                    };
                    let compact = tile_width < 180.0;
                    let inset = if show_play { play_size + 12.0 } else { 8.0 };
                    let mut text_rect = Rect::from_min_max(
                        pos2(
                            cover.right() + if height >= 64.0 { 16.0 } else { 10.0 },
                            rect.top(),
                        ),
                        pos2(rect.right() - inset, rect.bottom()),
                    );
                    if text_rect.is_positive() {
                        let layout = |size, width: f32, rows| {
                            widgets::ellipsized(
                                ui,
                                name,
                                theme::bold(size),
                                palette.text,
                                width.floor(),
                                rows,
                            )
                        };
                        let size = if compact {
                            13.0
                        } else if height >= 64.0 {
                            16.0
                        } else {
                            14.0
                        };
                        let mut label = layout(size, text_rect.width(), 2);
                        // Avoid leaving a few letters of one word on their
                        // own line. Keep the two rows if the full word still
                        // needs them, and never take space from Play.
                        if compact
                            && !show_play
                            && label.rows.len() == 2
                            && !label.elided
                            && !name.contains(char::is_whitespace)
                        {
                            let snug = Rect::from_min_max(
                                pos2(cover.right() + 6.0, rect.top()),
                                pos2(rect.right() - 6.0, rect.bottom()),
                            );
                            let single = layout(12.0, snug.width(), 1);
                            if !single.elided && single.size().x <= snug.width() {
                                text_rect = snug;
                                label = single;
                            }
                        }
                        if label.elided {
                            response.clone().on_hover_text(name);
                        }
                        let mut pos = crate::bidi::galley_pos(text_rect, &label);
                        pos.y = text_rect.center().y - label.size().y * 0.5;
                        ui.painter()
                            .with_clip_rect(text_rect)
                            .galley(pos, label, palette.text);
                    }
                    if show_play && let Some(uri) = uri {
                        let context_here =
                            app.playing_context_uri().as_deref() == Some(uri.as_str());
                        let playing_here = context_here && app.believed_playing();
                        let button = Rect::from_center_size(
                            pos2(rect.right() - 8.0 - play_size * 0.5, rect.center().y),
                            Vec2::splat(play_size),
                        );
                        play_child = true;
                        let mut child =
                            ui.new_child(egui::UiBuilder::new().max_rect(button).layout(
                                egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                            ));
                        child.multiply_opacity(hover_t);
                        if !hovered {
                            child.disable();
                        }
                        if theme::card_play_button(
                            &mut child,
                            response.id.with(context_here),
                            playing_here,
                            play_size,
                            &palette,
                            &gettext(app.locale, if playing_here { "Pause" } else { "Play" }),
                        )
                        .clicked()
                        {
                            if context_here {
                                app.actions.push(Action::TogglePlay);
                            } else if song.is_some() {
                                app.actions.push(Action::PlayUris {
                                    uris: vec![uri.clone()],
                                    index: 0,
                                });
                            } else {
                                app.actions.push(Action::PlayContext {
                                    uri: uri.clone(),
                                    offset_uri: None,
                                    offset_index: None,
                                });
                            }
                        }
                    }
                }
                // Keep later tile slots stable when this Play button fades out.
                if !play_child {
                    ui.skip_ahead_auto_ids(1);
                }
                if response.clicked() {
                    app.actions.push(Action::Open(page.clone()));
                }
                if !liked && let Some(uri) = uri {
                    super::card_menu::show(ui, &response, ("quick-access-menu", uri), |ui| {
                        if let Some(index) = song {
                            recent_menu(ui, app, *index);
                        } else {
                            let owned = match page {
                                Page::Playlist(id) => app.known_playlist(id).filter(|playlist| {
                                    app.user_id().is_some_and(|user| playlist.owned_by(user))
                                }),
                                _ => None,
                            };
                            let actions = widgets::context_menu_actions(ui, app, uri, name, owned);
                            app.actions.extend(actions);
                        }
                    });
                }
            }
        });
    }
    let art = hovered_art.or_else(|| tiles.into_iter().find_map(|tile| tile.image));
    set_tile_art(ui.ctx(), art);
}

/// Renders session Home cards or approximate fallback cards in the same shelf.
/// A shelf reads its cards directly from Home. Only an activated command
/// needs to own the URI or other metadata beyond the current frame.
#[derive(Clone, Copy)]
enum HomeCard<'a> {
    Playlist(&'a Playlist),
    Release(&'a Album),
    Artist(&'a Artist),
}

impl HomeCard<'_> {
    fn page(self) -> Page {
        match self {
            Self::Playlist(p) => Page::Playlist(p.id.clone()),
            Self::Release(a) => Page::Album(a.id.clone()),
            Self::Artist(a) => Page::Artist(a.id.clone()),
        }
    }

    fn subtitle(self, app: &App) -> std::borrow::Cow<'_, str> {
        match self {
            Self::Playlist(p) => p
                .description
                .as_deref()
                .map(crate::util::strip_html)
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| {
                    // Translators: {owner} is the name of the playlist's owner.
                    gettext(app.locale, "By {owner}").replace("{owner}", p.owner_name())
                })
                .into(),
            Self::Release(a) => {
                let artists = crate::api::models::join_names(
                    a.artists.iter().map(|artist| artist.name.as_str()),
                );
                if artists.is_empty() {
                    a.kind_label(app.locale)
                } else {
                    format!("{} • {artists}", a.kind_label(app.locale)).into()
                }
            }
            Self::Artist(_) => gettext(app.locale, "Artist"),
        }
    }
}

fn context_cards<'a>(
    app: &App,
    ui: &mut egui::Ui,
    layout: widgets::CardLayout,
    menu: &str,
    cards: impl Iterator<Item = HomeCard<'a>>,
    actions: &mut Vec<Action>,
) {
    let current = app.playing_context_uri();
    let card_art = app.art_px(layout.art());
    for item in cards {
        let (uri, name, image) = match item {
            HomeCard::Playlist(p) => (&p.uri, &p.name, p.cover_image(card_art)),
            HomeCard::Release(a) => (&a.uri, &a.name, pick_image(&a.images, card_art)),
            HomeCard::Artist(a) => (&a.uri, &a.name, pick_image(&a.images, card_art)),
        };
        let here = current.as_ref() == Some(uri);
        let playing = here && app.believed_playing();
        let cover = if matches!(item, HomeCard::Artist(_)) {
            widgets::CardCover::portrait(playing)
        } else {
            widgets::CardCover::square(playing)
        };
        let card = widgets::sized_card(
            ui,
            app,
            image,
            name,
            &item.subtitle(app),
            cover.for_item((uri, here)),
            layout,
        );
        if card.play {
            actions.push(if here {
                Action::TogglePlay
            } else {
                Action::PlayContext {
                    uri: uri.clone(),
                    offset_uri: None,
                    offset_index: None,
                }
            });
        } else if card.clicked {
            actions.push(Action::Open(item.page()));
        }
        super::card_menu::show(ui, &card.response, (menu, uri), |ui| {
            let owned = match item {
                HomeCard::Playlist(p) if app.user_id().is_some_and(|id| p.owned_by(id)) => Some(p),
                _ => None,
            };
            actions.extend(widgets::context_menu_actions(ui, app, uri, name, owned));
        });
    }
}

fn section_title(app: &App, section: HomeSection) -> std::borrow::Cow<'static, str> {
    match section {
        HomeSection::MadeForYou => gettext(app.locale, "Made for you"),
        HomeSection::TopMixes => gettext(app.locale, "Your top mixes"),
        HomeSection::TopArtists => gettext(app.locale, "Your top artists"),
        HomeSection::Recent => gettext(app.locale, "Recently played"),
    }
}

// Use the same card renderer and context menus for a shelf and its full grid.
// Keep indices for history and borrow the track until a menu opens.
enum SectionItems {
    MadeForYou,
    TopMixes,
    TopArtists,
    Recent(Vec<usize>),
}

fn section_items(
    app: &App,
    section: HomeSection,
    expanded: bool,
) -> Loadable<Option<SectionItems>> {
    fn items<T>(
        rows: &Loadable<Vec<T>>,
        present: impl FnOnce(&[T]) -> Option<SectionItems>,
    ) -> Loadable<Option<SectionItems>> {
        match rows {
            Loadable::Loaded(rows) if rows.is_empty() => Loadable::Loaded(None),
            Loadable::Loaded(rows) => Loadable::Loaded(present(rows)),
            Loadable::Failed(message) => Loadable::Failed(message.clone()),
            Loadable::Loading | Loadable::NotLoaded => Loadable::Loading,
        }
    }
    let home = &app.home;
    match section {
        HomeSection::MadeForYou => items(&home.made_for_you, |_| Some(SectionItems::MadeForYou)),
        HomeSection::TopMixes => items(&home.top_mixes, |_| Some(SectionItems::TopMixes)),
        HomeSection::TopArtists => items(&home.top_artists, |_| Some(SectionItems::TopArtists)),
        HomeSection::Recent => items(&home.recently_played, |rows| {
            let recent = recent_indices(rows, if expanded { usize::MAX } else { 16 });
            (!recent.is_empty()).then_some(SectionItems::Recent(recent))
        }),
    }
}

fn section_cards(
    app: &mut App,
    ui: &mut egui::Ui,
    layout: widgets::CardLayout,
    items: &SectionItems,
) {
    let mut actions = Vec::new();
    match items {
        SectionItems::MadeForYou | SectionItems::TopMixes => {
            let (source, menu) = if matches!(items, SectionItems::MadeForYou) {
                (&app.home.made_for_you, "home-made_for_you-menu")
            } else {
                (&app.home.top_mixes, "home-top_mixes-menu")
            };
            if let Some(playlists) = source.get() {
                context_cards(
                    app,
                    ui,
                    layout,
                    menu,
                    playlists.iter().map(HomeCard::Playlist),
                    &mut actions,
                );
            }
        }
        SectionItems::TopArtists => {
            if let Some(artists) = app.home.top_artists.get() {
                context_cards(
                    app,
                    ui,
                    layout,
                    "home-top_artists-menu",
                    artists.iter().map(HomeCard::Artist),
                    &mut actions,
                );
            }
        }
        SectionItems::Recent(indices) => recent_cards(app, ui, layout, indices),
    }
    app.actions.extend(actions);
}

fn shelf(app: &mut App, ui: &mut egui::Ui, section: HomeSection) {
    let items = section_items(app, section, false);
    let linked = matches!(items, Loadable::Loaded(Some(_)));
    // Top mixes is an optional companion to Made for you, loaded with it.
    if matches!(items, Loadable::Loaded(None)) || (section == HomeSection::TopMixes && !linked) {
        return;
    }
    let id = match section {
        HomeSection::MadeForYou => "made-for-you",
        HomeSection::TopMixes => "top-mixes",
        HomeSection::Recent => "recent",
        HomeSection::TopArtists => "top-artists",
    };
    let palette = app.palette;
    let title = section_title(app, section);
    let name = if section == HomeSection::MadeForYou
        && linked
        && app.home.made_for_you_personalized
        && ui.available_width() >= 500.0
    {
        app.user
            .as_ref()
            .and_then(|u| u.display_name.as_deref())
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
    } else {
        None
    };
    let heading = match name.as_deref() {
        Some(name) => ShelfHeading::Personalized {
            label: &title,
            name,
        },
        None if linked => ShelfHeading::Link(&title),
        None => ShelfHeading::Plain(&title),
    };
    let open = widgets::home_shelf(
        ui,
        &palette,
        app.locale,
        id,
        heading,
        |ui, layout| match items {
            Loadable::Loaded(Some(items)) => section_cards(app, ui, layout, &items),
            Loadable::Failed(message) => widgets::error_row(ui, app, &message, Some(Page::Home)),
            _ => layout.placeholders(ui, &palette, app.locale, section == HomeSection::TopArtists),
        },
    );
    if open {
        app.actions.push(Action::Open(Page::HomeSection(section)));
    }
}

pub(crate) fn section_page(app: &mut App, ui: &mut egui::Ui, section: HomeSection) {
    let palette = app.palette;
    ui.add_space(12.0);
    theme::text(
        ui,
        section_title(app, section),
        theme::bold(28.0),
        palette.text,
    );
    ui.add_space(12.0);
    match section_items(app, section, true) {
        Loadable::Loaded(Some(items)) => widgets::CardLayout::section_grid(ui, |ui, layout| {
            section_cards(app, ui, layout, &items)
        }),
        Loadable::Loaded(None) => {
            theme::text(
                ui,
                gettext(app.locale, "Nothing here yet."),
                theme::regular(14.0),
                palette.secondary,
            );
        }
        Loadable::Failed(message) => {
            widgets::error_row(ui, app, &message, Some(Page::HomeSection(section)))
        }
        _ if !app.network_reachable => {
            theme::text(
                ui,
                gettext(app.locale, "You're offline"),
                theme::regular(14.0),
                palette.secondary,
            );
        }
        _ => widgets::CardLayout::section_grid(ui, |ui, layout| {
            layout.placeholders(ui, &palette, app.locale, section == HomeSection::TopArtists)
        }),
    }
}

fn new_releases(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    if matches!(&app.home.new_releases, Loadable::Loaded(items) if items.is_empty()) {
        return;
    }
    let mut actions = Vec::new();
    let open = widgets::home_shelf(
        ui,
        &palette,
        app.locale,
        "new-releases",
        ShelfHeading::Link(&gettext(app.locale, "New releases")),
        |ui, layout| match &app.home.new_releases {
            Loadable::Loaded(items) => context_cards(
                app,
                ui,
                layout,
                "home-new-releases-menu",
                items.iter().map(HomeCard::Release),
                &mut actions,
            ),
            Loadable::Failed(error) => {
                widgets::error_row(ui, app, &error.clone(), Some(Page::Home))
            }
            _ => layout.placeholders(ui, &palette, app.locale, false),
        },
    );
    app.actions.extend(actions);
    if open {
        app.actions.push(Action::Open(Page::NewReleases));
    }
}

fn recent_indices(history: &[PlayHistory], limit: usize) -> Vec<usize> {
    let mut seen = std::collections::HashSet::new();
    history
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let id = entry.track.id.as_deref()?;
            (!id.is_empty() && seen.insert(id)).then_some(index)
        })
        .take(limit)
        .collect()
}

fn recent_menu(ui: &mut fastframe_ui::MenuUi<'_>, app: &mut App, index: usize) {
    if let Some(row) = app
        .home
        .recently_played
        .get()
        .and_then(|rows| rows.get(index))
    {
        let item = PlayableItem::Track(row.track.clone());
        widgets::item_menu(ui, app, &item, None, None);
    }
}

fn recent_cards(app: &mut App, ui: &mut egui::Ui, layout: widgets::CardLayout, indices: &[usize]) {
    let card_art = app.art_px(layout.art());
    for &index in indices {
        let Some(row) = app
            .home
            .recently_played
            .get()
            .and_then(|rows| rows.get(index))
        else {
            continue;
        };
        let track = &row.track;
        let card = widgets::sized_card(
            ui,
            app,
            track.image(card_art),
            &track.name,
            &track.artist_names(),
            widgets::CardCover::square(false)
                .for_item((&track.uri, track.album.as_ref().map(|a| &a.id))),
            layout,
        );
        if card.play {
            app.actions.push(Action::PlayUris {
                uris: vec![track.uri.clone()],
                index: 0,
            });
        } else if card.clicked
            && let Some(album) = &track.album
            && !album.id.is_empty()
        {
            app.actions
                .push(Action::Open(Page::Album(album.id.clone())));
        }
        let owner = egui::IdSalt::new(("home-recently_played-menu", &track.uri));
        super::card_menu::show(ui, &card.response, owner, |ui| recent_menu(ui, app, index));
    }
}

/// Why an episode is on the podcast shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EpisodeReason {
    /// Started and not finished, with this much left.
    Continue { left_ms: u32 },
    /// The show's newest episode, recently released and not yet started.
    New,
}

/// How many days after its release an unplayed episode still counts as new.
const NEW_EPISODE_DAYS: i64 = 30;
/// The podcast shelf's card limit, as for Recently played.
const PODCAST_CARDS: usize = 16;

/// The episodes on the podcast shelf: those to continue first, then each
/// show's newest unstarted episode from the last month, each group newest
/// first. `skip` leaves out shows that are audiobooks or no longer saved.
pub(crate) fn podcast_episodes(
    podcasts: &[(Show, Vec<Episode>)],
    skip: impl Fn(&Show) -> bool,
    today: jiff::civil::Date,
) -> Vec<(Show, Episode, EpisodeReason)> {
    let oldest_new = today
        .checked_sub(jiff::Span::new().days(NEW_EPISODE_DAYS))
        .unwrap_or(today);
    let released = |episode: &Episode| {
        episode
            .release_date
            .as_deref()
            .and_then(|date| date.get(..10))
            .and_then(|date| date.parse::<jiff::civil::Date>().ok())
    };
    let mut continuing = Vec::new();
    let mut new = Vec::new();
    for (show, episodes) in podcasts {
        if skip(show) {
            continue;
        }
        for episode in episodes {
            if let Some(resume) = &episode.resume_point
                && !resume.fully_played
                && resume.resume_position_ms > 0
            {
                let left_ms = episode
                    .duration_ms
                    .saturating_sub(resume.resume_position_ms);
                continuing.push((show, episode, EpisodeReason::Continue { left_ms }));
            }
        }
        // Spotify lists a show's episodes newest first.
        if let Some(newest) = episodes.first()
            && newest
                .resume_point
                .as_ref()
                .is_none_or(|resume| !resume.fully_played && resume.resume_position_ms == 0)
            && released(newest).is_some_and(|date| date >= oldest_new)
        {
            new.push((show, newest, EpisodeReason::New));
        }
    }
    for group in [&mut continuing, &mut new] {
        group.sort_by_key(|(_, episode, _)| std::cmp::Reverse(released(episode)));
    }
    let mut seen = std::collections::HashSet::new();
    continuing
        .into_iter()
        .chain(new)
        .filter(|(_, episode, _)| !episode.uri.is_empty() && seen.insert(&episode.uri))
        .take(PODCAST_CARDS)
        .map(|(show, episode, reason)| {
            let mut episode = episode.clone();
            // A show's episode list leaves out the show; menus need it.
            if episode.show.is_none() {
                episode.show = Some(show.clone());
            }
            (show.clone(), episode, reason)
        })
        .collect()
}

fn podcasts(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let episodes = podcast_episodes(
        &app.home.podcasts,
        |show| app.audiobook_shows.contains(&show.uri) || app.is_saved(&show.uri) == Some(false),
        jiff::Zoned::now().date(),
    );
    if episodes.is_empty() {
        return;
    }
    widgets::home_shelf(
        ui,
        &palette,
        app.locale,
        "podcasts",
        ShelfHeading::Plain(&gettext(app.locale, "Your podcasts")),
        |ui, layout| {
            for (show, episode, reason) in &episodes {
                let subtitle = match reason {
                    EpisodeReason::Continue { left_ms } => {
                        // Translators: {time} is the time left in an episode, such as 12 min; {show} is the podcast's name.
                        gettext(app.locale, "{time} left • {show}")
                            .replace(
                                "{time}",
                                &crate::util::format_episode_ms(app.locale, *left_ms),
                            )
                            .replace("{show}", &show.name)
                    }
                    EpisodeReason::New => {
                        // Translators: {show} is the podcast's name.
                        gettext(app.locale, "New • {show}").replace("{show}", &show.name)
                    }
                };
                let card_art = app.art_px(layout.art());
                let card = widgets::sized_card(
                    ui,
                    app,
                    pick_image(&episode.images, card_art)
                        .or_else(|| pick_image(&show.images, card_art)),
                    &episode.name,
                    &subtitle,
                    widgets::CardCover::square(false).for_item((&episode.uri, &show.id)),
                    layout,
                );
                if card.play {
                    app.actions.push(Action::PlayEpisode {
                        uri: episode.uri.clone(),
                        resume_ms: episode.resume_ms(),
                    });
                }
                if card.clicked && !show.id.is_empty() {
                    app.actions.push(Action::Open(Page::Show(show.id.clone())));
                }
                super::card_menu::show(
                    ui,
                    &card.response,
                    ("home-podcasts-menu", &episode.uri),
                    |ui| {
                        widgets::item_menu(
                            ui,
                            app,
                            &PlayableItem::from(episode.clone()),
                            None,
                            None,
                        );
                    },
                );
            }
        },
    );
}

/// Keep the entire playback order, but only copy metadata for the rows Home draws.
struct HomeRows {
    tracks: Vec<Track>,
    uris: Arc<[String]>,
}

impl HomeRows {
    fn new(tracks: &[Track], limit: usize) -> Self {
        Self {
            tracks: tracks.iter().take(limit).cloned().collect(),
            uris: tracks.iter().map(|track| track.uri.clone()).collect(),
        }
    }
}

fn track_rows(app: &mut App, ui: &mut egui::Ui, rows: HomeRows) {
    let context = RowContext::Uris(rows.uris);
    for (index, track) in rows.tracks.into_iter().enumerate() {
        let item = PlayableItem::from(track);
        widgets::track_row(
            ui,
            app,
            TrackRow {
                index,
                number: None,
                item: &item,
                context: &context,
                show_cover: !app.settings.tracklist_compact,
                show_album: true,
                added_at: None,
                added_by: None,
                show_added_by: false,
                show_plays: false,
                compact: false,
                thin: app.settings.tracklist_compact,
                shift: 0.0,
                picked: false,
                picked_songs: &[],
                picked_positions: &[],
                position: None,
            },
        );
    }
}

/// Reuse the signed-in listener’s existing Home data. Do not fetch history
/// when opening a profile or attribute the visitor’s charts to another user.
pub(super) fn profile_stats(app: &mut App, ui: &mut egui::Ui, owner: &str) {
    if owner.is_empty() || app.user_id() != Some(owner) {
        return;
    }
    let artists = app
        .home
        .top_artists
        .get()
        .is_some_and(|items| !items.is_empty());
    let songs = app
        .home
        .top_tracks
        .get()
        .is_some_and(|items| !items.is_empty());
    if !artists && !songs {
        return;
    }
    let palette = app.palette;
    ui.add_space(24.0);
    theme::subtle(
        ui,
        &palette,
        &gettext(app.locale, "Only you can see these stats"),
    );
    if artists {
        shelf(app, ui, HomeSection::TopArtists);
    }
    if let Some(tracks) = app.home.top_tracks.get().filter(|items| !items.is_empty()) {
        ui.add_space(12.0);
        let title = gettext(app.locale, "Your top songs");
        if theme::link(ui, &*title, theme::bold(21.0), palette.text).clicked() {
            app.actions.push(Action::Open(Page::TopSongs));
        }
        theme::subtle(ui, &palette, &app.home.top_period.label(app.locale));
        ui.add_space(6.0);
        track_rows(app, ui, HomeRows::new(tracks, 4));
    }
}

fn top_tracks(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let title = gettext(app.locale, "Your top songs");
    let more = gettext(app.locale, "Show more top songs");
    const LIMIT: usize = 10;

    if theme::link(ui, &*title, theme::bold(17.0), palette.text).clicked() {
        app.actions.push(Action::Open(Page::TopSongs));
    }
    ui.add_space(4.0);

    let labels: Vec<_> = TopPeriod::ALL
        .iter()
        .map(|p| (*p, p.label(app.locale)))
        .collect();
    let options: Vec<(TopPeriod, &str)> = labels
        .iter()
        .map(|(period, label)| (*period, label.as_ref()))
        .collect();
    if let Some(period) = widgets::chips(ui, &palette, &options, app.home.top_period) {
        app.actions.push(Action::SetTopPeriod(period));
    }
    ui.add_space(8.0);

    let rows = match &app.home.top_tracks {
        Loadable::Loaded(tracks) => HomeRows::new(tracks, LIMIT),
        Loadable::Loading | Loadable::NotLoaded => {
            widgets::loading_row(ui, &palette, app.locale);
            ui.add_space(12.0);
            return;
        }
        Loadable::Failed(message) => {
            let message = message.clone();
            widgets::error_row(ui, app, &message, Some(Page::TopSongs));
            ui.add_space(12.0);
            return;
        }
    };
    let has_more = rows.uris.len() > LIMIT;
    track_rows(app, ui, rows);
    if has_more && theme::link(ui, &*more, theme::semibold(14.0), palette.secondary).clicked() {
        app.actions.push(Action::Open(Page::TopSongs));
    }
    ui.add_space(16.0);
}

fn recommendations(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let title = gettext(app.locale, "Recommended for you");
    if app.home.recommendations.get().is_some_and(Vec::is_empty) {
        return;
    }
    theme::section_title(ui, &palette, &title);
    match &app.home.recommendations {
        Loadable::Loaded(tracks) => {
            let rows = HomeRows::new(tracks, 20);
            ui.add_space(4.0);
            track_rows(app, ui, rows);
            ui.add_space(16.0);
        }
        Loadable::Loading | Loadable::NotLoaded => {
            widgets::skeleton_rows(ui, &palette, app.locale, app.budget, 4);
            ui.add_space(12.0);
        }
        Loadable::Failed(message) => {
            let message = message.clone();
            widgets::error_row(ui, app, &message, Some(Page::Home));
            ui.add_space(12.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::ResumePoint;

    #[test]
    fn home_rows_keep_full_playback_order_beyond_the_display_limit() {
        let tracks: Vec<_> = (0..1000)
            .map(|index| Track {
                uri: format!("spotify:track:{}", index % 17),
                name: index.to_string(),
                ..Default::default()
            })
            .collect();
        for limit in [10, 20] {
            let rows = HomeRows::new(&tracks, limit);
            assert_eq!(rows.tracks, tracks[..limit]);
            assert!(rows.uris.iter().eq(tracks.iter().map(|track| &track.uri)));
        }
    }

    #[test]
    fn recent_cards_keep_the_first_occurrence_and_skip_missing_ids() {
        let mut history = vec![PlayHistory::default()];
        history.extend((0..40).map(|index| {
            PlayHistory {
                track: Track {
                    id: Some((index / 2).to_string()),
                    name: index.to_string(),
                    ..Default::default()
                }
                .into(),
                ..Default::default()
            }
        }));
        let cards = recent_indices(&history, 16);
        assert_eq!(recent_indices(&history, usize::MAX).len(), 20);
        assert_eq!(cards.len(), 16);
        for (index, card) in cards.iter().enumerate() {
            assert_eq!(history[*card].track.name, (2 * index).to_string());
        }
    }

    fn show(id: &str) -> Show {
        Show {
            id: id.into(),
            uri: format!("spotify:show:{id}"),
            name: id.to_uppercase(),
            ..Show::default()
        }
    }

    fn episode(id: &str, date: &str, played: Option<u32>, finished: bool) -> Episode {
        Episode {
            id: id.into(),
            uri: format!("spotify:episode:{id}"),
            duration_ms: 3_600_000,
            release_date: Some(date.into()),
            resume_point: Some(ResumePoint {
                fully_played: finished,
                resume_position_ms: played.unwrap_or(0),
            }),
            ..Episode::default()
        }
    }

    #[test]
    fn quick_access_grid_keeps_full_rows_and_readable_labels() {
        for (width, expected) in [(240.0, 1), (296.0, 2), (599.0, 2), (600.0, 4), (1500.0, 4)] {
            let columns = super::tile_columns(width, 8);
            assert_eq!(columns, expected);
            assert_eq!(8 % columns, 0);
            assert!((width + TILE_GAP) / columns as f32 - TILE_GAP >= 144.0);
        }
        assert_eq!(super::tile_height(918.0), 48.0);
        assert_eq!(super::tile_height(1080.0), 64.0);
        assert_eq!(super::tile_height(1425.0), 80.0);
        assert_eq!(super::tile_columns(480.0, 6), 3);
        assert_eq!(super::tile_columns(800.0, 1), 1);
    }

    fn ids(shelf: &[(Show, Episode, EpisodeReason)]) -> Vec<&str> {
        shelf
            .iter()
            .map(|(_, episode, _)| episode.id.as_str())
            .collect()
    }

    /// A tile's cover is 60 points. Spotify's 64 pixel rendition would be
    /// blurry even at 100%, so the tile takes the 300 pixel one and scales
    /// it down; at 300% the 300 pixel one still has a quarter more pixels
    /// than the tile shows.
    #[cfg(feature = "demo")]
    #[test]
    fn quick_access_tiles_ask_for_art_the_display_can_show() {
        let root = std::env::temp_dir().join(format!("spotifast-tiles-{}", std::process::id()));
        let mut app = App::new(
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
        );
        crate::demo::populate(&mut app);
        // Only the Library's playlists, so the second tile is the first one.
        app.home.recently_played = Loadable::Loaded(Vec::new());
        let first = app.library.playlists.get().unwrap()[0].images.clone();
        let width = |url: Option<&str>| {
            first
                .iter()
                .find(|image| Some(image.url.as_str()) == url)
                .and_then(|image| image.width)
        };
        app.pixels_per_point = 1.0;
        assert_eq!(
            width(quick_access_tiles(&app, 48.0)[1].image.as_deref()),
            Some(300)
        );
        app.pixels_per_point = 3.0;
        assert_eq!(
            width(quick_access_tiles(&app, 48.0)[1].image.as_deref()),
            Some(300)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// Home's tiles follow what was played, newest first: the playlist,
    /// album or Liked Songs a song came from, or the song itself, each once.
    /// The Library's playlists fill what history leaves, and stand in until
    /// it arrives (#942).
    #[cfg(feature = "demo")]
    #[test]
    fn quick_access_tiles_follow_what_was_played() {
        let root =
            std::env::temp_dir().join(format!("spotifast-recent-tiles-{}", std::process::id()));
        let mut app = App::new(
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
        );
        crate::demo::populate(&mut app);
        let history = app.home.recently_played.get().unwrap().clone();
        let tiles = quick_access_tiles(&app, 48.0);
        assert_eq!(tiles.len(), TILES);
        assert_eq!(
            tiles[0].page,
            Page::Playlist("pl1".into()),
            "played from it"
        );
        let song = &history[2].track;
        assert_eq!(
            tiles[1].uri.as_deref(),
            Some(song.uri.as_str()),
            "played on its own"
        );
        assert_eq!(tiles[1].song, Some(2));
        let pages: Vec<_> = tiles.iter().map(|tile| tile.page.clone()).collect();
        assert_eq!(
            pages
                .iter()
                .filter(|page| **page == Page::LikedSongs)
                .count(),
            1
        );
        let unique: std::collections::HashSet<_> = pages.iter().collect();
        assert_eq!(unique.len(), pages.len(), "each once");

        app.home.recently_played = Loadable::Loading;
        let tiles = quick_access_tiles(&app, 48.0);
        assert_eq!(
            tiles[0].page,
            Page::LikedSongs,
            "the Library until history arrives"
        );
        let first = app.library.playlists.get().unwrap()[0].id.clone();
        assert_eq!(tiles[1].page, Page::Playlist(first));
        assert_eq!(tiles.len(), TILES);
        app.backend.shutdown();
        let _ = std::fs::remove_dir_all(root);
    }

    fn today() -> jiff::civil::Date {
        "2026-09-23".parse().unwrap()
    }

    #[test]
    fn episodes_to_continue_come_before_new_ones() {
        let podcasts = vec![
            (
                show("a"),
                vec![
                    episode("a-new", "2026-09-20", None, false),
                    episode("a-started", "2026-09-01", Some(600_000), false),
                    episode("a-done", "2026-08-25", Some(0), true),
                ],
            ),
            (
                show("b"),
                vec![
                    episode("b-started", "2026-09-10", Some(60_000), false),
                    episode("b-old", "2026-09-03", None, false),
                ],
            ),
            (show("c"), vec![episode("c-new", "2026-09-22", None, false)]),
        ];
        let shelf = podcast_episodes(&podcasts, |_| false, today());
        assert_eq!(ids(&shelf), ["b-started", "a-started", "c-new", "a-new"]);
        assert_eq!(shelf[1].2, EpisodeReason::Continue { left_ms: 3_000_000 });
        assert_eq!(shelf[2].2, EpisodeReason::New);
        assert_eq!(
            shelf[0].1.show.as_ref().map(|show| show.id.as_str()),
            Some("b"),
            "the episode menu can go to its podcast"
        );
    }

    #[test]
    fn only_a_recent_unstarted_newest_episode_is_new() {
        let podcasts = vec![
            (show("old"), vec![episode("old", "2026-07-01", None, false)]),
            (
                show("finished"),
                vec![episode("finished", "2026-09-20", Some(0), true)],
            ),
            (
                show("undated"),
                vec![episode("undated", "2026", None, false)],
            ),
            (
                show("second"),
                vec![
                    episode("second-done", "2026-09-21", Some(0), true),
                    episode("second-new", "2026-09-20", None, false),
                ],
            ),
        ];
        assert!(podcast_episodes(&podcasts, |_| false, today()).is_empty());
    }

    #[test]
    fn skipped_shows_leave_the_shelf_and_it_stays_bounded() {
        let podcasts: Vec<_> = (0..20)
            .map(|index| {
                let id = format!("s{index}");
                let started = episode(&format!("{id}-e"), "2026-09-01", Some(1), false);
                (show(&id), vec![started])
            })
            .collect();
        let shelf = podcast_episodes(&podcasts, |show| show.id == "s0", today());
        assert_eq!(shelf.len(), PODCAST_CARDS);
        assert!(!ids(&shelf).contains(&"s0-e"));
    }
}
