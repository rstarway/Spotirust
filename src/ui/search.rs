//! The Search page.

use std::sync::Arc;

use egui::{Align, CornerRadius, Layout, Rect, Vec2, pos2, vec2};

use crate::api::models::{Artist, ArtistRef, PlayableItem, SearchResults, pick_image};
use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, Loadable, Page, RowContext, SearchFilter};
use crate::theme::{self, Icon};

use super::widgets::{self, TrackRow};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    if app.pending_spotify_link().is_some() {
        let status = gettext(app.locale, "Opening Spotify link…");
        ui.add_space(12.0);
        ui.label(egui::RichText::new(status).color(palette.secondary));
        ui.add_space(8.0);
        if theme::pill_button(ui, &palette, &gettext(app.locale, "Cancel"), false).clicked() {
            app.cancel_pending_link();
        }
        return;
    }
    // A Spotify search link can itself contain a URL as literal search text.
    // Only offer navigation for an unsubmitted link in the editor.
    let query = app.search.query.trim();
    if query != app.search.committed && crate::link::multiple_pasted_links(query) {
        ui.add_space(12.0);
        let hint = gettext(app.locale, "Paste one Spotify link at a time");
        ui.label(egui::RichText::new(hint).color(palette.secondary));
        return;
    }
    if query != app.search.committed
        && query.contains([':', '/'])
        && crate::link::pasted_target(query).is_some()
    {
        let label = gettext(app.locale, "Open Spotify link");
        ui.add_space(12.0);
        if theme::pill_button(ui, &palette, &label, true).clicked() {
            // Use the same submission path as Enter, including short links.
            app.actions.push(Action::Search(app.search.query.clone()));
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(gettext(
                app.locale,
                "Opening the link won’t start playback or switch devices.",
            ))
            .color(palette.secondary),
        );
        return;
    }
    if app.search.committed.is_empty() && app.search.typed_at.is_none() {
        recent(app, ui);
        browse_all(app, ui);
        return;
    }
    ui.add_space(4.0);
    let labels: Vec<_> = SearchFilter::ALL
        .iter()
        .map(|f| (*f, f.label(app.locale)))
        .collect();
    let options: Vec<(SearchFilter, &str)> = labels
        .iter()
        .map(|(filter, label)| (*filter, label.as_ref()))
        .collect();
    if let Some(filter) = widgets::chips(ui, &palette, &options, app.search.filter) {
        app.actions.push(Action::SetSearchFilter(filter));
    }
    ui.add_space(12.0);
    let pending = app.search.catalogue_pending || app.search.playlists_pending;
    if app.search.filter == SearchFilter::Profiles {
        let matches = profile_matches(app);
        profile_grid(app, ui, &matches, pending);
        return;
    }
    if pending {
        widgets::loading_row(ui, &palette, app.locale);
    }
    if let Some(error) = app.search.error.clone() {
        widgets::error_row(ui, app, &error, None);
    }
    let results = match &app.search.results {
        Loadable::Loaded(results) => Arc::clone(results),
        Loadable::Loading | Loadable::NotLoaded => {
            if !pending {
                widgets::skeleton_rows(ui, &palette, app.locale, app.budget, 6);
            }
            return;
        }
        Loadable::Failed(error) => {
            let error = error.clone();
            if app.search.error.is_none() {
                widgets::error_row(ui, app, &error, None);
            }
            return;
        }
    };
    let can_load = app.can_load_more_search().is_some();
    if !has_results(&results, app.search.filter) && !can_load && app.search.more.is_none() {
        if pending || app.search.error.is_some() {
            return;
        }
        if app.search.filter == SearchFilter::All {
            let matches = profile_matches(app);
            if !matches.is_empty() {
                profile_grid(app, ui, &matches, false);
                return;
            }
        }
        widgets::empty_state(
            ui,
            &palette,
            Icon::Search,
            // Translators: {query} is the text the user searched for.
            &gettext(app.locale, "No results for “{query}”")
                .replace("{query}", &app.search.committed),
            &gettext(app.locale, "Check the spelling, or try fewer words."),
        );
        return;
    }
    match app.search.filter {
        SearchFilter::All => all(app, ui, &results),
        SearchFilter::Profiles => return,
        SearchFilter::Songs => songs(app, ui, &results, usize::MAX),
        SearchFilter::Artists => artists_grid(app, ui, &results),
        SearchFilter::Albums => albums_grid(app, ui, &results),
        SearchFilter::Playlists => playlists_grid(app, ui, &results),
        SearchFilter::Podcasts => shows_grid(app, ui, &results),
        SearchFilter::Episodes => episodes(app, ui, &results, usize::MAX),
    }
    if app.search.filter != SearchFilter::All {
        // Spotify answers a personal app ten of each kind at a time; a page
        // filtered to one kind continues as it scrolls, as library lists do.
        if app.search.more.is_some() {
            widgets::loading_row(ui, &palette, app.locale);
        }
        widgets::load_more_when_near_end(ui, app, Page::Search, can_load);
    }
}

/// Find people in data already visible to this account. Spotify's catalog
/// search does not return a user page. Never turn arbitrary text into a URI.
fn profile_matches(app: &mut App) -> Arc<[crate::model::ProfileMatch]> {
    use crate::model::ProfileMatch;
    use std::hash::{Hash, Hasher};

    let query = app.search.committed.trim();
    if query.is_empty() {
        return Arc::from([]);
    }
    let playlists = app.library.playlists.get().into_iter().flatten().chain(
        app.search
            .results
            .get()
            .and_then(|r| r.playlists.as_ref())
            .into_iter()
            .flat_map(|p| &p.items),
    );
    let friends = app.friends.get().into_iter().flatten();
    let connections = app
        .profile_page
        .as_ref()
        .and_then(|p| p.connections.as_ref())
        .and_then(|v| Some((v.generation, v.rows.get()?)));
    // A library reload can replace owners without changing the playlist count.
    // Hash only identity fields. Case folding and sorting run on changes.
    let mut stamp = std::collections::hash_map::DefaultHasher::new();
    query.hash(&mut stamp);
    app.user_names_revision.hash(&mut stamp);
    app.user
        .as_ref()
        .map(|u| (&u.id, u.name()))
        .hash(&mut stamp);
    connections
        .map(|(generation, _)| generation)
        .hash(&mut stamp);
    for p in playlists.clone() {
        (&p.owner.id, &p.owner.uri, &p.owner.display_name).hash(&mut stamp);
    }
    for f in friends.clone() {
        (&f.user_uri, &f.user_name, &f.image_url).hash(&mut stamp);
    }
    let stamp = stamp.finish();
    if let Some((version, matches)) = &app.search.profiles
        && stamp == *version
    {
        return Arc::clone(matches);
    }

    let needle = query.to_lowercase();
    let mut found = std::collections::HashMap::new();
    let mut consider = |id: &str, name: &str, image: Option<&String>| {
        if !crate::link::user_id(id) {
            return;
        }
        let name = name.trim();
        let name = if name.is_empty() { id } else { name };
        let folded = name.to_lowercase();
        let rank = if folded == needle || id.to_lowercase() == needle {
            0
        } else if folded.starts_with(&needle) {
            1
        } else if folded.contains(&needle) {
            2
        } else {
            return;
        };
        let entry = found.entry(id.to_owned()).or_insert_with(|| {
            (
                rank,
                folded,
                ProfileMatch {
                    show_id: false,
                    id: id.to_owned(),
                    name: name.to_owned(),
                    image: None,
                },
            )
        });
        if entry.2.image.is_none() {
            entry.2.image = image.cloned();
        }
    };
    if let Some(user) = &app.user {
        consider(&user.id, user.name(), None);
    }
    for (id, name) in &app.user_names {
        if let Some(name) = name {
            consider(id, name, None);
        }
    }
    for f in friends {
        if let Some(id) = crate::link::profile_id(&f.user_uri) {
            consider(&id, &f.user_name, f.image_url.as_ref());
        }
    }
    if let Some((_, rows)) = connections {
        for row in rows {
            if let Some(id) = crate::link::profile_id(&row.uri) {
                consider(&id, &row.name, row.image_url.as_ref());
            }
        }
    }
    for p in playlists {
        if let Some(id) = p.owner.profile_id() {
            consider(&id, p.owner.display_name.as_deref().unwrap_or(&id), None);
        }
    }
    let mut rows: Vec<_> = found.into_values().collect();
    rows.sort_unstable_by(|a, b| (&a.1, &a.2.id).cmp(&(&b.1, &b.2.id)));
    // Two listeners can share a name. Flag both before promoting exact
    // matches, which can separate them when the query matches one ID.
    for i in 1..rows.len() {
        if rows[i - 1].1 == rows[i].1 {
            rows[i - 1].2.show_id = true;
            rows[i].2.show_id = true;
        }
    }
    rows.sort_by_key(|row| row.0);
    let matches: Arc<[_]> = rows.into_iter().map(|(_, _, row)| row).collect();
    app.search.profiles = Some((stamp, Arc::clone(&matches)));
    matches
}

fn profile_grid(
    app: &mut App,
    ui: &mut egui::Ui,
    rows: &[crate::model::ProfileMatch],
    pending: bool,
) {
    let palette = app.palette;
    theme::subtle(
        ui,
        &palette,
        &gettext(
            app.locale,
            "Search loaded profiles and playlist owners, or paste a profile link.",
        ),
    );
    ui.add_space(10.0);
    if rows.is_empty() {
        if pending {
            widgets::loading_row(ui, &palette, app.locale);
        } else {
            theme::subtle(ui, &palette, &gettext(app.locale, "No matches."));
        }
        return;
    }
    let height = widgets::card_row_height(ui);
    widgets::virtual_wrapped_cards(ui, rows.len(), height, |ui, i| {
        let row = &rows[i];
        let image = super::collection::profile_image(app, &row.id).or(row.image.as_deref());
        let profile = gettext(app.locale, "Profile");
        let mut cover = widgets::CardCover::default().for_item(("profile", &row.id));
        cover.circular = true;
        if widgets::card(
            ui,
            app,
            image,
            &row.name,
            if row.show_id && row.name != row.id {
                &row.id
            } else {
                &profile
            },
            cover,
        )
        .clicked
        {
            app.actions.push(Action::Open(Page::User(row.id.clone())));
        }
    });
}

fn has_results(results: &SearchResults, filter: SearchFilter) -> bool {
    match filter {
        SearchFilter::All => !results.is_empty(),
        SearchFilter::Profiles => false,
        SearchFilter::Songs => results.tracks.as_ref().is_some_and(|p| !p.items.is_empty()),
        SearchFilter::Artists => results
            .artists
            .as_ref()
            .is_some_and(|p| !p.items.is_empty()),
        SearchFilter::Albums => results.albums.as_ref().is_some_and(|p| !p.items.is_empty()),
        SearchFilter::Playlists => results
            .playlists
            .as_ref()
            .is_some_and(|p| !p.items.is_empty()),
        SearchFilter::Podcasts => results.shows.as_ref().is_some_and(|p| !p.items.is_empty()),
        SearchFilter::Episodes => results
            .episodes
            .as_ref()
            .is_some_and(|p| !p.items.is_empty()),
    }
}

fn recent(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    ui.add_space(6.0);
    let queries = app.recent_searches();
    if !app.network_reachable && queries.is_empty() {
        widgets::empty_state(
            ui,
            &palette,
            Icon::WifiOff,
            &gettext(app.locale, "You're offline"),
            &gettext(
                app.locale,
                "Connect to the internet to search songs, artists, and playlists.",
            ),
        );
        return;
    }
    if queries.is_empty() {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Search,
            &gettext(app.locale, "Search Spotify"),
            &gettext(
                app.locale,
                "Find songs, artists, albums, playlists, and podcasts.",
            ),
        );
        return;
    }
    widgets::shelf_heading(ui, &palette, &gettext(app.locale, "Recent searches"));
    ui.add_space(6.0);
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for query in queries {
            let (response, forget) =
                theme::soft_button_dismiss(ui, &palette, app.locale, Icon::Clock, query);
            if forget {
                action = Some(Action::ForgetSearch(query.clone()));
            } else if response.clicked() {
                action = Some(Action::Search(query.clone()));
            }
        }
    });
    if let Some(action) = action {
        app.actions.push(action);
    }
}

fn all(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let locale = app.locale;
    // Episode rows already have a heading and their own playback controls.
    if ![
        SearchFilter::Songs,
        SearchFilter::Artists,
        SearchFilter::Albums,
        SearchFilter::Playlists,
        SearchFilter::Podcasts,
    ]
    .into_iter()
    .any(|filter| has_results(results, filter))
    {
        widgets::shelf_heading(ui, &palette, &gettext(locale, "Episodes"));
        ui.add_space(4.0);
        episodes(app, ui, results, 4);
        return;
    }
    let query = app.search.committed.to_lowercase();
    let top_artist = results
        .artists
        .as_ref()
        .and_then(|page| page.items.first())
        .filter(|artist| {
            artist.name.to_lowercase() == query
                || results.tracks.as_ref().is_none_or(|t| t.items.is_empty())
        });
    let top_art = app.art_px(TOP_RESULT_ART);
    let wide = ui.available_width() > 720.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        let top_width = if wide {
            (ui.available_width() * 0.36).clamp(240.0, TOP_COLUMN_MAX)
        } else {
            ui.available_width()
        };
        ui.vertical(|ui| {
            ui.set_width(top_width);
            widgets::shelf_heading(ui, &palette, &gettext(locale, "Top result"));
            ui.add_space(4.0);
            if let Some(artist) = top_artist {
                top_result(
                    app,
                    ui,
                    pick_image(&artist.images, top_art),
                    &artist.name,
                    TopResultSubtitle::Text(&gettext(locale, "Artist")),
                    true,
                    &artist.uri,
                    Page::Artist(artist.id.clone()),
                    |ui, app| {
                        widgets::context_menu_items(ui, app, &artist.uri, &artist.name, None);
                    },
                );
            } else if let Some(track) = results.tracks.as_ref().and_then(|page| page.items.first())
            {
                let page = track
                    .album
                    .as_ref()
                    .map(|album| Page::Album(album.id.clone()))
                    .unwrap_or(Page::Search);
                top_result(
                    app,
                    ui,
                    track.image(top_art),
                    &track.name,
                    TopResultSubtitle::SongArtists(&track.artists),
                    false,
                    &track.uri,
                    page,
                    |ui, app| {
                        widgets::item_menu(ui, app, &PlayableItem::from(track.clone()), None, None);
                    },
                );
            } else if let Some(album) = results.albums.as_ref().and_then(|page| page.items.first())
            {
                top_result(
                    app,
                    ui,
                    pick_image(&album.images, top_art),
                    &album.name,
                    TopResultSubtitle::Text(
                        // Translators: {artists} is the album's artist names.
                        &gettext(locale, "Album • {artists}").replace(
                            "{artists}",
                            &crate::api::models::join_names(
                                album.artists.iter().map(|a| a.name.as_str()),
                            ),
                        ),
                    ),
                    false,
                    &album.uri,
                    Page::Album(album.id.clone()),
                    |ui, app| {
                        widgets::context_menu_items(ui, app, &album.uri, &album.name, None);
                    },
                );
            } else if let Some(playlist) = results
                .playlists
                .as_ref()
                .and_then(|page| page.items.first())
            {
                top_result(
                    app,
                    ui,
                    playlist.cover_image(top_art),
                    &playlist.name,
                    TopResultSubtitle::Text(
                        // Translators: {owner} is the name of the playlist's owner.
                        &gettext(locale, "Playlist • {owner}")
                            .replace("{owner}", playlist.owner_name()),
                    ),
                    false,
                    &playlist.uri,
                    Page::Playlist(playlist.id.clone()),
                    |ui, app| {
                        let owned = app.user_id().is_some_and(|id| playlist.owned_by(id));
                        widgets::context_menu_items(
                            ui,
                            app,
                            &playlist.uri,
                            &playlist.name,
                            owned.then_some(playlist),
                        );
                    },
                );
            } else if let Some(show) = results.shows.as_ref().and_then(|page| page.items.first()) {
                top_result(
                    app,
                    ui,
                    pick_image(&show.images, top_art),
                    &show.name,
                    TopResultSubtitle::Text(
                        // Translators: {publisher} is the podcast's publisher.
                        &gettext(locale, "Podcast • {publisher}")
                            .replace("{publisher}", &show.publisher),
                    ),
                    false,
                    &show.uri,
                    Page::Show(show.id.clone()),
                    |ui, app| {
                        widgets::context_menu_items(ui, app, &show.uri, &show.name, None);
                    },
                );
            }
        });
        if wide {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                songs(app, ui, results, 4);
            });
        }
    });
    if !wide {
        ui.add_space(12.0);
        songs(app, ui, results, 4);
    }
    ui.add_space(8.0);
    shelf_artists(app, ui, results);
    shelf_albums(app, ui, results);
    shelf_playlists(app, ui, results);
    shelf_shows(app, ui, results);
    if results
        .episodes
        .as_ref()
        .is_some_and(|page| !page.items.is_empty())
    {
        widgets::shelf_heading(ui, &palette, &gettext(locale, "Episodes"));
        ui.add_space(4.0);
        episodes(app, ui, results, 4);
    }
}

enum TopResultSubtitle<'a> {
    Text(&'a str),
    SongArtists(&'a [ArtistRef]),
}

/// The top result's cover size.
const TOP_COLUMN_MAX: f32 = 380.0;
const TOP_RESULT_ART: f32 = 96.0;

#[allow(clippy::too_many_arguments)]
fn top_result(
    app: &mut App,
    ui: &mut egui::Ui,
    image: Option<&str>,
    title: &str,
    subtitle: TopResultSubtitle<'_>,
    round: bool,
    uri: &str,
    page: Page,
    menu: impl FnOnce(&mut fastframe_ui::MenuUi<'_>, &mut App),
) {
    let palette = app.palette;
    let mut subtitle_clicked = false;
    // When songs stack below a full-width card, leave room for the first rows.
    let width = ui.available_width();
    let horizontal = width > TOP_COLUMN_MAX;
    let height = if horizontal {
        TOP_RESULT_ART + 40.0
    } else {
        232.0
    };
    let (_, rect, response) = widgets::card_space(ui, vec2(width, height), (uri, &page));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), title));
    if ui.is_rect_visible(rect) {
        let hovered = ui.rect_contains_pointer(rect);
        let fill = if hovered {
            palette.surface_hover
        } else {
            palette.surface
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(theme::RADIUS), fill);
        let image_rect =
            Rect::from_min_size(rect.min + vec2(20.0, 20.0), Vec2::splat(TOP_RESULT_ART));
        widgets::paint_shadow(ui, &palette, image_rect, if round { 48.0 } else { 6.0 });
        widgets::paint_cover(
            ui,
            &palette,
            image,
            image_rect,
            if round { 48.0 } else { 6.0 },
            if round { Icon::User } else { Icon::Music },
            Some(app.backend.art()),
        );
        let button_y = if horizontal {
            rect.center().y
        } else {
            rect.bottom() - 44.0
        };
        let button = Rect::from_center_size(pos2(rect.right() - 44.0, button_y), Vec2::splat(48.0));
        // Reserve Play before hover so text and artist targets stay still.
        let link_right = button.left() - 8.0;
        let text_clip = if horizontal {
            Rect::from_min_max(
                pos2(image_rect.right() + 20.0, rect.center().y - 28.0),
                pos2(link_right, rect.bottom()),
            )
        } else {
            Rect::from_min_max(
                pos2(rect.left() + 20.0, image_rect.bottom() + 12.0),
                pos2(rect.right() - 20.0, rect.bottom()),
            )
        };
        let painter = ui.painter().with_clip_rect(text_clip);
        crate::bidi::paint_fitted_line(
            &painter,
            text_clip,
            text_clip.top() + 16.0,
            title,
            theme::bold(26.0),
            palette.text,
        );
        let subtitle_rect = Rect::from_min_max(
            pos2(text_clip.left(), text_clip.top() + 36.0),
            pos2(link_right.max(text_clip.left()), text_clip.top() + 56.0),
        );
        match subtitle {
            TopResultSubtitle::SongArtists(artists) => {
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(artists.iter().fold(response.id, |id, a| id.with(&a.id)))
                        .max_rect(subtitle_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                child.set_clip_rect(subtitle_rect.intersect(ui.clip_rect()));
                child.spacing_mut().item_spacing.x = 0.0;
                theme::text(
                    &mut child,
                    // Translators: Precedes the song's artist names, which follow as links.
                    gettext(app.locale, "Song • ").as_ref(),
                    theme::regular(13.5),
                    palette.secondary,
                );
                subtitle_clicked = widgets::artist_links(
                    &mut child,
                    app,
                    artists,
                    theme::regular(13.5),
                    palette.secondary,
                );
            }
            TopResultSubtitle::Text(subtitle) => {
                ui.skip_ahead_auto_ids(1);
                crate::bidi::paint_fitted_line(
                    &painter,
                    subtitle_rect,
                    subtitle_rect.center().y,
                    subtitle,
                    theme::regular(13.5),
                    palette.secondary,
                );
            }
        }
        if hovered {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(button)
                    .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            if theme::card_play_button(
                &mut child,
                response.id,
                false,
                48.0,
                &palette,
                &gettext(app.locale, "Play"),
            )
            .clicked()
            {
                if uri.starts_with("spotify:track:") {
                    app.actions.push(Action::PlayUris {
                        uris: vec![uri.to_owned()],
                        index: 0,
                    });
                } else {
                    app.actions.push(Action::PlayContext {
                        uri: uri.to_owned(),
                        offset_uri: None,
                        offset_index: None,
                    });
                }
            }
        } else {
            ui.skip_ahead_auto_ids(1);
        }
    } else {
        // Keep the artist links and Play slots reserved when the card scrolls away.
        ui.skip_ahead_auto_ids(2);
    }
    theme::focus_ring(ui, &response);
    if response.clicked() && !subtitle_clicked && page != Page::Search {
        app.actions.push(Action::Open(page));
    }
    fastframe_ui::Menu::new().show_context(&response, |ui| menu(ui, app));
}

fn songs(app: &mut App, ui: &mut egui::Ui, results: &SearchResults, limit: usize) {
    let palette = app.palette;
    let Some(page) = &results.tracks else {
        return;
    };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf_heading(ui, &palette, &gettext(app.locale, "Songs"));
    ui.add_space(4.0);
    for (index, track) in page.items.iter().take(limit).enumerate() {
        let item = PlayableItem::from(track.clone());
        // A search result plays on its own, and Spotify continues with what
        // follows it (autoplay), as the Spotify apps do; the other results are
        // not a queue. A one-song list loads as that song's own context.
        let context = RowContext::Uris(Arc::from([item.uri().to_string()]));
        widgets::track_row(
            ui,
            app,
            TrackRow {
                index,
                number: None,
                item: &item,
                context: &context,
                show_cover: true,
                show_album: limit == usize::MAX,
                added_at: None,
                added_by: None,
                show_added_by: false,
                show_plays: false,
                compact: limit != usize::MAX,
                thin: false,
                shift: 0.0,
                picked: false,
                picked_songs: &[],
                picked_positions: &[],
                position: None,
            },
        );
    }
}

fn artist_card(app: &mut App, ui: &mut egui::Ui, artist: &Artist) {
    let context_here = app.playing_context_uri().as_deref() == Some(artist.uri.as_str());
    let playing_here = context_here && app.believed_playing();
    let card_art = app.art_px(widgets::CARD_ART);
    let card = widgets::card(
        ui,
        app,
        pick_image(&artist.images, card_art),
        &artist.name,
        &gettext(app.locale, "Artist"),
        widgets::CardCover::portrait(playing_here).for_item((&artist.uri, context_here)),
    );
    if card.play {
        if context_here {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri: artist.uri.clone(),
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    if card.clicked {
        app.actions
            .push(Action::Open(Page::Artist(artist.id.clone())));
    }
    super::card_menu::show(
        ui,
        &card.response,
        ("search-artist-menu", &artist.uri),
        |ui| {
            widgets::context_menu_items(ui, app, &artist.uri, &artist.name, None);
        },
    );
}

fn shelf_artists(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let Some(page) = &results.artists else { return };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        app.locale,
        "search-artists",
        &gettext(app.locale, "Artists"),
        |ui| {
            for artist in &page.items {
                artist_card(app, ui, artist);
            }
        },
    );
}

fn artists_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let Some(page) = &results.artists else { return };
    widgets::grid(ui, |ui| {
        for artist in &page.items {
            artist_card(app, ui, artist);
        }
    });
}

fn album_card(app: &mut App, ui: &mut egui::Ui, album: &crate::api::models::Album) {
    let subtitle = format!(
        "{} • {}",
        album.year().unwrap_or(""),
        crate::api::models::join_names(album.artists.iter().map(|a| a.name.as_str()))
    );
    let context_here = app.playing_context_uri().as_deref() == Some(album.uri.as_str());
    let playing_here = context_here && app.believed_playing();
    let card_art = app.art_px(widgets::CARD_ART);
    let card = widgets::card(
        ui,
        app,
        pick_image(&album.images, card_art),
        &album.name,
        subtitle.trim_start_matches(" • "),
        widgets::CardCover::square(playing_here).for_item((&album.uri, context_here)),
    );
    if card.play {
        if context_here {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri: album.uri.clone(),
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    if card.clicked {
        app.actions
            .push(Action::Open(Page::Album(album.id.clone())));
    }
    super::card_menu::show(
        ui,
        &card.response,
        ("search-album-menu", &album.uri),
        |ui| {
            widgets::context_menu_items(ui, app, &album.uri, &album.name, None);
        },
    );
}

fn shelf_albums(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let Some(page) = &results.albums else { return };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        app.locale,
        "search-albums",
        &gettext(app.locale, "Albums"),
        |ui| {
            for album in &page.items {
                album_card(app, ui, album);
            }
        },
    );
}

fn albums_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let Some(page) = &results.albums else { return };
    widgets::grid(ui, |ui| {
        for album in &page.items {
            album_card(app, ui, album);
        }
    });
}

fn playlist_card(app: &mut App, ui: &mut egui::Ui, playlist: &crate::api::models::Playlist) {
    let context_here = app.playing_context_uri().as_deref() == Some(playlist.uri.as_str());
    let playing_here = context_here && app.believed_playing();
    let card_art = app.art_px(widgets::CARD_ART);
    let card = widgets::card(
        ui,
        app,
        playlist.cover_image(card_art),
        &playlist.name,
        // Translators: {owner} is the name of the playlist's owner.
        &gettext(app.locale, "By {owner}").replace("{owner}", playlist.owner_name()),
        widgets::CardCover::square(playing_here).for_item((&playlist.uri, context_here)),
    );
    if card.play {
        if context_here {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri: playlist.uri.clone(),
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    if card.clicked {
        app.actions
            .push(Action::Open(Page::Playlist(playlist.id.clone())));
    }
    super::card_menu::show(
        ui,
        &card.response,
        ("search-playlist-menu", &playlist.uri),
        |ui| {
            let owned = app.user_id().is_some_and(|id| playlist.owned_by(id));
            widgets::context_menu_items(
                ui,
                app,
                &playlist.uri,
                &playlist.name,
                owned.then_some(playlist),
            );
        },
    );
}

fn shelf_playlists(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let Some(page) = &results.playlists else {
        return;
    };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        app.locale,
        "search-playlists",
        &gettext(app.locale, "Playlists"),
        |ui| {
            for playlist in &page.items {
                playlist_card(app, ui, playlist);
            }
        },
    );
}

fn playlists_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let Some(page) = &results.playlists else {
        return;
    };
    widgets::grid(ui, |ui| {
        for playlist in &page.items {
            playlist_card(app, ui, playlist);
        }
    });
}

fn show_card(app: &mut App, ui: &mut egui::Ui, show: &crate::api::models::Show) {
    let card_art = app.art_px(widgets::CARD_ART);
    let card = widgets::card(
        ui,
        app,
        pick_image(&show.images, card_art),
        &show.name,
        &show.publisher,
        widgets::CardCover::default().for_item(&show.uri),
    );
    if card.clicked {
        app.actions.push(Action::Open(Page::Show(show.id.clone())));
    }
    super::card_menu::show(ui, &card.response, ("search-show-menu", &show.uri), |ui| {
        widgets::context_menu_items(ui, app, &show.uri, &show.name, None);
    });
}

fn shelf_shows(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let Some(page) = &results.shows else { return };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        app.locale,
        "search-shows",
        &gettext(app.locale, "Podcasts"),
        |ui| {
            for show in &page.items {
                show_card(app, ui, show);
            }
        },
    );
}

fn shows_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let Some(page) = &results.shows else { return };
    widgets::grid(ui, |ui| {
        for show in &page.items {
            show_card(app, ui, show);
        }
    });
}

fn episodes(app: &mut App, ui: &mut egui::Ui, results: &SearchResults, limit: usize) {
    let Some(page) = &results.episodes else {
        return;
    };
    for episode in page.items.iter().take(limit) {
        super::show::episode_row(app, ui, episode, None);
    }
}

/// Official Spotify Desktop "Browse all" colorful genre/mood cards shown when
/// the search query is empty. Clicking a card runs a search for that category.
fn browse_all(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    ui.add_space(16.0);
    widgets::shelf_heading(ui, &palette, &gettext(app.locale, "Browse all"));
    ui.add_space(10.0);

    const CATEGORIES: &[(&str, &str, SearchFilter, [u8; 3])] = &[
        ("Music", "music", SearchFilter::All, [0xDC, 0x14, 0x8C]),
        (
            "Podcasts",
            "podcast",
            SearchFilter::Podcasts,
            [0x00, 0x64, 0x50],
        ),
        ("Pop", "pop", SearchFilter::All, [0x14, 0x8A, 0x08]),
        ("Hip-Hop", "hip hop", SearchFilter::All, [0xBC, 0x59, 0x00]),
        ("Rock", "rock", SearchFilter::All, [0xE9, 0x14, 0x29]),
        ("Indie", "indie", SearchFilter::All, [0xE8, 0x11, 0x5B]),
        (
            "Electronic",
            "electronic",
            SearchFilter::All,
            [0x0D, 0x73, 0xEC],
        ),
        ("Chill", "chill", SearchFilter::All, [0x47, 0x7D, 0x95]),
        ("Focus", "focus", SearchFilter::All, [0x50, 0x37, 0x50]),
        ("Workout", "workout", SearchFilter::All, [0x77, 0x77, 0x77]),
        ("Anime", "anime", SearchFilter::All, [0x8D, 0x67, 0xAB]),
        ("Lo-Fi", "lofi", SearchFilter::All, [0x1E, 0x32, 0x64]),
    ];

    let gap = 14.0;
    let width = ui.available_width();
    let cols = ((width + gap) / 180.0).floor().max(1.0) as usize;
    let card_w = ((width - gap * (cols - 1) as f32) / cols as f32).max(1.0);
    let card_h = (card_w * 0.58).clamp(92.0, 128.0);

    for row in CATEGORIES.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &(label, query, filter, [r, g, b]) in row {
                let title = gettext(app.locale, label);
                let (_, rect, response) = widgets::card_space(ui, vec2(card_w, card_h), query);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), title.as_ref())
                });
                let base = egui::Color32::from_rgb(r, g, b);
                let fill = if response.hovered() {
                    base.lerp_to_gamma(egui::Color32::WHITE, 0.10)
                } else {
                    base
                };
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(theme::RADIUS), fill);
                // Subtle decorative accent disc in bottom-right corner like Spotify's tilted tile.
                let disc_center = pos2(rect.right() - 18.0, rect.bottom() - 14.0);
                let painter = ui.painter().with_clip_rect(rect);
                painter.circle_filled(
                    disc_center,
                    card_h * 0.34,
                    egui::Color32::from_black_alpha(45),
                );
                let galley = widgets::ellipsized(
                    ui,
                    &title,
                    theme::bold(18.0),
                    egui::Color32::WHITE,
                    (rect.width() - 28.0).max(1.0),
                    2,
                );
                painter.galley(
                    rect.min + vec2(14.0, 14.0) - galley.rect.min.to_vec2(),
                    galley,
                    egui::Color32::WHITE,
                );
                theme::focus_ring(ui, &response);
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    if app.search.filter != filter {
                        app.actions.push(Action::SetSearchFilter(filter));
                    }
                    app.actions.push(Action::Search(query.to_string()));
                }
            }
        });
        ui.add_space(gap);
    }
}
