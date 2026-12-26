//! The artist page.

use crate::api::models::{Album, Artist, pick_image};
use crate::app::App;
use crate::i18n::{Locale, gettext, ngettext, pgettext};
use crate::model::{Action, DiscographyFilter, Loadable, Page};
use crate::theme::{self, Icon};
use crate::util;

use super::collection::{HeroArt, hero_images};
use super::widgets::{self, TrackRow};

/// Draws the artist page and keeps discography loading placeholders in place.
pub fn show(app: &mut App, ui: &mut egui::Ui, id: &str, wash: Option<super::Wash>) {
    if !app.artist_pages.contains_key(id) {
        app.ensure_loaded(Page::Artist(id.to_string()));
    }
    let Some(mut page) = app.artist_pages.remove(id) else {
        return;
    };
    let preview =
        super::loading_preview(ui.ctx(), id, &page.artist, || app.known_artist(id).cloned());
    let palette = app.palette;
    let locale = app.locale;
    // A profile request can fail independently of the session-backed
    // shelves. A direct link might not have a library preview either.
    let details = page.artist.get();
    let fallback;
    let artist = if let Some(known) = details.or(preview.as_deref()) {
        known
    } else {
        let uri = format!("spotify:artist:{id}");
        let releases = page.albums.values().flat_map(|list| &list.items).chain(
            app.artist_profile(&uri)
                .into_iter()
                .flat_map(|p| p.ranked_releases.iter()),
        );
        let name = page
            .top_tracks
            .get()
            .into_iter()
            .flat_map(|popular| &popular.items)
            .filter_map(|item| match item {
                crate::api::models::PlayableItem::Track(track) => Some(track.artists.iter()),
                crate::api::models::PlayableItem::Episode(_) => None,
            })
            .flatten()
            .chain(releases.flat_map(|album| &album.artists))
            .find(|credit| credit.id.as_deref() == Some(id) && !credit.name.trim().is_empty())
            .map(|credit| credit.name.clone())
            .unwrap_or_default();
        fallback = Artist {
            id: id.to_owned(),
            uri,
            name,
            ..Default::default()
        };
        &fallback
    };
    let offline = !app.network_reachable || app.offline;
    if !artist.name.is_empty() {
        artist_hero(
            app,
            ui,
            artist,
            preview.as_deref().filter(|_| details.is_some()),
            wash,
        );
        if offline && details.is_none() {
            ui.add_enabled_ui(false, |ui| artist_actions(app, ui, artist));
        } else {
            artist_actions(app, ui, artist);
        }
    } else {
        ui.add_space(16.0);
    }
    if offline && details.is_none() {
        theme::subtle(ui, &palette, &gettext(locale, "You're offline"));
    } else if let Loadable::Failed(error) = &page.artist {
        if page.header_retry_at.is_some() {
            let note = if locale == Locale::Russian {
                "Spotify ограничил запросы. Повторим загрузку профиля автоматически."
            } else {
                "Spotify limited requests. We’ll retry loading this profile automatically."
            };
            ui.add(
                egui::Label::new(
                    egui::RichText::new(note)
                        .size(13.0)
                        .color(palette.secondary),
                )
                .wrap(),
            );
        } else {
            section_error(ui, app, error, || Action::RetryArtistHeader(id.to_owned()));
        }
        ui.add_space(12.0);
    }
    if !offline || details.is_some() || page.top_tracks.get().is_some() || !page.albums.is_empty() {
        // A single overview supplies the profile, play counts and upcoming release.
        app.queue_artist_overview(&artist.uri);
        let liked_by_artist = if artist.name.is_empty() {
            0
        } else {
            let liked = &app.library.liked;
            page.view.liked_count(
                liked.revision,
                &liked.items,
                |revision| app.liked_view_extends(revision),
                |item| super::collection::liked_artist_credit(&item.track, id).is_some(),
            )
        };
        let render_popular_tracks = |app: &mut App, ui: &mut egui::Ui| {
            widgets::shelf_heading(ui, &palette, &gettext(locale, "Popular"));
            ui.add_space(4.0);
            match &page.top_tracks {
                Loadable::Loaded(popular) if !popular.items.is_empty() => {
                    let tracks = &popular.items;
                    let limit = if page.show_all_top { tracks.len() } else { 5 };
                    let show_plays = app.has_play_counts(&artist.uri);
                    let render_top = |ui: &mut egui::Ui, app: &mut App| {
                        for (index, item) in tracks.iter().take(limit).enumerate() {
                            widgets::track_row(
                                ui,
                                app,
                                TrackRow {
                                    index,
                                    number: Some(index + 1),
                                    item,
                                    context: &popular.context,
                                    show_cover: !app.settings.tracklist_compact,
                                    show_album: false,
                                    added_at: None,
                                    added_by: None,
                                    show_added_by: false,
                                    show_plays,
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
                    };
                    if !app.network_reachable {
                        ui.add_enabled_ui(false, |ui| {
                            ui.multiply_opacity(0.55);
                            render_top(ui, app);
                        });
                    } else {
                        render_top(ui, app);
                    }
                    if tracks.len() > 5 {
                        ui.add_space(6.0);
                        if theme::soft_button(
                            ui,
                            &palette,
                            None,
                            &if page.show_all_top {
                                gettext(locale, "Show less")
                            } else {
                                gettext(locale, "See more")
                            },
                            false,
                        )
                        .clicked()
                        {
                            app.actions.push(Action::ToggleShowAllTop(id.to_string()));
                        }
                    }
                }
                Loadable::Loaded(_) => {
                    theme::subtle(ui, &palette, &gettext(locale, "No popular songs to show."));
                }
                Loadable::Loading | Loadable::NotLoaded => {
                    widgets::skeleton_rows(ui, &palette, app.locale, app.budget, 5)
                }
                Loadable::Failed(error) => {
                    section_error(ui, app, error, || {
                        Action::RetryArtistTopTracks(id.to_owned())
                    });
                }
            }
        };

        let pick = app.artist_profile(&artist.uri).and_then(|p| p.pick.clone());
        let has_side = liked_by_artist > 0 || pick.is_some();
        let sidebar = |app: &mut App, ui: &mut egui::Ui| {
            if liked_by_artist > 0 {
                artist_liked_card(app, ui, id, artist, liked_by_artist);
            }
            if let Some(pick) = pick.as_deref() {
                if liked_by_artist > 0 {
                    ui.add_space(16.0);
                }
                artist_pick_card(app, ui, pick);
            }
        };
        if has_side && ui.available_width() >= 900.0 {
            let total_w = ui.available_width();
            // At a 1690-point viewport the second column starts 1065 points in.
            let left_w = (total_w * 0.617).round();
            let right_w = total_w - left_w - 28.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 28.0;
                ui.vertical(|ui| {
                    ui.set_width(left_w);
                    render_popular_tracks(app, ui);
                });
                ui.vertical(|ui| {
                    ui.set_width(right_w);
                    sidebar(app, ui);
                });
            });
        } else {
            render_popular_tracks(app, ui);
            if has_side {
                ui.add_space(16.0);
                sidebar(app, ui);
            }
        }
        ui.add_space(20.0);

        if let Some(upcoming) = app.artist_prereleases.get(&artist.uri).cloned()
            && upcoming.is_upcoming(jiff::Timestamp::now().as_second())
        {
            upcoming_release(app, ui, &upcoming);
            ui.add_space(32.0);
        }

        let playing_context = app.playing_context_uri();
        let card_art = app.art_px(widgets::CARD_ART);
        discography(
            app,
            ui,
            artist,
            playing_context.as_deref(),
            page.filter,
            &page.albums,
            &mut page.view,
        );
        ui.add_space(20.0);

        // Related.
        if let Loadable::Loaded(related) = &page.related
            && !related.is_empty()
        {
            let artist_label = gettext(locale, "Artist");
            let title = gettext(locale, "Fans also like");
            widgets::shelf(ui, &palette, app.locale, "related", &title, |ui| {
                for artist in related {
                    let context_here = playing_context.as_deref() == Some(artist.uri.as_str());
                    let playing_here = context_here && app.believed_playing();
                    let card = widgets::card(
                        ui,
                        app,
                        pick_image(&artist.images, card_art),
                        &artist.name,
                        &artist_label,
                        widgets::CardCover::portrait(playing_here)
                            .for_item((&artist.uri, context_here)),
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
                        ("related-artist-menu", &artist.uri),
                        |ui| widgets::context_menu_items(ui, app, &artist.uri, &artist.name, None),
                    );
                }
            });
        }
        ui.add_space(24.0);
        if let Some(concerts) = app.artist_profile(&artist.uri).map(|p| p.concerts.clone())
            && let Some(url) = concert_list(app, ui, &concerts, false)
        {
            app.actions.push(Action::OpenUrl(url));
        }
        if !artist.name.is_empty() {
            artist_about_section(app, ui, artist, &mut page.view);
        }
        artist_playlist_sections(app, ui, artist, playing_context.as_deref(), &mut page.view);
    }
    app.artist_pages.insert(id.to_string(), page);
}

fn section_error(ui: &mut egui::Ui, app: &mut App, error: &str, retry: impl FnOnce() -> Action) {
    let online = app.network_reachable && !app.offline;
    widgets::error_with_retry(ui, app, error, online.then_some(retry));
}

fn artist_playlist_sections(
    app: &mut App,
    ui: &mut egui::Ui,
    artist: &Artist,
    playing_context: Option<&str>,
    view: &mut crate::artist_view::ArtistView,
) {
    let Some(profile) = app.artist_profile(&artist.uri) else {
        return;
    };
    let palette = app.palette;
    let locale = app.locale;
    let sections = [
        (
            "artist-featured",
            gettext(locale, "Featured on"),
            profile.featured.clone(),
        ),
        (
            "artist-curated",
            gettext(locale, "Artist playlists"),
            profile.curated.clone(),
        ),
        (
            "artist-discovered",
            gettext(locale, "Discovered on"),
            profile.discovered.clone(),
        ),
    ];
    for ((key, title, shelf), expanded) in sections.into_iter().zip(&mut view.expanded_playlists) {
        let rows = shelf.rows;
        let partial = shelf.total.filter(|&total| total as usize > rows.len());
        if rows.is_empty() {
            continue;
        }
        ui.add_space(24.);
        let width = ui.available_width();
        let overflow = rows.len() as f32 * widgets::CardLayout::home(width).width() > width + 24.;
        if overflow || *expanded {
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| widgets::shelf_heading(ui, &palette, &title),
                |ui| {
                    let toggle = if *expanded {
                        gettext(locale, "Show less")
                    } else if partial.is_some() {
                        gettext(locale, "Expand")
                    } else {
                        gettext(locale, "Show all")
                    };
                    let button = theme::link(
                        ui,
                        toggle.as_ref(),
                        theme::semibold(13.0),
                        palette.secondary,
                    );
                    button.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Link,
                            true,
                            format!("{toggle} — {title}"),
                        )
                    });
                    if button.clicked() {
                        *expanded = !*expanded;
                    }
                },
            );
        } else {
            widgets::shelf_heading(ui, &palette, &title);
        }
        if let Some(total) = partial {
            let progress = gettext(locale, "Showing {loaded} of {total}")
                .replace(
                    "{loaded}",
                    &crate::util::format_count_for(locale, rows.len() as u64),
                )
                .replace(
                    "{total}",
                    &crate::util::format_count_for(locale, total.into()),
                );
            theme::subtle(ui, &palette, &progress);
        }
        ui.add_space(6.);
        let cards = |ui: &mut egui::Ui, layout: widgets::CardLayout| {
            for row in rows.iter() {
                let Some(id) = row.uri.strip_prefix("spotify:playlist:") else {
                    continue;
                };
                let here = playing_context == Some(row.uri.as_str());
                let cover = widgets::CardCover::square(here && app.believed_playing())
                    .for_item((&row.uri, here));
                let card = widgets::sized_card(
                    ui,
                    app,
                    row.cover.as_deref(),
                    &row.name,
                    &row.subtitle,
                    cover,
                    layout,
                );
                if card.play {
                    app.actions.push(if here {
                        Action::TogglePlay
                    } else {
                        Action::PlayContext {
                            uri: row.uri.clone(),
                            offset_uri: None,
                            offset_index: None,
                        }
                    });
                } else if card.clicked {
                    app.actions.push(Action::Open(Page::Playlist(id.into())));
                }
                super::card_menu::show(
                    ui,
                    &card.response,
                    ("artist-playlist-menu", key, &row.uri),
                    |ui| {
                        let actions = if let Some(full) = app.known_playlist(id) {
                            widgets::profile_card_actions(ui, app, full)
                        } else {
                            widgets::context_menu_actions(ui, app, &row.uri, &row.name, None)
                        };
                        app.actions.extend(actions);
                    },
                );
            }
        };
        if *expanded {
            ui.push_id((key, &artist.uri), |ui| {
                widgets::CardLayout::section_grid(ui, cards)
            });
        } else {
            widgets::paged_cards(
                ui,
                &palette,
                locale,
                key,
                Some(egui::Id::unique((key, &artist.uri))),
                cards,
            );
        }
    }
}

fn release_card(
    ui: &mut egui::Ui,
    app: &mut App,
    album: &Album,
    playing_context: Option<&str>,
    layout: widgets::CardLayout,
) {
    let year = album.year().unwrap_or_default();
    let subtitle = if album.album_group.is_none() && album.album_type.is_none() {
        year.to_owned()
    } else {
        format!("{year} • {}", app.album_kind_label(album))
    };
    let context_here = playing_context == Some(album.uri.as_str());
    let playing_here = context_here && app.believed_playing();
    let card = widgets::sized_card(
        ui,
        app,
        pick_image(&album.images, app.art_px(layout.art())),
        &album.name,
        subtitle.trim_start_matches(" • "),
        widgets::CardCover::square(playing_here).for_item((&album.uri, context_here)),
        layout,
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
    super::card_menu::show(ui, &card.response, ("discography-menu", &album.uri), |ui| {
        widgets::context_menu_items(ui, app, &album.uri, &album.name, None)
    });
}

fn discography(
    app: &mut App,
    ui: &mut egui::Ui,
    artist: &Artist,
    playing_context: Option<&str>,
    filter: DiscographyFilter,
    lists: &std::collections::HashMap<String, crate::model::PagedList<Album>>,
    view: &mut crate::artist_view::ArtistView,
) {
    let palette = app.palette;
    let locale = app.locale;
    let id = artist.id.as_str();
    let ranked = app
        .artist_profile(&artist.uri)
        .filter(|profile| !profile.ranked_releases.is_empty())
        .map(|profile| profile.ranked_releases.clone());
    let expanded = view.expanded_releases;
    let heading = if expanded {
        gettext(locale, "Discography")
    } else {
        gettext(locale, "Music")
    };
    let toggle = if expanded {
        gettext(locale, "Show less")
    } else {
        gettext(locale, "Show all")
    };
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            widgets::shelf_heading(ui, &palette, &heading);
        },
        |ui| {
            let button = theme::link(
                ui,
                toggle.as_ref(),
                theme::semibold(13.0),
                palette.secondary,
            );
            button.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Link, true, format!("{toggle} — {heading}"))
            });
            if button.clicked() {
                view.expanded_releases = !expanded;
                view.discography_size = None;
            }
        },
    );
    ui.add_space(6.0);
    // Keep an active compilation or guest appearance filter reachable on collapse.
    let categories = if expanded
        || matches!(
            filter,
            DiscographyFilter::Compilations | DiscographyFilter::AppearsOn
        ) {
        &DiscographyFilter::ALL[..]
    } else {
        &DiscographyFilter::ALL[..3]
    };
    let labels: Vec<_> = categories
        .iter()
        .map(|&f| {
            let label = if !expanded && ranked.is_some() && f == DiscographyFilter::All {
                gettext(locale, "Popular releases")
            } else {
                f.label(locale)
            };
            (f, label)
        })
        .collect();
    let options: Vec<_> = labels
        .iter()
        .map(|(f, label)| (*f, label.as_ref()))
        .collect();
    if let Some(selected) = widgets::chips(ui, &palette, &options, filter)
        && selected != filter
    {
        app.actions.push(Action::SetDiscographyFilter {
            artist_id: id.to_string(),
            filter: selected,
        });
    }
    ui.add_space(10.0);
    if !expanded
        && filter == DiscographyFilter::All
        && let Some(ranked) = ranked
    {
        let row = ui.scope(|ui| {
            widgets::paged_cards(
                ui,
                &palette,
                locale,
                "artist-releases",
                Some(egui::Id::unique(("artist-release-owner", id, "ranked"))),
                |ui, layout| {
                    for album in ranked.iter() {
                        release_card(ui, app, album, playing_context, layout);
                    }
                },
            );
        });
        view.discography_size = Some((row.response.rect.height(), ranked.len()));
        return;
    }
    let list = lists.get(filter.groups());
    let loading = list.is_none_or(|list| !list.loaded_once && list.error.is_none());
    let previous = view.discography_size;
    let discography = ui.scope(|ui| {
        if loading {
            ui.set_min_height(previous.map_or(0.0, |(height, _)| height));
        }
        match list {
            Some(list) if !loading => {
                let albums = view.albums(
                    filter.groups(),
                    list.revision,
                    list.items.iter().map(|album| album.id.as_str()),
                );
                // Keep the overview cheap when a user collapses a long paginated grid.
                let albums = if expanded {
                    albums
                } else {
                    &albums[..albums.len().min(10)]
                };
                let cards = |ui: &mut egui::Ui, layout: widgets::CardLayout| {
                    for &index in albums {
                        release_card(ui, app, &list.items[index], playing_context, layout);
                    }
                };
                if !albums.is_empty() {
                    if expanded {
                        widgets::CardLayout::section_grid(ui, cards);
                    } else {
                        widgets::paged_cards(
                            ui,
                            &palette,
                            locale,
                            "artist-releases",
                            Some(egui::Id::unique((
                                "artist-release-owner",
                                id,
                                filter.groups(),
                            ))),
                            cards,
                        );
                    }
                }
                if list.loading {
                    widgets::loading_row(ui, &palette, app.locale);
                } else if let Some(error) = &list.error {
                    widgets::error_with_retry(
                        ui,
                        app,
                        error,
                        list.can_load_more()
                            .then_some(|| Action::LoadMoreArtistAlbums(id.to_string())),
                    );
                } else if list.items.is_empty() {
                    theme::subtle(ui, &palette, &gettext(locale, "Nothing in this category."));
                } else if expanded && list.can_load_more() {
                    ui.add_space(8.0);
                    if theme::soft_button(ui, &palette, None, &gettext(locale, "Load more"), false)
                        .clicked()
                    {
                        app.actions
                            .push(Action::LoadMoreArtistAlbums(id.to_string()));
                    }
                }
                albums.len()
            }
            _ => {
                let count = previous.map_or(6, |(_, count)| count.max(1));

                if !expanded {
                    let cols = (ui.available_width()
                        / widgets::CardLayout::home(ui.available_width()).width())
                    .floor()
                    .max(1.0) as usize;
                    ui.horizontal(|ui| {
                        widgets::skeleton_cards(ui, &palette, locale, cols.min(count), false)
                    });
                } else {
                    widgets::grid(ui, |ui| {
                        widgets::skeleton_cards_filling(
                            ui,
                            &palette,
                            locale,
                            count,
                            false,
                            previous.map_or(0.0, |(height, _)| height),
                        )
                    });
                }
                count
            }
        }
    });
    if !loading {
        view.discography_size = Some((discography.response.rect.height(), discography.inner));
    }
}

fn upcoming_release(
    app: &mut App,
    ui: &mut egui::Ui,
    release: &crate::prerelease::UpcomingRelease,
) {
    let palette = app.palette;
    let heading = gettext(app.locale, "Release countdown");
    widgets::shelf_heading(ui, &palette, &heading);
    ui.add_space(12.0);
    let album_label = gettext(app.locale, "Album");
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(440.0), 96.0),
        egui::Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            ui.is_enabled(),
            format!("{heading}: {}", release.name),
        )
    });
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    ui.painter().rect_filled(
        rect,
        theme::RADIUS as f32,
        if response.hovered() || response.has_focus() {
            palette.surface_hover
        } else {
            egui::Color32::TRANSPARENT
        },
    );
    let cover = egui::Rect::from_min_size(rect.min + egui::vec2(0.0, 4.0), egui::Vec2::splat(88.0));
    widgets::paint_cover(
        ui,
        &palette,
        pick_image(&release.images, app.art_px(88.0)),
        cover,
        4.0,
        Icon::Music,
        Some(app.backend.art()),
    );
    let left = cover.right() + 12.0;
    let right = rect.right() - 12.0;
    for (text, y, font, color) in [
        (
            release.name.as_str(),
            28.0,
            theme::semibold(16.0),
            palette.text,
        ),
        (
            album_label.as_ref(),
            52.0,
            theme::regular(13.0),
            palette.secondary,
        ),
    ] {
        let galley = widgets::ellipsized(ui, text, font, color, (right - left).max(1.0), 1);
        let x = if galley.job.halign == egui::Align::RIGHT {
            right
        } else {
            left
        };
        ui.painter()
            .galley(egui::pos2(x, rect.top() + y), galley, color);
    }
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(&release.name)
        .clicked()
    {
        app.actions.push(Action::OpenLink(release.uri.clone()));
    }
}

fn artist_hero(
    app: &mut App,
    ui: &mut egui::Ui,
    artist: &Artist,
    preview: Option<&Artist>,
    wash: Option<super::Wash>,
) {
    let palette = app.palette;
    let locale = app.locale;
    let listeners = app.play_counts.get(&artist.uri).copied();
    let images = hero_images(
        &artist.images,
        preview.map(|artist| artist.images.as_slice()),
        false,
        HeroArt::of(app),
    );
    let wide_header = app.artist_headers.get(&artist.uri).cloned();
    let url = wide_header.as_deref().or(images.image).or(images.previous);
    // Use the wide landscape hero banner whenever Pathfinder returned a
    // dedicated `headerImage`, or when the primary artist image is landscape.
    let is_wide_banner = wide_header.is_some()
        || artist
            .images
            .first()
            .and_then(|img| Some((img.width? as f32, img.height? as f32)))
            .is_some_and(|(w, h)| h > 0.0 && w / h > 1.35);

    let pad = widgets::PAGE_PADDING;
    let inner_w = ui.available_width();
    let side = (inner_w * 0.32).clamp(76.0, 188.0).round();
    let height = if is_wide_banner {
        widgets::banner_height(ui, 208.0)
    } else {
        (side + 48.0).max(184.0)
    };
    let (alloc_rect, _) = ui.allocate_exact_size(egui::vec2(inner_w, height), egui::Sense::hover());
    // Keep the text aligned with the track list and let the banner fill the panel.
    let rect = egui::Rect::from_min_max(
        egui::pos2(alloc_rect.left() - pad, alloc_rect.top() - 12.0),
        egui::pos2(alloc_rect.right() + pad, alloc_rect.bottom()),
    );
    if is_wide_banner {
        widgets::paint_banner(app, ui, rect, url, widgets::Banner::Artist, wash);
    }

    // Portraits share the page gradient so the color continues behind the actions.
    let text_left = if is_wide_banner {
        rect.left() + pad
    } else {
        let avatar_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left() + pad, rect.bottom() - 24.0 - side),
            egui::Vec2::splat(side),
        );
        ui.painter().add(
            egui::epaint::Shadow {
                offset: [0, 8],
                blur: 28,
                spread: 0,
                color: egui::Color32::from_black_alpha(if palette.dark { 130 } else { 55 }),
            }
            .as_shape(avatar_rect, egui::CornerRadius::same((side * 0.5) as u8)),
        );
        widgets::paint_cover(
            ui,
            &palette,
            url,
            avatar_rect,
            side * 0.5,
            Icon::User,
            Some(app.backend.art()),
        );
        avatar_rect.right() + if inner_w < 500.0 { 16.0 } else { 24.0 }
    };

    // Keep text high-contrast on both dark wide photo banners and light-theme gradient headers.
    let hero_fg = if is_wide_banner {
        egui::Color32::WHITE
    } else {
        palette.text
    };
    let hero_sub = if is_wide_banner {
        egui::Color32::from_white_alpha(230)
    } else {
        palette.secondary
    };
    let max_title_w = (rect.right() - pad - text_left).max(1.0);

    // Anchor the metadata to the portrait baseline and lay out the title above it.
    let tall_banner = is_wide_banner && height >= 340.0;
    let mut y = rect.bottom() - if tall_banner { 31.0 } else { 24.0 };
    let stats = if is_wide_banner && let Some(count) = listeners {
        banner_listeners_text(locale, count)
    } else {
        artist_byline(locale, artist, listeners)
            .into_iter()
            .map(|(value, _)| value)
            .collect::<Vec<_>>()
            .join("  •  ")
    };
    if !stats.is_empty() {
        let galley = widgets::ellipsized(
            ui,
            &stats,
            theme::medium(if max_title_w < 420.0 { 13.0 } else { 14.0 }),
            hero_sub,
            max_title_w,
            2,
        );
        y -= galley.size().y;
        if galley.elided || is_wide_banner && listeners.is_some() {
            let detail = if is_wide_banner && let Some(count) = listeners {
                monthly_listeners_text(locale, count)
            } else {
                stats
            };
            let response = ui.interact(
                egui::Rect::from_min_size(egui::pos2(text_left, y), galley.size()),
                ui.scope_id().with("artist-stats"),
                egui::Sense::hover(),
            );
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &detail));
            response.on_hover_text(detail);
        }
        ui.painter()
            .galley(egui::pos2(text_left, y), galley, hero_sub);
        y -= if tall_banner { 12.0 } else { 10.0 };
    }

    let verified = app.artist_profile(&artist.uri).is_some_and(|p| p.verified);
    if verified {
        let label = gettext(locale, "Verified by Spotify");
        let text = widgets::ellipsized(
            ui,
            &label,
            theme::bold(13.5),
            hero_fg,
            (max_title_w - 28.0).max(1.0),
            1,
        );
        y -= 24.0;
        let width = (28.0 + text.size().x).min(max_title_w);
        let area = egui::Rect::from_min_size(egui::pos2(text_left, y), egui::vec2(width, 24.0));
        let button = ui
            .interact(
                area,
                ui.scope_id().with(("verification", &artist.uri)),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        button.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Link, ui.is_enabled(), label.as_ref())
        });
        theme::focus_ring(ui, &button);
        let symbol = egui::Rect::from_min_size(area.min, egui::Vec2::splat(24.0));
        paint_verification(ui, symbol, palette.dark || is_wide_banner);
        if max_title_w > 28.0 {
            let at = egui::pos2(text_left + 28.0, area.center().y - text.size().y * 0.5);
            if button.hovered() || button.has_focus() {
                ui.painter().hline(
                    at.x..=at.x + text.size().x,
                    at.y + text.size().y,
                    egui::Stroke::new(1.0, hero_fg),
                );
            }
            ui.painter().galley(at, text, hero_fg);
        }
        if button.on_hover_text(label).clicked() {
            app.actions.push(Action::OpenUrl(VERIFICATION_HELP.into()));
        }
        y -= if tall_banner { 2.0 } else { 8.0 };
    }

    let sizes = [96.0, 80.0, 68.0, 56.0, 44.0, 34.0, 26.0, 22.0];
    let start = if height < 200.0 {
        4
    } else if height < 226.0 {
        3
    } else if height < 340.0 {
        2
    } else if height < 440.0 {
        1
    } else {
        0
    };
    let title_galley = super::collection::hero_title(
        ui,
        &artist.name,
        hero_fg,
        max_title_w,
        &sizes[start..],
        20.0,
    );
    y -= title_galley.size().y;
    let title_pos = egui::pos2(text_left, y) - title_galley.rect.min.to_vec2();
    let title = ui.interact(
        egui::Rect::from_min_size(egui::pos2(text_left, y), title_galley.size()),
        ui.scope_id().with("artist-title"),
        egui::Sense::hover(),
    );
    title.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), &artist.name)
    });
    if title_galley.elided || title_galley.text() != artist.name {
        title.on_hover_text(&artist.name);
    }
    ui.painter().galley(title_pos, title_galley, hero_fg);
    y -= 10.0;

    if !verified {
        let label = widgets::ellipsized(
            ui,
            &gettext(locale, "Artist"),
            theme::semibold(13.5),
            hero_fg,
            max_title_w,
            1,
        );
        ui.painter()
            .galley(egui::pos2(text_left, y - label.size().y), label, hero_fg);
    }

    ui.add_space(16.0);
}

pub(super) const VERIFICATION_HELP: &str =
    "https://support.spotify.com/article/verified-by-spotify/";

pub(super) fn paint_verification(ui: &egui::Ui, rect: egui::Rect, dark: bool) {
    let color = if dark {
        egui::Color32::from_rgb(196, 241, 206)
    } else {
        egui::Color32::from_rgb(0, 104, 49)
    };
    theme::paint_icon(ui, Icon::BadgeCheck, rect, rect.height(), color);
}

fn banner_listeners_text(locale: Locale, total: u64) -> String {
    if total < 1_000_000 || !matches!(locale, Locale::Russian | Locale::English) {
        return monthly_listeners_text(locale, total);
    }
    let tenths = total / 100_000 + u64::from(total % 100_000 >= 50_000);
    let whole = tenths / 10;
    let fraction = tenths % 10;
    let decimal = if locale == Locale::Russian { ',' } else { '.' };
    let number = if fraction == 0 {
        whole.to_string()
    } else {
        format!("{whole}{decimal}{fraction}")
    };
    let suffix = if locale == Locale::Russian {
        " млн"
    } else {
        "M"
    };
    // The unit determines the grammatical form even when the exact
    // audience happens to end in one (e.g. 1,000,001).
    ngettext(
        locale,
        "{count} monthly listener",
        "{count} monthly listeners",
        1_000_000,
    )
    .replace("{count}", &format!("{number}{suffix}"))
}

pub(super) fn monthly_listeners_text(locale: Locale, total: u64) -> String {
    ngettext(
        locale,
        // Translators: {count} is the number of people who listened to an artist in the last 28 days.
        "{count} monthly listener",
        "{count} monthly listeners",
        u32::try_from(total).unwrap_or(u32::MAX),
    )
    .replace("{count}", &util::format_count_for(locale, total))
}

pub(super) fn followers_text(locale: Locale, total: u64) -> String {
    ngettext(
        locale,
        // Translators: {count} is the number of people who follow an artist.
        "{count} follower",
        "{count} followers",
        u32::try_from(total).unwrap_or(u32::MAX),
    )
    .replace("{count}", &util::format_count_for(locale, total))
}

/// Monthly listeners, which Spotify's playback session reads with the
/// popular songs' play counts, then followers and genres.
fn artist_byline(
    locale: Locale,
    artist: &Artist,
    monthly_listeners: Option<u64>,
) -> Vec<(String, Option<Page>)> {
    let mut byline = Vec::new();
    if let Some(listeners) = monthly_listeners {
        byline.push((monthly_listeners_text(locale, listeners), None));
    }
    if let Some(followers) = &artist.followers {
        byline.push((followers_text(locale, followers.total), None));
    }
    if !artist.genres.is_empty() {
        byline.push((
            artist
                .genres
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
            None,
        ));
    }
    byline
}

fn artist_actions(app: &mut App, ui: &mut egui::Ui, artist: &Artist) {
    let palette = app.palette;
    let locale = app.locale;
    let following = app.is_saved(&artist.uri).unwrap_or(false);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        if app.play_pending(&artist.uri) {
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
            &gettext(locale, "Play"),
        )
        .clicked()
        {
            app.actions.push(Action::PlayContext {
                uri: artist.uri.clone(),
                offset_uri: None,
                offset_index: None,
            });
        }
        if ui.available_width() >= 300.0 {
            super::collection::shuffle_button(app, ui);
        }
        if theme::pill_button(
            ui,
            &palette,
            &if following {
                pgettext(locale, "artist", "Following")
            } else {
                pgettext(locale, "artist", "Follow")
            },
            false,
        )
        .clicked()
        {
            app.actions.push(Action::ToggleSaved(artist.uri.clone()));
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
            widgets::context_menu_items(ui, app, &artist.uri, &artist.name, None)
        });
    });
    ui.add_space(20.0);
}

/// Artist and Now Playing share the same overview and date handling.
/// Only a local, fixed-host link can leave this widget.
pub(super) fn concert_list(
    app: &App,
    ui: &mut egui::Ui,
    concerts: &[crate::session_reads::Concert],
    panel: bool,
) -> Option<String> {
    if concerts.is_empty() {
        return None;
    }
    let now = jiff::Timestamp::now();
    let first = concerts.partition_point(|event| event.start <= now);
    let events = &concerts[first..];
    if events.is_empty() {
        return None;
    }
    let palette = app.palette;
    let mut open = None;
    let frame = if panel {
        egui::Frame::new()
            .fill(palette.surface)
            .corner_radius(8)
            .inner_margin(16)
    } else {
        egui::Frame::NONE
    };
    frame.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.set_width(ui.available_width());
        let title = gettext(app.locale, "On tour");
        if panel {
            theme::text(ui, title, theme::bold(16.0), palette.text);
        } else {
            widgets::shelf_heading(ui, &palette, &title);
        }
        let events = &events[..events.len().min(if panel { 2 } else { 6 })];
        let available = ui.available_width();
        let columns = if panel {
            1
        } else {
            ((available / 320.0) as usize).clamp(1, 3).min(events.len())
        };
        let row_height = 70.0;
        let gap = 12.0;
        let width = (available + gap) / columns as f32 - gap;
        let rows = events.len().div_ceil(columns);
        let grid = ui
            .allocate_space(egui::vec2(
                available,
                (row_height + gap) * rows as f32 - gap,
            ))
            .1;
        for (index, event) in events.iter().enumerate() {
            let offset = egui::vec2(
                (index % columns) as f32 * (width + gap),
                (index / columns) as f32 * (row_height + gap),
            );
            let row = egui::Rect::from_min_size(grid.min + offset, egui::vec2(width, row_height));
            if !ui.is_rect_visible(row) {
                continue;
            }
            let date = event.date.to_string();
            let full = util::format_date(app.locale, &date);
            let name = format!("{} · {} · {}", event.city, event.venue, full);
            let response = ui.interact(
                row,
                ui.make_persistent_id(("tour-date", &event.id)),
                egui::Sense::click(),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Link, ui.is_enabled(), &name)
            });
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(row, 6, palette.surface_hover);
            }
            let square = egui::Rect::from_center_size(
                row.left_center() + egui::vec2(34.0, 0.0),
                egui::Vec2::splat(52.0),
            );
            ui.painter().rect_filled(square, 5, palette.window);
            let month = util::short_month(app.locale, &date[5..7]).unwrap_or_default();
            let month = widgets::ellipsized(ui, &month, theme::bold(12.0), palette.text, 48.0, 1);
            ui.painter().galley(
                square.center() - egui::vec2(month.size().x / 2.0, 21.0),
                month,
                palette.text,
            );
            ui.painter().text(
                square.center() + egui::vec2(0.0, 7.0),
                egui::Align2::CENTER_CENTER,
                event.date.day(),
                theme::bold(21.0),
                palette.text,
            );
            let area = row
                .with_min_x(square.right() + 12.0)
                .with_max_x(row.right() - 6.0);
            let mut labels = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(area)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            labels.set_clip_rect(ui.clip_rect().intersect(area));
            labels.spacing_mut().item_spacing.y = 1.0;
            labels.add_space(5.0);
            theme::text(&mut labels, &event.city, theme::bold(15.0), palette.text);
            theme::text(
                &mut labels,
                &event.venue,
                theme::regular(14.0),
                palette.secondary,
            );
            theme::text(&mut labels, &full, theme::regular(13.0), palette.secondary);
            theme::focus_ring(ui, &response);
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(name)
                .clicked()
            {
                open = Some(format!("https://open.spotify.com/concert/{}", event.id));
            }
        }
    });
    if !panel {
        ui.add_space(24.0);
    }
    open
}

fn artist_pick_card(app: &mut App, ui: &mut egui::Ui, pick: &crate::session_reads::ArtistPick) {
    let palette = app.palette;
    let heading = gettext(app.locale, "Artist’s pick");
    widgets::shelf_heading(ui, &palette, &heading);
    ui.add_space(10.0);
    let kind = if pick.playlist {
        gettext(app.locale, "Playlist")
    } else {
        gettext(app.locale, "Album")
    };
    let width = ui.available_width().clamp(1.0, 480.0);
    let response = ui
        .scope_builder(
            egui::UiBuilder::new()
                .id_salt(("artist-pick", pick.playlist, &pick.id))
                .sense(egui::Sense::click()),
            |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if width >= 176.0 {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::Vec2::splat(76.0), egui::Sense::hover());
                        widgets::paint_cover(
                            ui,
                            &palette,
                            pick.image.as_deref(),
                            rect,
                            5.0,
                            Icon::Music,
                            Some(app.backend.art()),
                        );
                    }
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        if let Some(comment) = &pick.comment {
                            theme::text(ui, comment, theme::regular(13.0), palette.secondary);
                        }
                        theme::text(ui, &pick.title, theme::bold(16.0), palette.text);
                        theme::subtle(ui, &palette, &kind);
                    });
                });
            },
        )
        .response;
    let label = format!("{heading}, {}, {kind}", pick.title);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, ui.is_enabled(), &label));
    theme::focus_ring(ui, &response);
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
        .clicked()
    {
        app.actions.push(Action::Open(if pick.playlist {
            Page::Playlist(pick.id.clone())
        } else {
            Page::Album(pick.id.clone())
        }));
    }
}

fn artist_liked_card(
    app: &mut App,
    ui: &mut egui::Ui,
    id: &str,
    artist: &Artist,
    liked_count: usize,
) {
    let palette = app.palette;
    let heading = if app.locale == Locale::Russian {
        "Тебе понравилось".into()
    } else {
        gettext(app.locale, "Liked Songs")
    };
    widgets::shelf_heading(ui, &palette, &heading);
    ui.add_space(10.0);
    let count_text = super::collection::song_count(app.locale, liked_count as u32);
    let by_text = gettext(app.locale, "By {owner}").replace("{owner}", &artist.name);

    let row = ui.horizontal(|ui| {
        let (art_rect, _) = ui.allocate_exact_size(egui::Vec2::splat(76.0), egui::Sense::hover());
        let art_url = pick_image(&artist.images, app.art_px(76.0));
        widgets::paint_cover(
            ui,
            &palette,
            art_url,
            art_rect,
            art_rect.width() * 0.5,
            Icon::User,
            Some(app.backend.art()),
        );
        // Green circular heart badge in bottom-right corner, matching Spotify Desktop.
        let badge_center = egui::pos2(art_rect.max.x - 12.0, art_rect.max.y - 12.0);
        ui.painter()
            .circle_filled(badge_center, 14.0, palette.accent);
        ui.painter()
            .circle_stroke(badge_center, 14.0, egui::Stroke::new(2.0, palette.panel));
        theme::paint_icon(
            ui,
            Icon::HeartFilled,
            egui::Rect::from_center_size(badge_center, egui::Vec2::splat(20.0)),
            13.0,
            egui::Color32::WHITE,
        );

        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.add_space(14.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            theme::text(ui, &count_text, theme::bold(15.0), palette.text);
            theme::text(ui, &by_text, theme::regular(13.0), palette.secondary);
        });
    });

    let resp = row.response.interact(egui::Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            ui.is_enabled(),
            format!("{heading}, {by_text}, {count_text}"),
        )
    });
    theme::focus_ring(ui, &resp);
    if resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        app.actions
            .push(Action::Open(Page::LikedByArtist(id.to_owned())));
    }
}

fn artist_about_section(
    app: &mut App,
    ui: &mut egui::Ui,
    artist: &Artist,
    view: &mut crate::artist_view::ArtistView,
) {
    let details = app.artist_profile(&artist.uri);
    let products = details.map(|p| p.merch.clone()).unwrap_or_default();
    let has_about = details.is_some_and(|p| {
        p.biography.is_some()
            || p.world_rank.is_some()
            || !p.gallery.is_empty()
            || !p.top_cities.is_empty()
            || p.followers.is_some_and(|n| n > 0)
    }) || app.play_counts.contains_key(&artist.uri)
        || artist.followers.as_ref().is_some_and(|f| f.total > 0)
        || !artist.genres.is_empty();
    let width = ui.available_width();
    if has_about && !products.is_empty() && width >= 1060.0 {
        let photo_width = ((width - 24.0) * 0.6).min(834.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            ui.vertical(|ui| {
                ui.set_width(photo_width);
                artist_photo(app, ui, artist, view);
            });
            ui.vertical(|ui| {
                ui.set_width(width - photo_width - 24.0);
                artist_store(app, ui, &products);
            });
        });
    } else {
        if has_about {
            artist_photo(app, ui, artist, view);
        }
        if !products.is_empty() {
            if has_about {
                ui.add_space(24.0);
            }
            artist_store(app, ui, &products);
        }
    }
}

fn artist_photo(
    app: &App,
    ui: &mut egui::Ui,
    artist: &Artist,
    view: &mut crate::artist_view::ArtistView,
) {
    let expanded = &mut view.expanded_biography;
    let palette = app.palette;
    let heading = gettext(app.locale, "About the artist");
    let profile = app.artist_profile(&artist.uri);
    let photos = profile.map(|p| p.gallery.as_ref()).unwrap_or_default();
    if view.photo_index >= photos.len() {
        view.photo_index = 0;
    }
    if photos.len() > 1 {
        ui.push_id(("artist-gallery", &artist.uri), |ui| {
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| widgets::shelf_heading(ui, &palette, &heading),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let step = |ui: &mut egui::Ui, icon, label: &str| {
                        theme::icon_button(ui, icon, 20.0, palette.secondary, palette.text, label)
                            .clicked()
                    };
                    if step(ui, Icon::ChevronRight, &gettext(app.locale, "Next")) {
                        view.photo_index = (view.photo_index + 1) % photos.len();
                    }
                    theme::subtle(
                        ui,
                        &palette,
                        &format!("{} / {}", view.photo_index + 1, photos.len()),
                    );
                    if step(ui, Icon::ChevronLeft, &gettext(app.locale, "Previous")) {
                        view.photo_index = (view.photo_index + photos.len() - 1) % photos.len();
                    }
                },
            );
        });
    } else {
        widgets::shelf_heading(ui, &palette, &heading);
    }
    ui.add_space(12.0);
    let bio = profile.and_then(|p| p.biography.as_deref());
    let rank = profile.and_then(|p| p.world_rank);
    let cities = profile.map(|p| p.top_cities.as_ref()).unwrap_or_default();
    let followers = profile
        .and_then(|p| p.followers)
        .or_else(|| artist.followers.as_ref().map(|f| f.total))
        .filter(|&n| n > 0);
    let expandable = bio.is_some() || !cities.is_empty();
    let width = ui.available_width().clamp(1.0, 900.0);
    let inset = (width * 0.05).clamp(12.0, 40.0);
    let text_width = (width - 2.0 * inset).clamp(1.0, 580.0);
    let height = (width * 0.618).max(240.0);
    let sense = if expandable {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    if ui.is_rect_visible(rect) {
        let audience = app
            .play_counts
            .get(&artist.uri)
            .map(|&n| monthly_listeners_text(app.locale, n))
            .or_else(|| followers.map(|n| followers_text(app.locale, n)));
        let picture = photos
            .get(view.photo_index)
            .map(String::as_str)
            .or_else(|| app.artist_headers.get(&artist.uri).map(String::as_str))
            .or_else(|| pick_image(&artist.images, app.art_px(width)));
        widgets::paint_cover(
            ui,
            &palette,
            picture,
            rect,
            8.0,
            Icon::User,
            Some(app.backend.art()),
        );
        let mut shade = rect;
        shade.min.y += height * 0.22;
        widgets::cover_shade(ui, shade, egui::Align::BOTTOM, 224);
        theme::focus_ring(ui, &response);
        if response.has_focus() || (response.hovered() && expandable) {
            ui.painter()
                .rect_filled(rect, 8, egui::Color32::from_white_alpha(12));
        }
        let world = gettext(app.locale, "worldwide");
        if let Some(place) = rank.filter(|_| text_width >= 64.0) {
            let diameter = (width * 0.14).clamp(64.0, 80.0).min(text_width);
            let center = rect.right_top() + egui::vec2(-1.0, 1.0) * (inset + diameter * 0.5);
            let white = egui::Color32::WHITE;
            let number = format!("#{place}");
            let fit = (diameter * 1.3 / number.len() as f32).min(diameter * 0.31);
            ui.painter().circle_filled(
                center,
                diameter / 2.0,
                egui::Color32::from_rgb(13, 114, 234),
            );
            ui.painter().text(
                center - egui::vec2(0.0, 5.0),
                egui::Align2::CENTER_CENTER,
                number,
                theme::bold(fit),
                white,
            );
            let label = widgets::ellipsized(
                ui,
                &world,
                theme::bold(diameter * 0.14),
                white,
                diameter * 0.86,
                1,
            );
            ui.painter().galley(
                center + egui::vec2(-label.size().x * 0.5, diameter * 0.09),
                label,
                white,
            );
        }
        let genres = || {
            artist
                .genres
                .iter()
                .take(4)
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" • ")
        };
        let mut bottom = rect.bottom() - inset;
        let mut paint = |text: &str, font, rows| {
            let line = widgets::ellipsized(ui, text, font, egui::Color32::WHITE, text_width, rows);
            let x = rect.left()
                + inset
                + if line.job.halign == egui::Align::RIGHT {
                    text_width
                } else {
                    0.0
                };
            bottom -= line.size().y;
            ui.painter()
                .galley(egui::pos2(x, bottom), line, egui::Color32::WHITE);
            bottom -= 10.0;
        };
        if !*expanded {
            if let Some(bio) = bio {
                paint(bio, theme::regular(15.5), 3);
            } else if !artist.genres.is_empty() {
                paint(&genres(), theme::regular(15.5), 2);
            }
        }
        if let Some(line) = &audience {
            paint(line, theme::bold(16.0), 1);
        }
        let toggle = if *expanded {
            gettext(app.locale, "Show less")
        } else {
            gettext(app.locale, "See more")
        };
        response.widget_info(|| {
            let mut label = heading.to_string();
            if let Some(line) = &audience {
                label.push_str(&format!(", {line}"));
            }
            if let Some(place) = rank {
                label.push_str(&format!(", #{place} {world}"));
            }
            let role = if expandable {
                label.push_str(&format!(", {toggle}"));
                egui::Role::Button
            } else {
                egui::Role::Label
            };
            egui::WidgetInfo::labeled(role, ui.is_enabled(), label)
        });
        if expandable
            && response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(toggle)
                .clicked()
        {
            *expanded = !*expanded;
        }
    }
    if *expanded && expandable {
        ui.add_space(12.0);
        if let Some(text) = bio {
            let full = crate::bidi::layout(
                ui.painter(),
                text,
                theme::regular(15.0),
                palette.text,
                width,
                usize::MAX,
                None,
            );
            ui.add(egui::Label::new(full).selectable(true));
        }
        if let Some(n) = followers
            && app.play_counts.contains_key(&artist.uri)
        {
            theme::subtle(ui, &palette, &followers_text(app.locale, n));
        }
        if !cities.is_empty() {
            ui.add_space(8.0);
            theme::section_title(ui, &palette, &gettext(app.locale, "Top cities"));
            ui.add_space(4.0);
            for city in cities {
                let count = monthly_listeners_text(app.locale, city.listeners);
                if width < 520.0 {
                    theme::text(ui, &city.name, theme::bold(15.0), palette.text);
                    theme::subtle(ui, &palette, &count);
                } else {
                    egui::Sides::new().shrink_left().show(
                        ui,
                        |ui| {
                            theme::text(ui, &city.name, theme::bold(15.0), palette.text);
                        },
                        |ui| {
                            theme::subtle(ui, &palette, &count);
                        },
                    );
                }
                ui.add_space(4.0);
            }
        }
        if !artist.genres.is_empty() {
            theme::subtle(ui, &palette, &artist.genres.join(" • "));
        }
        if theme::soft_button(ui, &palette, None, &gettext(app.locale, "Show less"), false)
            .clicked()
        {
            *expanded = false;
        }
    }
}

fn artist_store(
    app: &mut App,
    ui: &mut egui::Ui,
    products: &[crate::session_reads::ArtistProduct],
) {
    let palette = app.palette;
    widgets::shelf_heading(ui, &palette, &gettext(app.locale, "Merch"));
    ui.add_space(12.0);
    for product in products {
        let width = ui.available_width().min(440.0);
        let (row, response) = ui.allocate_exact_size(egui::vec2(width, 60.0), egui::Sense::click());
        if !ui.is_rect_visible(row) {
            continue;
        }
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Link, ui.is_enabled(), &product.name)
        });
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(row, 6, palette.surface_hover);
        }
        theme::focus_ring(ui, &response);
        let mut left = row.left();
        if let Some(url) = product.image.as_deref().filter(|_| width >= 150.0) {
            let cover =
                egui::Rect::from_min_size(row.min + egui::vec2(0.0, 6.0), egui::vec2(48.0, 48.0));
            widgets::paint_cover(
                ui,
                &palette,
                Some(url),
                cover,
                2.0,
                Icon::User,
                Some(app.backend.art()),
            );
            left += 64.0;
        }
        let lines = if product.price.is_some() { 1 } else { 2 };
        for (text, y, font, color, rows) in [
            (
                product.name.as_str(),
                8.0,
                theme::bold(15.0),
                palette.text,
                lines,
            ),
            (
                product.price.as_deref().unwrap_or_default(),
                30.0,
                theme::regular(14.0),
                palette.secondary,
                1,
            ),
        ] {
            if text.is_empty() {
                continue;
            }
            let line = widgets::ellipsized(
                ui,
                text,
                font,
                color,
                (row.right() - left - 8.0).max(1.0),
                rows,
            );
            let x = if line.job.halign == egui::Align::RIGHT {
                row.right() - 8.0
            } else {
                left
            };
            ui.painter()
                .galley(egui::pos2(x, row.top() + y), line, color);
        }
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!("{}\nshop.spotify.com", product.name))
            .clicked()
        {
            app.actions.push(Action::OpenUrl(product.url.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::Followers;

    #[test]
    fn banners_round_to_tenths_and_keep_small_audiences_exact() {
        assert_eq!(
            banner_listeners_text(Locale::Russian, 46_773_588),
            "46,8 млн слушателей за месяц"
        );
        assert_eq!(
            banner_listeners_text(Locale::English, 46_773_588),
            "46.8M monthly listeners"
        );
        assert_eq!(
            banner_listeners_text(Locale::English, 1_950_000),
            "2M monthly listeners"
        );
        assert_eq!(
            banner_listeners_text(Locale::Russian, 1),
            "1 слушатель за месяц"
        );
        assert_eq!(
            banner_listeners_text(Locale::English, 999_999),
            "999,999 monthly listeners"
        );
    }

    #[test]
    fn the_byline_leads_with_monthly_listeners_once_spotify_gives_them() {
        let artist = Artist {
            followers: Some(Followers { total: 1_200 }),
            genres: vec!["indie".into()],
            ..Artist::default()
        };
        let texts = |listeners| {
            artist_byline(Locale::English, &artist, listeners)
                .into_iter()
                .map(|(text, _)| text)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            texts(Some(8_123_456)),
            ["8,123,456 monthly listeners", "1,200 followers", "indie"]
        );
        assert_eq!(texts(None), ["1,200 followers", "indie"]);
        assert_eq!(
            monthly_listeners_text(Locale::Russian, 46_773_588),
            "46\u{a0}773\u{a0}588 слушателей за месяц"
        );
        assert_eq!(
            monthly_listeners_text(Locale::Russian, 21),
            "21 слушатель за месяц"
        );
        assert_eq!(followers_text(Locale::Russian, 22), "22 подписчика");
    }
}
