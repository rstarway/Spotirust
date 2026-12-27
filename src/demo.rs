//! Sample data for screenshots and headless rendering tests.
//!
//! Nothing here talks to Spotify: the backend is switched offline, the
//! session is marked connected, and every page is filled with plausible
//! content. Cover art comes from a public placeholder service so the artwork
//! pipeline (download, disk cache, accent colour) is exercised too.

use std::time::Instant;

#[cfg(all(windows, feature = "demo"))]
pub mod runtime;

use jiff::{SignedDuration, Timestamp};

use crate::api::models::{
    Album, Artist, ArtistRef, Context, Copyright, Device, Episode, Followers, Image, Owner,
    Page as ApiPage, PlayHistory, PlayableItem, PlaybackState, Playlist, PlaylistItem, Queue,
    ResumePoint, SavedAlbum, SavedEpisode, SavedShow, SavedTrack, SearchResults, Show, Track,
    TrackCount, User,
};
use crate::app::{App, RemoteSnapshot};
use crate::backend::AuthStatus;
use crate::model::*;

const DEMO_DISPLAY_NAME: &str = "Spotirust";

fn image(seed: u32) -> Vec<Image> {
    vec![
        Image {
            url: format!("https://picsum.photos/seed/spotifast{seed}/640/640"),
            width: Some(640),
            height: Some(640),
        },
        Image {
            url: format!("https://picsum.photos/seed/spotifast{seed}/300/300"),
            width: Some(300),
            height: Some(300),
        },
        Image {
            url: format!("https://picsum.photos/seed/spotifast{seed}/64/64"),
            width: Some(64),
            height: Some(64),
        },
    ]
}

const ARTISTS: &[&str] = &[
    "Bonobo",
    "Khruangbin",
    "Nils Frahm",
    "Little Simz",
    "Floating Points",
    "Jon Hopkins",
    "Sault",
    "Four Tet",
];

const ALBUMS: &[(&str, usize, &str)] = &[
    ("Fragments", 0, "2022"),
    ("Mordechai", 1, "2020"),
    ("All Melody", 2, "2018"),
    ("Sometimes I Might Be Introvert", 3, "2021"),
    ("Promises", 4, "2021"),
    ("Immunity", 5, "2013"),
    ("Untitled (Black Is)", 6, "2020"),
    ("There Is Love in You", 7, "2010"),
];

const TRACKS: &[&str] = &[
    "Rosewood",
    "Otomo",
    "Shadows",
    "Tides",
    "Elysian",
    "Closer",
    "Counterpart",
    "Sapien",
    "From You",
    "Day by Day",
    "Age of Phase",
    "Polyghost",
    "Time Moves Slow",
    "August 10",
    "So Rare",
    "Fugue",
    "Encores",
    "Sunlight",
    "My Friend the Forest",
    "Kaleidoscope",
];

/// Invented Hebrew and Arabic titles for `--demo-show rtl`: whole lines,
/// lines mixed with English, numbers, brackets, and punctuation.
#[cfg(feature = "demo")]
const RTL_TRACKS: &[(&str, &str, &str)] = &[
    ("שיר ישן (גרסה חיה)", "להקת הים", "גלים, 2024"),
    ("Song 12 שיר ישן, part 3", "Kasia & נועה", "Sessions: חלק ב"),
    ("غيوم في السماء (Live) 2024", "فرقة الغيوم", "السماء"),
    ("ليل طويل، الجزء الأول", "نور", "رحلة 7"),
    ("Tel Aviv Nights: לילות, חלק 2", "Sam & דנה", "Nights"),
    ("مدينة [Remix]", "فرقة الغيوم", "Remixes: مدينة"),
];

fn demo_added_at(index: usize, now: Timestamp) -> String {
    let age = match index {
        0 => SignedDuration::from_secs(30),
        1 => SignedDuration::from_mins(5),
        2 => SignedDuration::from_hours(3),
        3 => SignedDuration::from_hours(2 * 24),
        4 => SignedDuration::from_hours(2 * 7 * 24),
        _ => SignedDuration::from_hours((35 + index as i64) * 24),
    };
    (now - age).to_string()
}

const PLAYLISTS: &[&str] = &[
    "Discover Weekly",
    "Late night focus",
    "Sunday morning",
    "Running 2026",
    "Release Radar",
    "Berlin nights",
    "Dinner party",
    "Deep work",
    "Road trip",
    "Kitchen jams",
];

const TOP_MIXES: &[(&str, &str)] = &[
    ("Downtempo Mix", "Bonobo, Khruangbin and Floating Points"),
    ("Nils Frahm Mix", "Nils Frahm, Jon Hopkins and Four Tet"),
    ("Electronic Mix", "Four Tet, Floating Points and Bonobo"),
    ("Chill Mix", "Khruangbin, Sault and Nils Frahm"),
    ("Hip Hop Mix", "Little Simz, Sault and Khruangbin"),
    ("2010s Mix", "Jon Hopkins, Bonobo and Four Tet"),
];

fn artist_ref(index: usize) -> ArtistRef {
    ArtistRef {
        id: Some(format!("art{index}")),
        name: ARTISTS[index % ARTISTS.len()].to_string(),
        uri: Some(format!("spotify:artist:art{index}")),
    }
}

fn artist(index: usize) -> Artist {
    Artist {
        id: format!("art{index}"),
        name: ARTISTS[index % ARTISTS.len()].to_string(),
        uri: format!("spotify:artist:art{index}"),
        images: image(100 + index as u32),
        genres: vec!["electronic".into(), "downtempo".into(), "ambient".into()],
        followers: Some(Followers {
            total: 1_284_930 + index as u64 * 10_431,
        }),
        popularity: Some(70),
        ..Artist::default()
    }
}

fn album(index: usize) -> Album {
    let (name, artist_index, year) = ALBUMS[index % ALBUMS.len()];
    Album {
        id: format!("alb{index}"),
        name: name.to_string(),
        uri: format!("spotify:album:alb{index}"),
        album_type: Some(if index % 4 == 3 {
            "single".into()
        } else {
            "album".into()
        }),
        total_tracks: Some(12),
        images: image(200 + index as u32),
        artists: vec![artist_ref(artist_index)],
        release_date: Some(match index {
            1 => year.to_string(), // known only to the year
            _ => format!("{year}-03-1{}", index % 9),
        }),
        label: Some("Ninja Tune".into()),
        copyrights: vec![Copyright {
            text: format!("{year} Ninja Tune"),
            kind: "C".into(),
        }],
        ..Album::default()
    }
}

fn track(index: usize) -> Track {
    let album_index = index % ALBUMS.len();
    let mut album = album(album_index);
    album.tracks = None;
    Track {
        id: Some(format!("trk{index}")),
        name: TRACKS[index % TRACKS.len()].to_string(),
        uri: format!("spotify:track:trk{index}"),
        duration_ms: 180_000 + (index as u32 * 37_000) % 240_000,
        explicit: index % 7 == 3,
        artists: vec![artist_ref(album_index)],
        album: Some(album),
        track_number: Some((index % 12) as u32 + 1),
        disc_number: Some(1),
        popularity: Some(60 + (index % 40) as u8),
        ..Track::default()
    }
}

fn playlist(index: usize) -> Playlist {
    let name = PLAYLISTS[index % PLAYLISTS.len()];
    let spotify_owned = matches!(name, "Discover Weekly" | "Release Radar");
    Playlist {
        id: format!("pl{index}"),
        name: name.to_string(),
        uri: format!("spotify:playlist:pl{index}"),
        description: Some(if spotify_owned {
            "Your weekly mixtape of fresh music. Enjoy new music and deep cuts picked for you. Updates every Monday.".into()
        } else {
            String::new()
        }),
        images: image(300 + index as u32),
        owner: Owner {
            id: Some(if spotify_owned {
                "spotify".into()
            } else {
                "demo".into()
            }),
            display_name: Some(if spotify_owned {
                "Spotify".into()
            } else {
                DEMO_DISPLAY_NAME.into()
            }),
            uri: None,
        },
        public: Some(index.is_multiple_of(2)),
        collaborative: false,
        snapshot_id: Some("snap".into()),
        tracks: Some(TrackCount {
            total: 30 + index as u32 * 7,
        }),
        followers: Some(Followers {
            total: if spotify_owned {
                1_845_680
            } else {
                12_345 + index as u64
            },
        }),
        ..Playlist::default()
    }
}

fn top_mix(index: usize) -> Playlist {
    let (name, artists) = TOP_MIXES[index % TOP_MIXES.len()];
    Playlist {
        id: format!("mix{index}"),
        name: name.to_string(),
        uri: format!("spotify:playlist:mix{index}"),
        description: Some(artists.to_string()),
        images: image(600 + index as u32),
        owner: Owner {
            id: Some("spotify".into()),
            display_name: Some("Spotify".into()),
            uri: None,
        },
        tracks: Some(TrackCount { total: 50 }),
        ..Playlist::default()
    }
}

fn episode(index: usize, show_index: usize) -> Episode {
    Episode {
        id: format!("ep{show_index}_{index}"),
        name: format!("Episode {}: {}", 120 - index, TRACKS[(index * 3) % TRACKS.len()]),
        uri: format!("spotify:episode:ep{show_index}_{index}"),
        duration_ms: 2_400_000 + (index as u32 * 311_000) % 2_000_000,
        description: "A conversation about how software gets made, why some tools feel fast, and what we can learn from the people who build them. Recorded live.".into(),
        images: image(400 + index as u32),
        release_date: Some(format!("2026-0{}-{:02}", 1 + index % 8, 1 + index % 27)),
        resume_point: Some(ResumePoint {
            fully_played: index.is_multiple_of(5),
            resume_position_ms: if index % 3 == 1 { 600_000 } else { 0 },
        }),
        show: Some(show(show_index)),
        ..Episode::default()
    }
}

fn show(index: usize) -> Show {
    Show {
        id: format!("sh{index}"),
        name: ["Rework", "Song Exploder", "The Rest Is History", "Darknet Diaries"][index % 4].into(),
        uri: format!("spotify:show:sh{index}"),
        publisher: ["37signals", "Hrishikesh Hirway", "Goalhanger", "Jack Rhysider"][index % 4].into(),
        description: "A podcast about a better way to work and run your business. Hosted by the founders of 37signals.".into(),
        images: image(500 + index as u32),
        total_episodes: Some(84),
        ..Show::default()
    }
}

fn page<T>(items: Vec<T>) -> ApiPage<T> {
    let total = items.len() as u32;
    ApiPage {
        items,
        total,
        limit: total,
        offset: 0,
        next: None,
    }
}

#[cfg(feature = "demo")]
const DEMO_LOCAL_FOUND: &str = "spotify:local:Demo+Artist:Home+Recordings:Kitchen+Demo:184";
#[cfg(feature = "demo")]
const DEMO_LOCAL_MISSING: &str = "spotify:local:Demo+Artist:Home+Recordings:Lost+Take:203";

/// Makes the third and fifth rows of `playlist:pl1` local files.
#[cfg(feature = "demo")]
fn demo_local_rows(app: &mut App) {
    let Some(page) = app.playlist_pages.get_mut("pl1") else {
        return;
    };
    for (row, uri, title, ms) in [
        (2, DEMO_LOCAL_FOUND, "Kitchen Demo", 184_000),
        (4, DEMO_LOCAL_MISSING, "Lost Take", 203_000),
    ] {
        if let Some(item) = page.items.items.get_mut(row) {
            item.is_local = true;
            item.item = Some(PlayableItem::from(Track {
                uri: uri.into(),
                name: title.into(),
                is_local: true,
                duration_ms: ms,
                artists: vec![crate::api::models::ArtistRef {
                    name: "Demo Artist".into(),
                    ..Default::default()
                }],
                album: Some(crate::api::models::Album {
                    name: "Home Recordings".into(),
                    ..Default::default()
                }),
                ..Default::default()
            }));
        }
    }
    page.items.revision = page.items.revision.wrapping_add(1);
}

/// Populates the offline app with cards for screenshots and UI tests.
pub fn populate(app: &mut App) {
    app.soloist_onboarding = crate::settings::SoloistOnboarding::Complete;
    app.backend.set_offline(true);
    app.offline = true;
    // A demo never reads the real login registration; it shows it off.
    app.autostart = Some(fastframe_autostart::State::Off);
    app.auth = AuthStatus::Connected {
        username: "demo".into(),
    };
    app.local_device_id = Some("local-demo".into());
    app.local_ready = true;
    app.local_playback = crate::backend::LocalPlayback::Ready {
        device_id: "local-demo".into(),
    };
    app.user = Some(User {
        id: "demo".into(),
        display_name: Some(DEMO_DISPLAY_NAME.into()),
        images: image(1),
        product: Some("premium".into()),
        country: Some("DE".into()),
        uri: Some("spotify:user:demo".into()),
    });

    let playlists: Vec<Playlist> = (0..PLAYLISTS.len()).map(playlist).collect();
    for playlist in &playlists {
        app.saved.insert(playlist.uri.clone(), true);
    }
    app.library.playlists = Loadable::Loaded(playlists.clone());

    let tracks: Vec<Track> = (0..40).map(track).collect();
    for (index, track) in tracks.iter().enumerate() {
        app.saved.insert(track.uri.clone(), index % 3 == 0);
    }

    // Playlist page.
    let mut playlist_page = PlaylistPage {
        playlist: Loadable::Loaded(playlists[1].clone()),
        ..PlaylistPage::default()
    };
    let demo_now = Timestamp::now();
    playlist_page.items.absorb(
        0,
        page(
            tracks
                .iter()
                .enumerate()
                .map(|(index, track)| PlaylistItem {
                    // The first rows deliberately cover each relative-date
                    // unit; the rest remain absolute dates.
                    added_at: Some(demo_added_at(index, demo_now)),
                    is_local: false,
                    // Use multiple contributors so Added By and the byline render.
                    added_by: Some(crate::api::models::UserRef {
                        id: Some(if index % 3 == 1 { "kasia" } else { "sam" }.into()),
                    }),
                    item: Some(PlayableItem::from(track.clone())),
                    track: None,
                })
                .collect(),
        ),
    );
    playlist_page.contributors.insert("kasia".into());
    playlist_page.contributors.insert("sam".into());
    app.playlist_pages.insert("pl1".into(), playlist_page);
    app.user_names.insert("kasia".into(), Some("Kasia".into()));
    app.user_names.insert("sam".into(), Some("Sam".into()));
    // The playlist owner's picture, as the profile view would answer.
    app.user_images.insert(
        "demo".into(),
        Some(image(1).first().map(|image| image.url.clone()).unwrap()),
    );
    let mut discover_page = PlaylistPage {
        playlist: Loadable::Loaded(playlists[0].clone()),
        ..PlaylistPage::default()
    };
    discover_page.items.absorb(
        0,
        page(
            tracks
                .iter()
                .rev()
                .take(30)
                .map(|track| PlaylistItem {
                    added_at: Some("2026-08-24T05:00:00Z".into()),
                    is_local: false,
                    added_by: None,
                    item: Some(PlayableItem::from(track.clone())),
                    track: None,
                })
                .collect(),
        ),
    );
    app.playlist_pages.insert("pl0".into(), discover_page);
    // Two songs hidden in Discover Weekly, greyed out and skipped.
    app.hidden_songs.insert(
        playlists[0].uri.clone(),
        tracks
            .iter()
            .rev()
            .skip(2)
            .step_by(5)
            .take(2)
            .map(|track| track.uri.clone())
            .collect(),
    );
    app.hidden_songs_revision += 1;

    // Album page.
    let mut album_page = AlbumPage {
        album: Loadable::Loaded(album(0)),
        ..AlbumPage::default()
    };
    album_page
        .tracks
        .absorb(0, page(tracks.iter().take(12).cloned().collect()));
    app.album_pages.insert("alb0".into(), album_page);
    app.saved.insert("spotify:album:alb0".into(), true);

    // Artist page.
    let mut artist_page = ArtistPage {
        artist: Loadable::Loaded(artist(0)),
        top_tracks: Loadable::Loaded(tracks.iter().take(10).cloned().collect::<Vec<_>>().into()),
        related: Loadable::Loaded((1..8).map(artist).collect()),
        ..ArtistPage::default()
    };
    let mut albums = PagedList::default();
    albums.absorb(0, page((0..8).map(album).collect()));
    artist_page
        .albums
        .insert(DiscographyFilter::All.groups().to_string(), albums);
    app.artist_pages.insert("art0".into(), artist_page);
    app.saved.insert("spotify:artist:art0".into(), true);

    // Play counts for the album's songs and the artist's popular ones.
    for (index, track) in tracks.iter().take(12).enumerate() {
        let plays = 1_348_772_019 / (index as u64 * 3 + 1) + index as u64 * 7_919;
        app.play_counts.insert(track.uri.clone(), plays);
    }
    for uri in [album(0).uri, artist(0).uri] {
        app.play_count_reads
            .insert(uri, crate::app::PlayCountRead::Answered);
    }

    // Show page.
    let mut show_page = ShowPage {
        show: Loadable::Loaded(show(0)),
        ..ShowPage::default()
    };
    show_page
        .episodes
        .absorb(0, page((0..15).map(|index| episode(index, 0)).collect()));
    app.show_pages.insert("sh0".into(), show_page);

    // Radio pages, for a song and for a playlist. A song radio starts with
    // the song it is based on; a playlist radio has no song seed.
    for (seed, songs) in [
        ("spotify:track:trk0", tracks[..30].to_vec()),
        ("spotify:playlist:pl1", tracks[8..38].to_vec()),
    ] {
        app.radio_pages.insert(
            seed.into(),
            RadioPage {
                songs: Loadable::Loaded(songs),
                ..RadioPage::default()
            },
        );
    }

    // Library.
    app.populate_demo_likes(page(
        tracks
            .iter()
            .filter(|track| app.saved.get(&track.uri) == Some(&true))
            .map(|track| SavedTrack {
                added_at: Some("2026-06-12T08:30:00Z".into()),
                track: track.clone().into(),
            })
            .collect(),
    ));
    app.library.albums.absorb(
        0,
        page(
            (0..8)
                .map(|index| SavedAlbum {
                    added_at: None,
                    album: album(index),
                })
                .collect(),
        ),
    );
    app.library.artists.items = (0..8).map(artist).collect();
    app.library.artists.loaded_once = true;
    app.library.artists.complete = true;
    app.library.shows.absorb(
        0,
        page(
            (0..4)
                .map(|index| SavedShow {
                    added_at: None,
                    show: show(index),
                })
                .collect(),
        ),
    );
    app.library.episodes.absorb(
        0,
        page(
            (0..6)
                .map(|index| SavedEpisode {
                    added_at: None,
                    episode: episode(index, index % 4),
                })
                .collect(),
        ),
    );

    for item in &app.library.episodes.items {
        app.saved.insert(item.episode.uri.clone(), true);
    }

    // Home.
    app.home.requested = true;
    app.home.loaded_at = Some(Instant::now());
    // Played from playlists, an album, Liked Songs, and on their own, as
    // Spotify's history reports them, for Home's quick-access tiles.
    let contexts = [
        Some("spotify:playlist:pl1".to_string()),
        Some("spotify:playlist:pl1".to_string()),
        None,
        Some("spotify:album:alb2".to_string()),
        Some("spotify:user:demo:collection".to_string()),
        Some("spotify:playlist:pl4".to_string()),
        None,
        Some("spotify:album:alb0".to_string()),
        Some("spotify:playlist:pl6".to_string()),
    ];
    app.home.recently_played = Loadable::Loaded(
        tracks
            .iter()
            .skip(5)
            .take(12)
            .enumerate()
            .map(|(index, track)| PlayHistory {
                track: track.clone().into(),
                played_at: Some("2026-08-26T21:12:00Z".into()),
                context: contexts.get(index).cloned().flatten().map(|uri| {
                    crate::api::models::Context {
                        kind: uri.split(':').nth(1).unwrap_or_default().to_string(),
                        uri,
                    }
                }),
            })
            .collect(),
    );
    // Recents tab (queue sidebar) – deduped, timestamped, paginated.
    let recents_now = Timestamp::now();
    app.recents.items = tracks
        .iter()
        .skip(2)
        .take(24)
        .enumerate()
        .map(|(index, track)| PlayHistory {
            track: track.clone().into(),
            played_at: Some(demo_added_at(index, recents_now)),
            context: None,
        })
        .collect();
    app.recents.loaded_once = true;
    app.recents.loading = false;
    app.recents.error = None;
    // Has more to load (before cursor of oldest item).
    let oldest = recents_now - SignedDuration::from_hours(48);
    // Cursor is unix millis; jiff Timestamp exposes seconds + nanos.
    let millis = oldest.as_second() * 1000 + i64::from(oldest.subsec_nanosecond() / 1_000_000);
    app.recents.after = Some(millis.to_string());
    app.recents.complete = false;
    app.rebuild_recents();
    // Podcast shelf: episodes to continue and new ones, dated from today so
    // the new ones stay new.
    let today = jiff::Zoned::now().date();
    app.home.podcasts = (0..4)
        .map(|show_index| {
            let episodes = (0..3)
                .map(|position| {
                    let mut episode = episode(show_index * 3 + position, show_index);
                    let age = (show_index * 4 + position * 7) as i64;
                    episode.release_date = today
                        .checked_sub(jiff::Span::new().days(age))
                        .ok()
                        .map(|date| date.to_string());
                    let started = match (show_index, position) {
                        (0, 0) => Some(1_200_000),
                        (1, 1) | (3, 1) => Some(900_000),
                        (1, 0) | (2, 0) => Some(0),
                        _ => None,
                    };
                    episode.resume_point = Some(ResumePoint {
                        fully_played: started.is_none(),
                        resume_position_ms: started.unwrap_or(0),
                    });
                    episode.show = None;
                    episode
                })
                .collect();
            (show(show_index), episodes)
        })
        .collect();
    app.home.podcasts_generation = app.home.generation;
    app.home.top_artists = Loadable::Loaded((0..8).map(artist).collect());
    let top_preview: Vec<_> = tracks.iter().skip(10).take(10).cloned().collect();
    let top_all: Vec<_> = tracks.iter().skip(10).cloned().collect();
    app.home.top_tracks = Loadable::Loaded(top_preview.clone());
    app.home.top_tracks_by_period = [
        Loadable::Loaded(top_preview.clone()),
        Loadable::Loaded(top_preview.clone()),
        Loadable::Loaded(top_preview),
    ];
    app.home.top_songs = Loadable::Loaded(top_all.clone());
    app.home.top_songs_by_period = [
        Loadable::Loaded(top_all.clone()),
        Loadable::Loaded(top_all.clone()),
        Loadable::Loaded(top_all),
    ];
    app.home.top_songs_complete = true;
    app.home.top_songs_by_period_complete = [true, true, true];
    app.home.recommendations = Loadable::Loaded(tracks.iter().skip(20).take(10).cloned().collect());
    app.home.made_for_you = Loadable::Loaded(playlists.iter().take(10).cloned().collect());
    app.home.top_mixes = Loadable::Loaded((0..TOP_MIXES.len()).map(top_mix).collect());
    // New releases: this autumn's records, newest first, and their songs.
    let releases: Vec<Album> = (0..8)
        .map(|index| {
            let mut release = album(index);
            release.release_date = Some(format!("2026-10-{:02}", 16 - index * 2));
            release
        })
        .collect();
    app.home.new_release_tracks = Loadable::Loaded(
        releases
            .iter()
            .enumerate()
            .flat_map(|(index, release)| {
                let songs = if release.is_single_release() { 1 } else { 3 };
                (0..songs).map(move |song| {
                    let mut track = track(index + song * ALBUMS.len());
                    track.album = Some(release.clone());
                    track.artists.clone_from(&release.artists);
                    track
                })
            })
            .collect(),
    );
    app.home.new_release_tracks_for = releases.iter().map(|release| release.uri.clone()).collect();
    app.home.new_releases = Loadable::Loaded(releases);

    // Search.
    app.search.query = "Bonobo".into();
    app.search.committed = "Bonobo".into();
    app.search.results = Loadable::Loaded(std::sync::Arc::new(SearchResults {
        tracks: Some(page(tracks.iter().take(10).cloned().collect())),
        artists: Some(page((0..6).map(artist).collect())),
        albums: Some(page((0..6).map(album).collect())),
        playlists: Some(page(playlists.iter().take(6).cloned().collect())),
        shows: Some(page((0..4).map(show).collect())),
        episodes: Some(page((0..4).map(|index| episode(index, 1)).collect())),
    }));
    app.settings.search_history_account = Some("demo".into());
    app.settings.search_history = vec!["Khruangbin".into(), "ambient".into(), "Rework".into()];

    // Playback: a remote speaker is playing the second playlist.
    app.queue = Loadable::Loaded(Queue {
        currently_playing: Some(PlayableItem::from(tracks[0].clone())),
        queue: tracks
            .iter()
            .skip(1)
            .take(12)
            .cloned()
            .map(PlayableItem::from)
            .collect(),
    });
    app.devices = vec![
        Device {
            id: Some("local-demo".into()),
            name: "Spotifast".into(),
            is_active: false,
            is_restricted: false,
            volume_percent: Some(70),
            supports_volume: Some(true),
            kind: "computer".into(),
        },
        Device {
            id: Some("remote1".into()),
            name: "Kitchen speaker".into(),
            is_active: true,
            is_restricted: false,
            volume_percent: Some(62),
            supports_volume: Some(true),
            kind: "speaker".into(),
        },
        Device {
            id: Some("remote2".into()),
            name: "Pixel 9".into(),
            is_active: false,
            is_restricted: false,
            volume_percent: Some(40),
            supports_volume: Some(true),
            kind: "smartphone".into(),
        },
    ];
    // Include an unsigned ZeroConf receiver in the device picker.
    app.receivers = vec![crate::zeroconf::Receiver {
        name: "House Spotify".into(),
        device_id: Some("house-speaker".into()),
        address: std::net::IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 1, 42)),
        port: 5555,
        path: "/zc".into(),
        cast: false,
    }];
    app.remote = Some(RemoteSnapshot {
        state: PlaybackState {
            device: Some(app.devices[1].clone()),
            repeat_state: "off".into(),
            shuffle_state: true,
            context: Some(Context {
                uri: playlists[1].uri.clone(),
                kind: "playlist".into(),
            }),
            timestamp: 0,
            progress_ms: Some(83_000),
            is_playing: true,
            item: Some(PlayableItem::from(tracks[0].clone())),
            currently_playing_type: Some("track".into()),
        },
        received_at: Instant::now(),
    });
    for track in &tracks {
        if let Some(id) = &track.id {
            app.track_cache.insert(id.clone(), track.clone());
        }
    }
}

#[cfg(feature = "demo")]
fn cast_devices(app: &mut App, connecting: bool) {
    app.show_devices = true;
    app.receivers.push(crate::zeroconf::Receiver {
        name: "Living room".into(),
        device_id: Some(crate::cast::device_id("Living room")),
        address: "192.168.1.43".parse().unwrap(),
        port: 8009,
        path: "/".into(),
        cast: true,
    });
    if connecting {
        app.activating_receiver = Some("Living room".into());
    }
}

#[cfg(any(test, feature = "demo"))]
/// Audio outputs as fastframe-audio lists them on Windows: WASAPI endpoint
/// ids, shown by name.
fn demo_outputs() -> Vec<fastframe_audio::DeviceInfo> {
    [
        ("Speakers (Realtek High Definition Audio)", "4d1c"),
        ("VoiceMeeter Input (VB-Audio VoiceMeeter VAIO)", "8a07"),
        (
            "VoiceMeeter Aux Input (VB-Audio VoiceMeeter AUX VAIO)",
            "8a08",
        ),
        ("LG TV (NVIDIA High Definition Audio)", "c3e2"),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (name, guid))| fastframe_audio::DeviceInfo {
        id: fastframe_audio::DeviceId::new(format!(
            "{{0.0.0.00000000}}.{{{guid}5f3e-9b1a-4c2d-8e7f-00000000000{index}}}"
        )),
        name: name.into(),
        is_default: index == 0,
    })
    .collect()
}

fn sonos_devices(app: &mut App, active: bool) {
    app.show_devices = true;
    app.receivers = vec![crate::zeroconf::Receiver {
        name: "Office".into(),
        device_id: Some("office".into()),
        address: "192.168.1.10".parse().unwrap(),
        port: 1400,
        path: "/spotifyzc".into(),
        cast: false,
    }];
    app.devices
        .retain(|device| device.id.as_deref() != Some("office"));
    if active {
        for device in &mut app.devices {
            device.is_active = false;
        }
        let device = Device {
            id: Some("office".into()),
            name: "Office".into(),
            is_active: true,
            is_restricted: true,
            volume_percent: Some(8),
            supports_volume: Some(true),
            kind: "speaker".into(),
        };
        if let Some(remote) = &mut app.remote {
            remote.state.device = Some(device.clone());
        }
        app.devices.push(device);
    }
}

/// Words to go with the sample track, timed so that the one being sung
/// sits mid-panel at the demo's playback position.
#[cfg(any(test, feature = "demo"))]
fn sample_lyrics() -> crate::lyrics::Lyrics {
    let lines = [
        (40_000, "Streetlights blinking down the river road"),
        (46_500, "Every window holding someone's evening"),
        (53_000, "I keep the radio low so you can sleep"),
        (59_500, "Counting mile markers like a rosary"),
        (66_000, "We left the city with the tank half full"),
        (72_500, "And a map that only shows the way back"),
        (79_000, "But the night is wide and the road is long"),
        (85_500, "And there's nowhere I would rather be"),
        (92_000, "Coffee going cold in the cup holder"),
        (98_500, "Your hand asleep on the gear stick"),
        (105_000, "Somewhere past the county line"),
        (111_500, "The stars come out to see us through"),
        (118_000, "Still the night is wide and the road is long"),
        (124_500, "And there's nowhere I would rather be"),
    ];
    crate::lyrics::Lyrics {
        lines: lines
            .iter()
            .map(|(at_ms, text)| crate::lyrics::Line {
                at_ms: Some(*at_ms),
                text: (*text).to_string(),
            })
            .collect(),
        synced: true,
        instrumental: false,
    }
}

/// Invented friends for `--demo-show friends`: one listening now, long
/// titles in two scripts, and each kind of place a song plays from.
#[cfg(feature = "demo")]
fn demo_friends() -> Vec<crate::session_reads::FriendActivity> {
    let now = jiff::Timestamp::now().as_millisecond();
    let friend = |name: &str,
                  minutes: i64,
                  playing: bool,
                  track: &str,
                  artist: &str,
                  context: Option<(&str, &str)>| {
        crate::session_reads::FriendActivity {
            user_uri: format!("spotify:user:{}", name.to_lowercase().replace(' ', "-")),
            user_name: name.into(),
            image_url: None,
            timestamp_ms: now - minutes * 60_000,
            playing,
            track_uri: "spotify:track:4uLU6hMCjMI75M1A2tKUQC".into(),
            track_name: track.into(),
            artist_uri: Some("spotify:artist:0OdUWJ0sBjDrqHygGUXeCF".into()),
            artist_name: artist.into(),
            album_uri: Some("spotify:album:6akEvsycLGftJxYudPjmqK".into()),
            cover_url: None,
            context_uri: context.map(|(uri, _)| uri.to_string()),
            context_name: context.map(|(_, name)| name.to_string()),
        }
    };
    vec![
        friend(
            "Ana",
            0,
            true,
            "Northern Lights",
            "The Glass Harbour",
            Some((
                "spotify:album:6akEvsycLGftJxYudPjmqK",
                "A Thousand Things I Could Tell You",
            )),
        ),
        friend(
            "Marek",
            58,
            false,
            "Legendary Duo",
            "Aleshen",
            Some((
                "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
                "Late night drive",
            )),
        ),
        friend(
            "Yuki",
            75,
            false,
            "熱異常 (feat. 宵崎奏&朝比奈まふゆ&東雲絵名&暁山瑞希&KAITO)",
            "25時、ナイトコードで。",
            Some(("spotify:user:yuki:collection", "")),
        ),
        friend(
            "Sam Whitfield-Montgomery",
            1300,
            false,
            "Maneater",
            "Nelly Furtado",
            Some(("spotify:artist:0OdUWJ0sBjDrqHygGUXeCF", "Nelly Furtado")),
        ),
        friend(
            "Lee",
            7200,
            false,
            "Paper Moon Static",
            "Velvetroot Drift",
            Some(("spotify:track:4uLU6hMCjMI75M1A2tKUQC", "Paper Moon Static")),
        ),
    ]
}

fn artist_overview_fixture(app: &mut App, with_playlists: bool) {
    let shelf =
        |start: usize, len: usize| -> std::sync::Arc<[crate::session_reads::ArtistPlaylist]> {
            if !with_playlists {
                return Default::default();
            }
            (start..start + len)
                .map(|i| {
                    let p = playlist(i);
                    crate::session_reads::ArtistPlaylist {
                        owner_id: (i == 2).then(|| "curator".into()),
                        subtitle: p.owner_name().to_owned(),
                        cover: p.images.first().map(|img| img.url.clone()),
                        name: p.name,
                        uri: p.uri,
                    }
                })
                .collect()
        };
    let uri = artist(0).uri;
    let mut play_counts = app.play_counts.clone();
    play_counts.insert(uri.clone(), 46_773_588);
    app.demo_artist_metadata(uri, crate::session_reads::PageMetadata {
        play_counts,
        header_image: Some(image(100)[0].url.clone()),
        artist_profile: crate::session_reads::ArtistProfile {
            verified: true,
            ranked_releases: [2,0,1,6,3,7,5,4].map(album).into(),
            gallery: [101,102,103].map(|i| image(i)[0].url.clone()).into(),
            featured:crate::session_reads::ArtistPlaylistShelf{rows:shelf(1,8), total:Some(8)},
            curated:crate::session_reads::ArtistPlaylistShelf{rows:shelf(0,1), total:Some(5)},
            discovered:Default::default(),
            world_rank: Some(484),
            followers: Some(1_234_567),
            concerts: ["Tokyo", "Osaka","Kyoto"].into_iter().enumerate().map(|(index,city)|{
                let start = Timestamp::now().checked_add(jiff::SignedDuration::from_secs((index as i64+1)*86400)).unwrap();
                crate::session_reads::Concert {
                    id:format!("demo{index}"), city:city.into(),venue:"Concert Hall".into(),
                    date:start.to_zoned(jiff::tz::TimeZone::UTC).date(),start,
                }
            }).collect(),
            top_cities: [("London, GB",423_000),("São Paulo, BR",316_000),("Tokyo, JP",235_456)].map(|(name,listeners)|crate::session_reads::ListenerCity {name:name.into(),listeners}).into(),
            pick: Some(std::sync::Arc::new(crate::session_reads::ArtistPick {
                id: album(0).id, playlist: false, title: album(0).name,
                image:Some(image(0)[0].url.clone()),comment:Some("New album".into()),
            })),
            merch: [("Live sessions on vinyl", "$24"), ("Tour shirt", "$22"), ("Studio sessions CD", "$12")]
                .into_iter().enumerate().map(|(i, (name, price))| crate::session_reads::ArtistProduct {
                    name: name.into(),
                    price: Some(price.into()),
                    image: Some(image(i as u32)[0].url.clone()),
                    url: format!("https://example.invalid/demo/{i}"),
                }).collect(),
            biography: Some("Field recordings from train stations, soft piano loops and live drums come together on the trio’s second album. The band recorded it over two winters in a converted cinema.".into()),
        },
        ..Default::default()
    });
}

/// Makes the displayed song this computer's playback, with that song's own
/// metadata, so the player bar draws the same as without it.
#[cfg(feature = "demo")]
fn play_here(app: &mut App) {
    app.local_ready = true;
    let now = app.now_playing();
    app.local.track = Some(crate::player::LocalTrack {
        uri: now.as_ref().map(|now| now.uri.clone()).unwrap_or_default(),
        title: now
            .as_ref()
            .map(|now| now.title.clone())
            .unwrap_or_default(),
        artists: now
            .as_ref()
            .map(|now| now.artists.clone())
            .unwrap_or_default(),
        artist_roles: vec![],
        album: now
            .as_ref()
            .map(|now| now.album_name.clone())
            .unwrap_or_default(),
        art_url: now.as_ref().and_then(|now| now.art_url.clone()),
        art_small_url: now.as_ref().and_then(|now| now.art_small.clone()),
        duration_ms: now.as_ref().map(|now| now.duration_ms).unwrap_or_default(),
        is_episode: now.as_ref().is_some_and(|now| now.show_id.is_some()),
    });
    app.local.volume = app.settings.volume;
    // Where the displayed song was, so the player bar shows the same time.
    app.local.position_ms = now.as_ref().map_or(0, |now| now.position_ms);
}

/// Half a second of stereo sound shaped like a busy mix, the same every
/// time: a bass line, chords and their overtones at uneven levels up
/// through the mids and highs, a bright hi-hat hiss and pink noise
/// beneath, so a visualizer shows peaks across the whole range rather
/// than a slope from the bass.
#[cfg(feature = "demo")]
pub(crate) fn demo_sound() -> Vec<f64> {
    // Frequency and level of each partial, uneven on purpose so
    // neighbouring bands stand at different heights.
    const PARTIALS: [(f64, f64); 18] = [
        (55.0, 0.16),
        (110.0, 0.07),
        (146.8, 0.1),
        (196.0, 0.04),
        (246.9, 0.09),
        (392.0, 0.03),
        (523.3, 0.08),
        (740.0, 0.025),
        (880.0, 0.07),
        (1174.7, 0.02),
        (1568.0, 0.06),
        (2093.0, 0.018),
        (2637.0, 0.05),
        (3520.0, 0.014),
        (4698.6, 0.04),
        (6271.9, 0.012),
        (8372.0, 0.03),
        (11175.3, 0.01),
    ];
    let rate = f64::from(librespot_playback::SAMPLE_RATE);
    let mut seed = 0x2545_f491_u32;
    let mut white = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed) / f64::from(u32::MAX) - 0.5
    };
    // Paul Kellet's economy filter turns white noise pink; the difference
    // of two white samples leaves only the treble, like a hi-hat.
    let (mut b0, mut b1, mut b2, mut last) = (0.0, 0.0, 0.0, 0.0);
    (0..librespot_playback::SAMPLE_RATE as usize / 2)
        .flat_map(|index| {
            let time = index as f64 / rate;
            let noise = white();
            b0 = 0.99765 * b0 + noise * 0.099_046;
            b1 = 0.963 * b1 + noise * 0.296_516_4;
            b2 = 0.57 * b2 + noise * 1.052_691_3;
            let pink = (b0 + b1 + b2 + noise * 0.1848) * 0.12;
            let hiss = (noise - last) * 0.05;
            last = noise;
            let sample = PARTIALS
                .iter()
                .map(|(hertz, level)| {
                    // Everything above the bass half again as loud, so the
                    // skin's bars, four bands each, stand tall too.
                    let level = if *hertz > 100.0 { level * 1.5 } else { *level };
                    level * (time * hertz * std::f64::consts::TAU).sin()
                })
                .sum::<f64>()
                + pink
                + hiss;
            [sample, sample]
        })
        .collect()
}

/// A Client ID of the right shape that Spotify never issued.
#[cfg(feature = "demo")]
const DEMO_CLIENT_ID: &str = "0123456789abcdef0123456789abcdef";

/// Copies a skin into the demo's skins folder and says what it is called
/// there. The demo may be pointed at a skin in someone's real folder, so it
/// writes nothing through a link and never opens the file it would replace:
/// the copy arrives by rename, which replaces a name, not what it points at.
#[cfg(any(feature = "demo", all(test, unix)))]
fn place_skin(source: &std::path::Path, folder: &std::path::Path) -> std::io::Result<String> {
    use std::io::{Error, ErrorKind};
    let name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "the skin has no file name"))?;
    // The folder, or the config folder holding it, linked elsewhere would
    // put the writes below in someone's real data.
    for level in folder.ancestors().take(2) {
        if std::fs::symlink_metadata(level).is_ok_and(|meta| meta.file_type().is_symlink()) {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "the demo's skins folder is a link",
            ));
        }
    }
    std::fs::create_dir_all(folder)?;
    let target = folder.join(&name);
    let source = source.canonicalize()?;
    if target.canonicalize().is_ok_and(|target| target == source) {
        return Ok(name);
    }
    let temporary = folder.join(format!(".{name}.{}.part", std::process::id()));
    let written = std::fs::File::open(&source).and_then(|mut from| {
        let mut to = std::fs::File::create_new(&temporary)?;
        std::io::copy(&mut from, &mut to)?;
        std::fs::rename(&temporary, &target)
    });
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written.map(|()| name)
}

fn recording_credits(app: &mut App, uri: &str) {
    use crate::credits::Credit;
    let credits = vec![
        Credit {
            artist: artist_ref(0),
            roles: vec!["Main Artist".into()],
        },
        Credit {
            artist: artist_ref(1),
            roles: vec!["Composer".into(), "Guitar".into()],
        },
        Credit {
            artist: ArtistRef {
                name: "Lee Taylor".into(),
                ..Default::default()
            },
            roles: vec!["Lyricist".into()],
        },
        Credit {
            artist: artist_ref(3),
            roles: vec!["Producer".into()],
        },
    ];
    let generation = app.panel_credits.begin(uri);
    app.panel_credits.receive(generation, uri, Some(credits));
}

fn empty_profile_preview(app: &mut App) {
    let owner = "demo".to_owned();
    app.open(Page::User(owner.clone()));
    let mut profile = ProfilePage {
        owner,
        ..Default::default()
    };
    profile.playlists.absorb(0, crate::demo::page(Vec::new()));
    app.profile_page = Some(profile);
}

fn library_profile_fixture(app: &mut App) {
    empty_profile_preview(app);
    app.offline = false;
    app.network_reachable = true;
    let message = crate::i18n::gettext(
        app.locale,
        "Public playlists are unavailable for this profile.",
    );
    app.profile_page
        .as_mut()
        .unwrap()
        .playlists
        .fail(message.into_owned());
}

fn profile_preview(app: &mut App) {
    let owner = "demo".to_owned();
    app.open(Page::User(owner.clone()));
    app.user_names
        .insert(owner.clone(), Some(DEMO_DISPLAY_NAME.into()));
    let mut playlists = PagedList::default();
    playlists.absorb(
        0,
        crate::demo::page(
            (0..PLAYLISTS.len())
                .map(playlist)
                .filter(|p| p.owner.id.as_deref() == Some(&owner) && p.public == Some(true))
                .collect(),
        ),
    );
    app.profile_page = Some(ProfilePage {
        owner,
        playlists,
        public_total: Some(101),
        followers: Some(1_234),
        following: Some(21),
        ..Default::default()
    });
}

/// Select sample pages and UI states for deterministic, unauthenticated demos.
/// The By You fixtures cover owned rows and an intentionally unmatched search.
#[cfg(feature = "demo")]
pub fn apply_flags(app: &mut App, page: Option<&str>, show: Option<&str>) {
    // Default screenshots to the main window regardless of saved settings.
    app.settings.winamp_window = false;
    if matches!(page, Some("prerelease" | "prerelease-fog-lake")) {
        let uri = "spotify:prerelease:0kRaNkRxpO16BjxJU0IQAL";
        if let Ok(mut data) =
            crate::prerelease::Prerelease::decode(include_bytes!("testdata/prerelease.pb"), uri)
        {
            let body: serde_json::Value = if page == Some("prerelease-fog-lake") {
                let body: serde_json::Value =
                    serde_json::from_str(include_str!("testdata/fog-lake-prerelease-album.json"))
                        .unwrap();
                let card = crate::prerelease::UpcomingRelease::from_artist(
                    &serde_json::from_str(include_str!("testdata/artist-prerelease.json")).unwrap(),
                )
                .unwrap()
                .unwrap();
                data.uri = card.uri;
                data.release_unix = Some(Timestamp::now().as_second() + 14 * 86400);
                data.album.uri = body["data"]["albumUnion"]["uri"].as_str().unwrap().into();
                data.album.id = data.album.uri.rsplit(':').next().unwrap().into();
                data.album.name = card.name;
                data.album.images = card.images;
                data.album.artists = vec![crate::api::models::ArtistRef {
                    id: Some("04GCjO1r1hPelibCUq9S8H".into()),
                    name: "Fog Lake".into(),
                    uri: Some("spotify:artist:04GCjO1r1hPelibCUq9S8H".into()),
                }];
                body
            } else {
                serde_json::from_str(include_str!("testdata/prerelease-album.json")).unwrap()
            };
            let (tracks, total) = data.album_preview(&body).unwrap();
            if let Some(rows) = body
                .pointer("/data/albumUnion/tracksV2/items")
                .and_then(|rows| rows.as_array())
            {
                for row in rows {
                    if let (Some(uri), Some(count)) = (
                        row.pointer("/track/uri").and_then(|v| v.as_str()),
                        row.pointer("/track/playcount")
                            .and_then(|v| v.as_str())
                            .and_then(|v| v.parse::<u64>().ok()),
                    ) {
                        app.play_counts.insert(uri.into(), count);
                    }
                }
                app.play_count_reads
                    .insert(data.album.uri.clone(), crate::app::PlayCountRead::Answered);
            }
            data.tracks = tracks;
            data.album.total_tracks = Some(total);
            data.saved = Some(false);
            let id = data.album.id.clone();
            app.album_pages.insert(
                id.clone(),
                AlbumPage {
                    album: Loadable::Loaded(data.album.clone()),
                    prerelease: Some(data),
                    ..Default::default()
                },
            );
            app.local_ready = true;
            app.open(Page::Album(id));
        }
    }
    if let Some(page) = page.and_then(Page::decode) {
        app.open(page);
    }
    for surface in show.unwrap_or("").split(',').map(str::trim) {
        match surface {
            "recommendations-denied-before"
            | "recommendations-denied"
            | "recommendations-network"
            | "recommendations-available" => {
                app.open(Page::Home);
                app.settings.home.made_for_you.visible = false;
                app.home.new_releases = Loadable::Loaded(Vec::new());
                app.home.recently_played = Loadable::Loaded(Vec::new());
                app.home.top_artists = Loadable::Loaded(Vec::new());
                app.home.podcasts.clear();
                app.home.top_tracks = Loadable::Loaded((0..3).map(track).collect());
                app.settings.home.recommendations.visible = true;
                if surface == "recommendations-available" {
                    app.home.recommendations = Loadable::Loaded((3..6).map(track).collect());
                } else if surface == "recommendations-denied-before" {
                    // Reference fixture for the old, unhandled HTTP 404 state.
                    app.home.recommendations = Loadable::Failed("Not Found".into());
                } else {
                    app.home.recommendations = Loadable::Loading;
                    let error = if surface == "recommendations-network" {
                        crate::api::ApiError::Network("connection interrupted".into())
                    } else {
                        crate::api::ApiError::Status {
                            status: 404,
                            message: "Not Found".into(),
                        }
                    };
                    app.receive_recommendations(Err(error));
                }
            }
            "profile-search" => {
                app.search.filter = SearchFilter::Profiles;
                app.search.query = "Ana".into();
                app.search.committed = app.search.query.clone();
                app.search.results =
                    Loadable::Loaded(std::sync::Arc::new(SearchResults::default()));
                app.friends = Loadable::Loaded(demo_friends());
                for (i, (id, name)) in [
                    ("ana", "Ana"),
                    ("ana-02", "Ana"),
                    ("anabel", "Anabel"),
                    ("dana", "Dana"),
                    ("lana", "Lana"),
                    ("ana-lu", "Ana Lu"),
                ]
                .into_iter()
                .enumerate()
                {
                    app.set_user_name(id.into(), Some(name.into()));
                    app.set_user_image(
                        id.into(),
                        image(i as u32 + 42).first().map(|img| img.url.clone()),
                    );
                }
            }
            "profile-preview" => profile_preview(app),
            "profile-following" => {
                profile_preview(app);
                if let Some(profile) = &mut app.profile_page {
                    let rows = (0..8)
                        .map(|i| {
                            let artist = artist(i);
                            let person = i % 3 == 0;
                            crate::session_reads::ProfileConnection {
                                uri: if person {
                                    format!("spotify:user:demo{i}")
                                } else {
                                    artist.uri
                                },
                                name: if person {
                                    format!("Listener {i}")
                                } else {
                                    artist.name
                                },
                                image_url: artist.images.first().map(|img| img.url.clone()),
                                followers: (i % 2 == 0).then_some(1234),
                            }
                        })
                        .collect();
                    profile.following = Some(8);
                    profile.connections = Some(crate::model::ProfileConnections {
                        retry_after_connect: false,
                        kind: crate::session_reads::ConnectionKind::Following,
                        generation: 1,
                        filter: Default::default(),
                        rows: Loadable::Loaded(rows),
                    });
                }
            }
            "profile-empty" => empty_profile_preview(app),
            "profile-library" => library_profile_fixture(app),
            "playlist-banner" => {
                if let Some(page) = app.playlist_pages.get_mut("pl1")
                    && let Some(playlist) = page.playlist.get_mut()
                {
                    playlist.description = Some(
                        "Quiet electronics and warm instrumental beats for late nights.".into(),
                    );
                    playlist.images.push(Image {
                        url: "https://picsum.photos/seed/spotifast301/1800/600".into(),
                        width: Some(1800),
                        height: Some(600),
                    });
                }
            }
            "artist-editions" => {
                if let Some(page) = app.artist_pages.get_mut("art0")
                    && let Some(list) = page.albums.get_mut(DiscographyFilter::All.groups())
                    && list.items.len() >= 2
                {
                    page.view.expanded_releases = true;
                    list.items[0].name = "Echo".into();
                    list.items[1].name = "Echo".into();
                    list.items.insert(2, list.items[0].clone());
                    list.revision = list.revision.wrapping_add(1);
                }
            }
            state @ ("artist-limited" | "artist-error") => {
                // Keep the transport offline. Render the automatic retry or a
                // localized connection failure with an actionable retry button.
                app.offline = false;
                app.network_reachable = true;
                if let Some(page) = app.artist_pages.get_mut("art0") {
                    page.artist = Loadable::Failed("connection closed".into());
                    page.header_retry_at = (state == "artist-limited")
                        .then(|| std::time::Instant::now() + std::time::Duration::from_secs(60));
                }
            }
            "artist-banner" | "artist-about" | "artist-audience" | "artist-playlists" => {
                artist_overview_fixture(app, surface == "artist-playlists");
                if surface != "artist-banner" {
                    let page = Page::Artist(artist(0).id);
                    if let Some(page) = app.artist_pages.get_mut("art0") {
                        page.view.expanded_biography = surface == "artist-audience";
                    }
                    app.open(page.clone());
                    app.page_scroll.visit(&page, false);
                    app.page_scroll.record(10000.0);
                    app.page_scroll.attach();
                }
            }
            "artist-upcoming" => {
                app.artist_prereleases.insert(
                    artist(0).uri,
                    crate::prerelease::UpcomingRelease {
                        uri: "spotify:prerelease:08LfxqlFRyEpd5h32mB8ho".into(),
                        name: "A new chapter".into(),
                        images: image(1),
                        release_unix: Timestamp::now().as_second() + 14 * 86400,
                    },
                );
            }
            "spotify-access-missing" | "spotify-access-authorizing" => {
                app.local_ready = false;
                app.local_playback = if surface == "spotify-access-missing" {
                    crate::backend::LocalPlayback::Unavailable
                } else {
                    crate::backend::LocalPlayback::Authorizing
                };
                app.friends = Loadable::Loaded(Vec::new());
            }
            "soloist-audio" => {
                app.soloist_audio = true;
                app.settings.player_bar_vis = crate::settings::PlayerBarVis::Spectrum;
                app.winamp.tap.push(&demo_sound(), 1.0);
            }
            "soloist-welcome" => {
                app.soloist_onboarding = crate::settings::SoloistOnboarding::Welcome;
            }
            "soloist-onboarding" => {
                app.soloist_onboarding = crate::settings::SoloistOnboarding::Setup;
            }
            "soloist-settled" => app.soloist_settled = true,
            "soloist-optional" => app.soloist_setup_optional = true,
            "personalized-home" => app.home.made_for_you_personalized = true,
            "soloist-home" => app.open(Page::Home),
            // Past the waits that change what a step says.
            "soloist-slow" => {
                let long_ago = std::time::Duration::from_secs(120);
                if let Some(past) = std::time::Instant::now().checked_sub(long_ago) {
                    app.soloist_status_at = past;
                }
            }
            "soloist-setup"
            | "soloist-starting"
            | "soloist-downloading"
            | "soloist-download-unknown"
            | "soloist-pairing"
            | "soloist-ready"
            | "soloist-verifying"
            | "soloist-playing"
            | "soloist-needs-key"
            | "soloist-reconnecting"
            | "soloist-error"
            | "soloist-bad-build" => {
                use crate::soloist::{Failure, Status};
                if surface != "soloist-playing" {
                    app.open(Page::Settings);
                }
                app.settings.soloist_enabled = surface != "soloist-setup";
                app.soloist_settled = surface != "soloist-verifying";
                app.soloist_status = match surface {
                    "soloist-starting" => Status::Starting,
                    "soloist-needs-key" => Status::NeedsKey,
                    "soloist-download-unknown" => Status::Downloading {
                        received: 0,
                        total: 0,
                    },
                    "soloist-reconnecting" => {
                        app.soloist_retry_at =
                            Some(std::time::Instant::now() + std::time::Duration::from_secs(3600));
                        Status::Failed(Failure::Stopped)
                    }
                    "soloist-downloading" => Status::Downloading {
                        received: 8_000_000,
                        total: 14_000_000,
                    },
                    "soloist-pairing" => Status::Pairing {
                        name: "Spotifast Soloist (12345678)".into(),
                        version: "1.3.10".into(),
                    },
                    "soloist-ready" | "soloist-playing" | "soloist-verifying" => {
                        app.soloist_device_id =
                            (surface != "soloist-verifying").then(|| "demo-soloist".into());
                        if surface == "soloist-playing" {
                            let device = Device {
                                id: app.soloist_device_id.clone(),
                                name: "Spotifast Soloist (12345678)".into(),
                                kind: "speaker".into(),
                                is_active: true,
                                volume_percent: Some(62),
                                supports_volume: Some(true),
                                ..Default::default()
                            };
                            for other in &mut app.devices {
                                other.is_active = false;
                            }
                            app.devices.push(device.clone());
                            app.selected_device = device.id.clone();
                            if let Some(remote) = &mut app.remote {
                                remote.state.device = Some(device);
                            }
                        }
                        Status::Ready {
                            name: "Spotifast Soloist (12345678)".into(),
                            version: "1.3.10".into(),
                            expires: crate::soloist::install::now()
                                + 75 * crate::soloist::install::DAY,
                        }
                    }
                    "soloist-error" => Status::Failed(Failure::NotReady),
                    "soloist-bad-build" => Status::Failed(Failure::BadBuild),
                    _ => Status::Off,
                };
                if surface == "soloist-playing"
                    && let Some(now) = app.now_playing()
                {
                    app.soloist_streams.push(crate::soloist::quality::Stream {
                        uri: now.uri,
                        codec: "flac".into(),
                        bitrate: 1_400_000,
                        average_bitrate: 1_655_066,
                        sample_rate: 44_100,
                        sample_format: "32-bit-float-pcm".into(),
                        output: "32-bit-float-pcm, 44100 Hz".into(),
                        normalization: "album".into(),
                        gain_db: Some(-4.7),
                    });
                }
            }
            "prerelease-light-artwork" => {
                for page in app.album_pages.values_mut() {
                    if let Some(data) = &mut page.prerelease {
                        data.color = Some([255, 255, 255]);
                    }
                }
            }
            "presaved" => {
                for page in app.album_pages.values_mut() {
                    if let Some(data) = &mut page.prerelease {
                        data.saved = Some(true);
                    }
                }
            }
            "library-list"
            | "library-list-narrow"
            | "library-list-wide"
            | "library-grid"
            | "library-grid-narrow"
            | "library-grid-wide" => {
                app.settings.sidebar_grid = surface.starts_with("library-grid");
                app.settings.art_expanded = false;
                app.settings.sidebar_width = if surface.ends_with("-narrow") {
                    230.0
                } else if surface.ends_with("-wide") {
                    600.0
                } else {
                    380.0
                };
            }
            "library-by-you" => app.settings.library_by_you = true,
            "library-by-you-empty" => {
                app.settings.library_by_you = true;
                app.library.filter = "No matching playlist".into();
            }
            "long-now-playing" | "long-now-playing-wide" => {
                app.now_playing_open = Some(true);
                app.settings.queue_width = if surface.ends_with("-wide") {
                    420.0 + f32::from(crate::theme::SHELL_GAP)
                } else {
                    crate::theme::SIDE_PANEL_MIN_WIDTH
                };
                if let Some(remote) = &mut app.remote {
                    remote.state.is_playing = false;
                    remote.state.context = None;
                    if let Some(PlayableItem::Track(song)) = &mut remote.state.item {
                        let song = std::sync::Arc::make_mut(song);
                        song.name =
                            "Rosewood – Extended Studio Version (Anniversary Edition)".into();
                        if let Some(album) = &mut song.album {
                            album.name = "Fragments (Deluxe Anniversary Edition)".into();
                        }
                    }
                }
            }
            "now-credits" | "now-credits-narrow" | "now-credits-local" => {
                app.now_playing_open = Some(true);
                app.settings.queue_width = if surface.ends_with("-narrow") {
                    crate::theme::SIDE_PANEL_MIN_WIDTH
                } else {
                    420.0 + f32::from(crate::theme::SHELL_GAP)
                };
                if let Some(remote) = &mut app.remote {
                    remote.state.is_playing = false;
                    if let Some(PlayableItem::Track(song)) = &mut remote.state.item {
                        std::sync::Arc::make_mut(song).artists = (0..5).map(artist_ref).collect();
                        if let Some(id) = &song.id {
                            app.track_cache.insert(id.clone(), song.as_ref().clone());
                        }
                        app.lyrics_uri = Some(song.uri.clone());
                        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
                    }
                }
                app.saved.insert(artist(1).uri, false);
                if surface == "now-credits"
                    && let Some(now) = app.now_playing()
                {
                    recording_credits(app, &now.uri);
                }
                if surface == "now-credits-local" {
                    use librespot_metadata::artist::ArtistRole::*;
                    play_here(app);
                    app.local.playback = crate::player::Playback::Paused;
                    if let Some(track) = &mut app.local.track {
                        track.artist_roles = vec![
                            ARTIST_ROLE_MAIN_ARTIST,
                            ARTIST_ROLE_MAIN_ARTIST,
                            ARTIST_ROLE_COMPOSER,
                            ARTIST_ROLE_REMIXER,
                            ARTIST_ROLE_FEATURED_ARTIST,
                        ];
                    }
                }
            }
            "queue" => app.show_queue_panel = true,
            "friends" => {
                app.show_friends_panel = true;
                app.friends = Loadable::Loaded(demo_friends());
            }
            "playing-next" => {
                app.show_queue_panel = true;
                if let Loadable::Loaded(queue) = &app.queue {
                    app.manual_queue = queue
                        .queue
                        .iter()
                        .take(6)
                        .map(|item| item.uri().to_string())
                        .collect();
                }
                // Local playback is the only target that can be reordered
                // or inserted into positionally; simulate it active so the
                // drag-to-reorder behaviour is reviewable here. Carry over
                // the displayed track's own metadata rather than a bare
                // default, so the player bar and top bar render the same
                // as without this override.
                play_here(app);
                app.local.playback = crate::player::Playback::Paused;
            }
            "player-bar-spectrum" | "player-bar-waveform" => {
                app.settings.player_bar_vis = if surface == "player-bar-spectrum" {
                    crate::settings::PlayerBarVis::Spectrum
                } else {
                    crate::settings::PlayerBarVis::Waveform
                };
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
                app.winamp.tap.push(&demo_sound(), 1.0);
                // Read the cover's colours, as a change of song does, so the
                // visualizer draws in them.
                if let Some(now) = app.now_playing() {
                    app.tint_for(now.art_small.or(now.art_url).as_deref());
                }
            }
            // The sign-in card and the card while the session connects.
            "signed-out" => {
                app.auth = AuthStatus::SignedOut;
                app.user = None;
            }
            "connecting" => {
                app.auth = AuthStatus::Connecting;
                app.user = None;
            }
            // The sign-in card for someone signing in again with their app,
            // and each way Spotify can turn a sign-in down.
            "sign-in-returning" => {
                app.auth = AuthStatus::SignedOut;
                app.user = None;
                app.settings.web_client_id = Some(DEMO_CLIENT_ID.into());
            }
            "sign-in-malformed" => {
                app.auth = AuthStatus::SignedOut;
                app.user = None;
                app.settings.web_client_id = Some("developer.spotify.com/dashboard".into());
            }
            "sign-in-shared-retired" | "sign-in-unknown-client" | "sign-in-not-allowed" => {
                use crate::backend::SignInProblem;
                app.auth = AuthStatus::Refused(match surface {
                    "sign-in-shared-retired" => SignInProblem::SharedRetired,
                    "sign-in-unknown-client" => SignInProblem::UnknownClient,
                    _ => SignInProblem::AccountNotAllowed,
                });
                app.user = None;
                if surface != "sign-in-shared-retired" {
                    app.settings.web_client_id = Some(DEMO_CLIENT_ID.into());
                }
            }
            // Settings for a listener still on the shared grant from before
            // 0.14.2, and for one using their own app.
            "shared-grant" => app.shared_grant = true,
            "own-app" => {
                app.settings.web_client_id = Some(DEMO_CLIENT_ID.into());
                app.web_app = Some(DEMO_CLIENT_ID.into());
            }
            "waiting-for-browser" => {
                app.auth = AuthStatus::WaitingForBrowser {
                    url: "https://accounts.spotify.com/authorize".into(),
                };
                app.user = None;
            }
            "recents" => {
                app.show_queue_panel = true;
                app.queue_tab = QueueTab::Recents;
            }
            // Deterministic panel states for translation and layout reviews.
            "queue-empty" | "queue-loading" | "queue-error" => {
                app.show_queue_panel = true;
                app.queue = match surface {
                    "queue-loading" => Loadable::Loading,
                    "queue-error" => Loadable::Failed("connection closed".into()),
                    _ => Loadable::Loaded(Queue::default()),
                };
            }
            "recents-empty" | "recents-loading" | "recents-error" => {
                app.show_queue_panel = true;
                app.queue_tab = QueueTab::Recents;
                app.recents.items.clear();
                app.recents_view = std::sync::Arc::from([]);
                app.recents.complete = true;
                app.recents.loaded_once = true;
                app.recents.loading = surface == "recents-loading";
                app.recents.error =
                    (surface == "recents-error").then(|| "connection closed".into());
            }
            "collection-loading" => match app.page().clone() {
                Page::Playlist(id) => {
                    app.playlist_pages.get_mut(&id).unwrap().playlist = Loadable::Loading
                }
                Page::Album(id) => app.album_pages.get_mut(&id).unwrap().album = Loadable::Loading,
                Page::Artist(id) => {
                    app.artist_pages.get_mut(&id).unwrap().artist = Loadable::Loading
                }
                Page::Show(id) => app.show_pages.get_mut(&id).unwrap().show = Loadable::Loading,
                _ => {}
            },
            "lyrics-follow"
            | "lyrics-empty"
            | "lyrics-loading"
            | "lyrics-error"
            | "lyrics-instrumental"
            | "lyrics-no-playback" => {
                app.show_lyrics_panel = true;
                app.lyrics_uri = app.now_playing().map(|now| now.uri);
                app.lyrics_following = false;
                app.lyrics = match surface {
                    "lyrics-empty" => Loadable::Loaded(None),
                    "lyrics-loading" => Loadable::Loading,
                    "lyrics-error" => Loadable::Failed("Connection interrupted".into()),
                    _ => {
                        let mut lyrics = sample_lyrics();
                        lyrics.instrumental = surface == "lyrics-instrumental";
                        Loadable::Loaded(Some(lyrics))
                    }
                };
                if surface == "lyrics-no-playback" {
                    app.remote = None;
                }
            }
            "devices" => app.show_devices = true,
            // Home while Spotify has yet to answer for its shelves.
            "home-loading" => {
                app.home.recently_played = Loadable::Loading;
                app.home.top_artists = Loadable::Loading;
                app.home.new_releases = Loadable::Loading;
                app.home.made_for_you = Loadable::Loading;
                app.home.top_mixes = Loadable::NotLoaded;
            }
            // The device picker's audio outputs, as fastframe-audio lists
            // them on Windows.
            "audio-outputs" => {
                app.show_devices = true;
                app.output_devices = Loadable::Loaded(demo_outputs());
            }
            "sonos-idle" => sonos_devices(app, false),
            "sonos-active" => sonos_devices(app, true),
            // The phone plays instead of the speaker, for captures of how
            // remote playback names and draws the playing device.
            "phone-playing" => {
                for device in &mut app.devices {
                    device.is_active = device.kind == "smartphone";
                }
                if let Some(remote) = &mut app.remote {
                    remote.state.device =
                        app.devices.iter().find(|device| device.is_active).cloned();
                }
            }
            "cast-idle" => cast_devices(app, false),
            "cast-connecting" => cast_devices(app, true),
            // These paired states capture both outcomes of the collection
            // Shuffle click for the PR visual comparison.
            "shuffle-selected" => {
                app.apply(Action::SetShuffle(true), &egui::Context::default());
            }
            "shuffle-started" => {
                app.apply(
                    Action::ShufflePlay("spotify:playlist:pl0".into()),
                    &egui::Context::default(),
                );
            }
            // Two local files in `playlist:pl1`, its third and fifth rows,
            // and no local files folder: both are unavailable.
            "local-rows" => demo_local_rows(app),
            // The same rows, and a local files folder of 128 songs that holds
            // the third row's file but not the fifth's.
            "local-files" => {
                demo_local_rows(app);
                app.settings.local_files_folder = Some("/home/you/Music".into());
                let mut uris: std::collections::HashMap<String, std::path::PathBuf> = (0..127)
                    .map(|n| {
                        (
                            format!("spotify:local:Demo:Demo:Song+{n}:180"),
                            format!("/home/you/Music/Song {n}.mp3").into(),
                        )
                    })
                    .collect();
                uris.insert(
                    crate::app::local_file_key(DEMO_LOCAL_FOUND),
                    "/home/you/Music/Kitchen Demo.mp3".into(),
                );
                app.local_files = Some(("/home/you/Music".into(), std::sync::Arc::new(uris)));
            }
            "rtl" => {
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    for (item, &(title, artist, album)) in
                        page.items.items.iter_mut().zip(RTL_TRACKS)
                    {
                        if let Some(PlayableItem::Track(track)) = &mut item.item {
                            let track = std::sync::Arc::make_mut(track);
                            track.name = title.into();
                            if let Some(first) = track.artists.first_mut() {
                                first.name = artist.into();
                            }
                            if let Some(album_ref) = &mut track.album {
                                album_ref.name = album.into();
                            }
                        }
                    }
                    page.items.revision += 1;
                }
            }
            "german" => {
                app.settings.language =
                    crate::settings::LanguageChoice::Locale(crate::i18n::Locale::German);
                app.locale = crate::i18n::Locale::German;
            }
            "update" => {
                app.update = Some(crate::updates::Release {
                    version: "0.7.1".into(),
                    url: crate::window::DOWNLOAD_PAGE.into(),
                    published_at: None,
                });
            }
            // The update window with a download ready to install.
            "update-ready" => {
                let installation = crate::updates::Installation {
                    executable: "/opt/spotifast/spotifast".into(),
                    kind: crate::updates::Kind::Portable,
                };
                app.update = Some(crate::updates::Release {
                    version: "0.18.0".into(),
                    url: "https://github.com/crmne/spotifast/releases/tag/v0.18.0".into(),
                    published_at: None,
                });
                app.update_support = Some(Ok(installation.clone()));
                app.update_download = crate::updates::DownloadState::Ready(Box::new(
                    crate::updates::Prepared::sample(installation, "0.18.0"),
                ));
                app.show_update = true;
            }
            "settings-equalizer" => {
                app.settings.soloist_enabled = false;
                app.winamp.demo_settings_filter = Some("Equalizer");
            }
            // Show the release information available in a regular build.
            "settings-updates" => {
                app.winamp.demo_settings_filter = Some("Release notes");
            }
            // The update window of a copy that can't update itself, for
            // each way Spotifast is installed.
            "update-aur" | "update-homebrew" | "update-copr" | "update-nixos" | "update-deb"
            | "update-rpm" | "update-flatpak" | "update-appimage" => {
                use crate::updates::{Manager, Notice, Route};
                let version = "0.18.0";
                let file = |name: &str| {
                    format!(
                        "https://github.com/crmne/spotifast/releases/download/v{version}/{name}"
                    )
                };
                let managed = |manager, command: Option<&str>| Route::Managed {
                    manager,
                    command: command.map(str::to_owned),
                };
                let route = match surface {
                    "update-aur" => Some(managed(Manager::Aur, Some("yay -Syu spotifast-bin"))),
                    "update-homebrew" => Some(managed(
                        Manager::HomebrewCask,
                        Some("brew upgrade --cask spotifast"),
                    )),
                    "update-copr" => Some(Route::Copr {
                        command: Some("sudo dnf upgrade --refresh spotifast".into()),
                    }),
                    "update-nixos" => Some(managed(Manager::Nix, None)),
                    "update-deb" => Some(Route::Deb {
                        download: file("spotifast_0.18.0_amd64.deb"),
                        command: "sudo apt install ~/Downloads/spotifast_0.18.0_amd64.deb".into(),
                    }),
                    "update-rpm" => Some(Route::Rpm {
                        command: format!(
                            "sudo dnf install {}",
                            file("spotifast-0.18.0-1.x86_64.rpm")
                        ),
                    }),
                    "update-flatpak" => Some(Route::FlatpakBundle {
                        download: file("spotifast-v0.18.0-x86_64.flatpak"),
                        command:
                            "flatpak install --user ~/Downloads/spotifast-v0.18.0-x86_64.flatpak"
                                .into(),
                    }),
                    _ => None,
                };
                let reason = if route.is_none() {
                    crate::updates::Unsupported::NotWritable
                } else {
                    crate::updates::Unsupported::NotPortable
                };
                app.update = Some(crate::updates::Release {
                    version: version.into(),
                    url: format!("https://github.com/crmne/spotifast/releases/tag/v{version}"),
                    published_at: None,
                });
                app.update_support = Some(Err(Notice {
                    reason: reason.to_string(),
                    route,
                }));
                app.show_update = true;
            }
            "personal-app" => app.dialog = Some(Dialog::PersonalAppIntro),
            "slow-banner" => app.slow_banner = true,
            "audio-key-banner" => app.audio_key_banner = true,
            "many-devices" => {
                app.show_devices = true;
                app.devices.extend((0..40).map(|index| Device {
                    id: Some(format!("speaker-{index}")),
                    name: format!("Speaker {index:02}"),
                    kind: "speaker".into(),
                    ..Default::default()
                }));
            }
            "shortcuts" => app.dialog = Some(Dialog::Shortcuts),
            "premium" => app.dialog = Some(Dialog::PremiumNeeded),
            "edit" => {
                app.dialog = Some(Dialog::EditPlaylist {
                    id: "pl1".into(),
                    name: "Long Way Home".into(),
                    description: "Songs for the road".into(),
                    public: Some(false),
                    cover: Default::default(),
                });
            }
            "create" => {
                app.dialog = Some(Dialog::CreatePlaylist {
                    name: "Autumn drives".into(),
                    public: false,
                    add_uris: vec!["spotify:track:trk1".into()].into(),
                })
            }
            "duplicate" => {
                app.dialog = Some(Dialog::ConfirmPlaylistDuplicates {
                    position: None,
                    playlist_id: "pl1".into(),
                    playlist_name: "Long Way Home".into(),
                    items: vec![PlayableItem::from(track(1))],
                    duplicate_uris: vec!["spotify:track:trk1".into()],
                })
            }
            // A Spotify mix whose songs carry only the epoch Spotify stamps on
            // dates it never recorded.
            "undated-mix" => {
                if let Some(page) = app.playlist_pages.get_mut("pl0") {
                    for item in &mut page.items.items {
                        item.added_at = Some("1970-01-01T00:00:00Z".into());
                    }
                }
            }
            "light" => {
                app.settings.theme = crate::settings::ThemeChoice::Light;
                app.actions.push(Action::SettingsChanged);
            }
            "dark" => {
                app.settings.theme = crate::settings::ThemeChoice::Dark;
                app.actions.push(Action::SettingsChanged);
            }
            // Settings filtered down to the skin cards.
            "settings-skins" => {
                app.winamp.demo_settings_filter = Some("Mini player");
            }
            "settings-player-skins" => {
                app.winamp.demo_settings_filter = Some("Windows Media Player");
            }
            // Follow system on a desktop fixed light or dark (Linux), for
            // shots of the light and dark mode themes.
            "system-light" | "system-dark" => {
                app.settings.theme = crate::settings::ThemeChoice::System;
                app.settings.custom_theme = None;
                #[cfg(target_os = "linux")]
                {
                    app.system_appearance = Some(crate::appearance::SystemAppearance::fixed(
                        surface == "system-dark",
                    ));
                }
                app.actions.push(Action::SettingsChanged);
            }
            "song-top-result" => {
                if let Loadable::Loaded(results) = &mut app.search.results {
                    std::sync::Arc::make_mut(results).artists = None;
                }
            }
            "finite-playlist" => {
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    let seed = page.items.items.clone();
                    page.items.items = seed.iter().cycle().take(50).cloned().collect();
                    page.items.total = Some(1000);
                    page.items.next_offset = Some(50);
                    page.items.revision += 1;
                    if let Some(playlist) = page.playlist.get_mut() {
                        playlist.tracks = Some(crate::api::models::TrackCount { total: 1000 });
                    }
                }
            }
            "focus" => app.settings.sidebar_visible = false,
            // A cold start: no device is playing anything, and all the app
            // has is the song the last session ended on.
            "resume" => {
                app.remote = None;
                app.resume_context = Some("spotify:playlist:pl1".into());
                app.resume_track = Some("spotify:track:trk0".into());
                app.resume_position_ms = 19_566;
            }
            // The same cold start, one press of Next in: the song moved on
            // and nothing started playing.
            "resume-next" => {
                app.remote = None;
                app.resume_context = Some("spotify:playlist:pl1".into());
                app.resume_track = Some("spotify:track:trk0".into());
                app.resume_position_ms = 19_566;
                app.actions.push(Action::Next);
            }
            // Use the built-in skin for deterministic screenshots.
            "winamp" | "winamp-bars" | "winamp-scope" | "winamp-turkish" => {
                app.settings.winamp_window = true;
                app.settings.skin = None;
                // Two screen pixels per skin pixel, whatever the display, so
                // captures match the pages that show them.
                app.settings.skin_scale = Some(2);
                if surface == "winamp-turkish"
                    && let Some(remote) = &mut app.remote
                    && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                {
                    // A dotless i must keep the skin font for the whole title.
                    let track = std::sync::Arc::make_mut(track);
                    track.name = "Tokyo Manifesto".into();
                    track.duration_ms = 265_000;
                    track.artists[0].name = "Cihangir Eryıldız".into();
                }
                if matches!(surface, "winamp-bars" | "winamp-scope") {
                    app.settings.vis = if surface == "winamp-bars" {
                        crate::settings::VisMode::Bars
                    } else {
                        crate::settings::VisMode::Scope
                    };
                    play_here(app);
                    app.local.playback = crate::player::Playback::Playing;
                    app.winamp.tap.push(&demo_sound(), 1.0);
                }
            }
            surface if surface.starts_with("wmp-run=") => {
                // `|` stands for the comma that separates surfaces.
                let script = surface["wmp-run=".len()..].replace('|', ",");
                app.winamp.demo_scripts.push(script);
            }
            surface if surface.starts_with("wmp-skin=") => {
                // Through the skins folder, as the real load path reads it.
                let path = std::path::Path::new(&surface["wmp-skin=".len()..]);
                let placed = place_skin(path, &app.dirs.skins_dir());
                if let Err(error) = &placed {
                    log::warn!("the demo left {} alone: {error}", path.display());
                }
                if let Ok(name) = placed {
                    app.settings.winamp_window = true;
                    app.settings.skin = Some(name);
                    app.settings.skin_scale = Some(1);
                    app.settings.vis = crate::settings::VisMode::Bars;
                    play_here(app);
                    app.local.playback = crate::player::Playback::Playing;
                    app.winamp.tap.push(&demo_sound(), 1.0);
                    app.winamp.demo_sounding = true;
                }
            }
            // MilkDrop with something to answer, beside a skin: give it
            // after the skin, whose window the Winamp frame then opens from.
            "milkdrop-framed" => {
                app.settings.milkdrop_open = true;
                app.settings.skin_scale = Some(2);
                app.winamp.demo_sounding = true;
            }
            // Full screen lyrics with MilkDrop behind them, on whatever is
            // in the demo's presets folder.
            "lyrics-immersive" => {
                app.demo_lyrics_milkdrop(true);
                app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
                app.winamp.demo_sounding = true;
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
                app.actions.push(crate::model::Action::EnterImmersive);
            }
            "lyrics-milkdrop" | "lyrics-art" => {
                app.demo_lyrics_milkdrop(surface == "lyrics-milkdrop");
                app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
                app.winamp.demo_sounding = true;
                play_here(app);
                app.local.playback = crate::player::Playback::Playing;
            }
            "playlist" => app.settings.playlist_open = true,
            "shade" => app.settings.winamp_shaded = true,
            "playlist-shade" => app.settings.playlist_shaded = true,
            "eq" => {
                app.settings.eq_open = true;
                app.settings.eq_on = true;
                app.settings.eq_bands_db = crate::eq::PRESETS[13].bands_db;
            }
            "presets" => app.winamp.open_presets = true,
            // A headphone correction saved as a preset, and in use.
            "eq-user-presets" => {
                let bands_db = [1.2, 0.0, -1.9, -2.0, 0.0, 1.6, 1.6, 2.6, 0.0, -4.4];
                app.settings.eq_user_presets = vec![crate::settings::UserEqPreset {
                    name: "AirPods".into(),
                    preamp_db: -3.0,
                    bands_db,
                }];
                app.settings.eq_on = true;
                app.settings.eq_preamp_db = -3.0;
                app.settings.eq_bands_db = bands_db;
            }
            "art" => app.settings.art_expanded = true,
            "folders" => {
                use crate::player::RootlistEntry;
                let uri = |index: usize| format!("spotify:playlist:pl{index}");
                app.rootlist = vec![
                    RootlistEntry::FolderStart {
                        id: "f1".into(),
                        name: "Focus".into(),
                    },
                    RootlistEntry::Playlist(uri(1)),
                    RootlistEntry::Playlist(uri(2)),
                    RootlistEntry::FolderEnd,
                    RootlistEntry::FolderStart {
                        id: "f2".into(),
                        name: "Weekend".into(),
                    },
                    RootlistEntry::Playlist(uri(3)),
                    RootlistEntry::FolderEnd,
                    RootlistEntry::Playlist(uri(4)),
                    RootlistEntry::Playlist(uri(5)),
                ];
                app.collapsed_folders = vec!["f2".into()];
            }
            "small" => app.settings.skin_scale = Some(1),
            "windows-taskbar" => app.demo_windows_controls = true,
            "start-in-tray" => {
                app.autostart = Some(fastframe_autostart::State::On(
                    fastframe_autostart::Start::Hidden,
                ));
            }
            "compact" => {
                app.settings.sidebar_compact = true;
                app.settings.tracklist_compact = true;
            }
            "eq-shade" => {
                app.settings.eq_open = true;
                app.settings.eq_shaded = true;
            }
            "milkdrop" => app.settings.milkdrop_open = true,
            "pins" => {
                app.settings.pinned_contexts =
                    vec!["spotify:playlist:pl2".into(), "spotify:playlist:pl4".into()];
            }
            "sorted" => {
                app.table_sorts.insert(
                    Page::Playlist("pl1".into()),
                    crate::model::TableSort {
                        column: crate::model::SortColumn::Added,
                        ascending: false,
                    },
                );
            }
            "lyrics" | "lyrics-fullscreen" => {
                app.lyrics_uri = app.now_playing().map(|now| now.uri);
                app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
                app.lyrics_following = true;
                app.show_lyrics_panel = true;
                if surface == "lyrics-fullscreen" {
                    app.actions.push(Action::SetLyricsFullscreen(true));
                }
            }
            // Full-screen lyrics drawn in the window as it is, for shots at
            // a chosen size, which a real full screen would override.
            "lyrics-fullscreen-view" | "lyrics-fullscreen-instrumental" => {
                app.lyrics_uri = app.now_playing().map(|now| now.uri);
                let mut lyrics = sample_lyrics();
                lyrics.instrumental = surface == "lyrics-fullscreen-instrumental";
                app.lyrics = Loadable::Loaded(Some(lyrics));
                app.lyrics_following = true;
                app.show_lyrics_panel = true;
                app.lyrics_fullscreen = Some(false);
            }
            // Emoji in titles, artists, playlist names and lyrics: joined
            // sequences, skin tones, flags and keycaps. Give it after
            // `lyrics` to put emoji in the words too.
            "emoji" => {
                let titles = [
                    ("Road Trip 🚗💨", "The Wanderers 🌵"),
                    ("Family 👨‍👩‍👧 Sunday", "Kasia 👋🏽"),
                    ("🇮🇹 Estate", "Nove 9️⃣"),
                    ("Heartbeat ❤️‍🔥", "Pulse"),
                    ("Rainbow 🏳️‍🌈 Parade", "Colours ✨"),
                    ("Night Drive 🌙", "Neon 🎧"),
                ];
                let rename = |track: &mut Track, (title, artist): (&str, &str)| {
                    track.name = title.to_string();
                    if let Some(first) = track.artists.first_mut() {
                        first.name = artist.to_string();
                    }
                };
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    for (entry, names) in page.items.items.iter_mut().zip(titles) {
                        if let Some(PlayableItem::Track(track)) = &mut entry.item {
                            rename(std::sync::Arc::make_mut(track), names);
                        }
                    }
                    page.items.revision += 1;
                }
                if let Loadable::Loaded(queue) = &mut app.queue {
                    for (item, names) in queue.queue.iter_mut().zip(titles) {
                        if let PlayableItem::Track(track) = item {
                            rename(std::sync::Arc::make_mut(track), names);
                        }
                    }
                }
                if let Some(remote) = &mut app.remote
                    && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                {
                    rename(std::sync::Arc::make_mut(track), titles[0]);
                }
                if let Some(track) = app.track_cache.get_mut("trk0") {
                    rename(track, titles[0]);
                }
                if let Loadable::Loaded(playlists) = &mut app.library.playlists {
                    let names = ["☕ Morning", "Gym 💪🏿", "🎄 Christmas"];
                    for (playlist, name) in playlists.iter_mut().skip(3).zip(names) {
                        playlist.name = name.to_string();
                    }
                }
                // Text fields: the top bar's search and, with `create`, the
                // new playlist's name.
                app.search.query = "road trip 🚗".into();
                if let Some(Dialog::CreatePlaylist { name, .. }) = &mut app.dialog {
                    *name = "Autumn drives 🍂🚗".into();
                }
                if let Loadable::Loaded(Some(lyrics)) = &mut app.lyrics {
                    let marks = ["🌃", "🪟", "📻", "🛣️", "⛽", "🗺️", "🌌", "🥰"];
                    for (line, mark) in lyrics.lines.iter_mut().zip(marks.iter().cycle()) {
                        line.text = format!("{} {mark}", line.text);
                    }
                }
            }
            // Titles in scripts the interface font does not cover.
            "scripts" => {
                let titles = [
                    ("\u{591c}\u{306b}\u{99c6}\u{3051}\u{308b}", "YOASOBI"),
                    (
                        "\u{8d77}\u{98ce}\u{4e86}",
                        "\u{4e70}\u{8fa3}\u{6912}\u{4e5f}\u{7528}\u{5238}",
                    ),
                    (
                        "\u{bd04}\u{c5ec}\u{b984}\u{ac00}\u{c744}\u{aca8}\u{c6b8} (Still Life)",
                        "BIGBANG",
                    ),
                    (
                        "\u{6253}\u{4e0a}\u{82b1}\u{706b}",
                        "DAOKO, \u{7c73}\u{6d25}\u{7384}\u{5e2b}",
                    ),
                    (
                        "\u{5149}\u{5e74}\u{4e4b}\u{5916}",
                        "G.E.M. \u{9093}\u{7d2b}\u{68cb}",
                    ),
                    ("\u{bc24}\u{d3b8}\u{c9c0}", "IU"),
                    ("Lemon", "\u{7c73}\u{6d25}\u{7384}\u{5e2b}"),
                    (
                        "\u{7ea2}\u{8272}\u{9ad8}\u{8ddf}\u{978b}",
                        "\u{8521}\u{5065}\u{96c5}",
                    ),
                ];
                let rename = |track: &mut Track, (title, artist): (&str, &str)| {
                    track.name = title.to_string();
                    track.artists = vec![ArtistRef {
                        id: None,
                        name: artist.to_string(),
                        uri: None,
                    }];
                };
                if let Some(page) = app.playlist_pages.get_mut("pl1") {
                    for (entry, names) in page.items.items.iter_mut().zip(titles) {
                        if let Some(PlayableItem::Track(track)) = &mut entry.item {
                            rename(std::sync::Arc::make_mut(track), names);
                        }
                    }
                }
                if let Loadable::Loaded(queue) = &mut app.queue {
                    for (item, names) in queue.queue.iter_mut().zip(titles) {
                        if let PlayableItem::Track(track) = item {
                            rename(std::sync::Arc::make_mut(track), names);
                        }
                    }
                }
                if let Some(remote) = &mut app.remote
                    && let Some(PlayableItem::Track(track)) = &mut remote.state.item
                {
                    rename(std::sync::Arc::make_mut(track), titles[0]);
                }
                if let Some(track) = app.track_cache.get_mut("trk0") {
                    rename(track, titles[0]);
                }
                if let Loadable::Loaded(playlists) = &mut app.library.playlists {
                    let names = [
                        "\u{901a}\u{52e4}\u{306e}BGM",
                        "\u{7761}\u{524d}\u{6b4c}\u{5355}",
                        "\u{cd9c}\u{adfc}\u{ae38} \u{d50c}\u{b808}\u{c774}\u{b9ac}\u{c2a4}\u{d2b8}",
                    ];
                    for (playlist, name) in playlists.iter_mut().skip(3).zip(names) {
                        playlist.name = name.to_string();
                    }
                }
            }
            // A Spotify app of one's own, in use.
            "faster" => {
                let id = "8f2c1d0e4a6b4c3d9e7f5a1b2c3d4e5f".to_string();
                app.settings.web_client_id = Some(id.clone());
                app.web_app = Some(id);
            }
            _ => {}
        }
    }
    // Fixtures assign panel flags directly, bypassing the toggles' mutual
    // exclusion: the queue wins, so staged states never show both panels.
    if app.show_queue_panel {
        app.show_lyrics_panel = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use std::sync::Arc;

    fn ui_fixture(case: &str) -> (egui::Context, App) {
        let (ctx, app, _) = attached_app(case, egui::Context::default());
        (ctx, app)
    }

    fn attached_app(case: &str, ctx: egui::Context) -> (egui::Context, App, crate::backend::Waker) {
        let waker = crate::backend::Waker::default();
        waker.attach(&ctx);
        let mut app = crate::app::tests::isolated_app(&waker, case);
        app.attach(&ctx);
        (ctx, app, waker)
    }

    #[test]
    fn concurrent_frames_with_the_same_case_use_independent_profiles() {
        let (_, first, _) = blank_app("repeat");
        let (_, second, _) = blank_app("repeat");
        let root = first.dirs.config.parent().unwrap().to_owned();
        let other = second.dirs.config.parent().unwrap().to_owned();
        assert_ne!(root, other);
        assert!(root.is_dir() && other.is_dir());
        drop(first);
        assert!(!root.exists() && other.is_dir());
        drop(second);
        assert!(!other.exists());
    }

    fn accessible_app(name: &str) -> (egui::Context, App) {
        let (ctx, mut app, _) = blank_app(name);
        populate(&mut app);
        (ctx, app)
    }

    fn blank_app(name: &str) -> (egui::Context, App, crate::backend::Waker) {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let (ctx, mut app, waker) = attached_app(name, ctx);
        // These frames never advance the clock or take pictures.
        app.reveal_theme_changes = false;
        (ctx, app, waker)
    }

    fn painted_label<'a>(
        shape: &'a egui::epaint::Shape,
        text: &str,
    ) -> Option<&'a egui::epaint::TextShape> {
        match shape {
            egui::epaint::Shape::Text(s) if s.galley.job.text == text => Some(s),
            egui::epaint::Shape::Vec(children) => {
                children.iter().find_map(|s| painted_label(s, text))
            }
            _ => None,
        }
    }

    #[test]
    fn long_hero_titles_stay_in_bounds_and_expose_the_full_name() {
        let (ctx, mut app) = accessible_app("hero-titles");
        let title = "A very long name • Длинное название ".repeat(20);
        app.artist_pages
            .get_mut("art0")
            .unwrap()
            .artist
            .get_mut()
            .unwrap()
            .name = title.clone();
        app.album_pages
            .get_mut("alb0")
            .unwrap()
            .album
            .get_mut()
            .unwrap()
            .name = title.clone();
        app.playlist_pages
            .get_mut("pl1")
            .unwrap()
            .playlist
            .get_mut()
            .unwrap()
            .name = title.clone();
        for width in [240.0, 380.0, 500.0, 760.0, 1280.0] {
            for page in [
                Page::Artist("art0".into()),
                Page::Album("alb0".into()),
                Page::Playlist("pl1".into()),
            ] {
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 720.0));
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ui| match &page {
                        Page::Artist(id) => crate::ui::artist::show(&mut app, ui, id, None),
                        Page::Playlist(id) => crate::ui::collection::playlist(&mut app, ui, id),
                        Page::Album(id) => crate::ui::collection::album(&mut app, ui, id),
                        _ => unreachable!(),
                    },
                );
                out.textures_delta.clear();
                let text = out
                    .shapes
                    .iter()
                    .find_map(|s| painted_label(&s.shape, &title))
                    .unwrap_or_else(|| panic!("missing title on {page:?} at {width}"));
                let bounds = text.galley.rect.translate(text.pos.to_vec2());
                assert!(
                    screen.expand(0.5).contains_rect(bounds),
                    "{page:?} at {width}: {bounds:?}"
                );
                assert!(text.galley.rows.len() <= 2 && text.galley.elided);
                let tree = out.platform_output.accesskit_update.unwrap();
                assert!(
                    tree.nodes
                        .iter()
                        .any(|(_, n)| n.label() == Some(title.as_str())
                            || n.value() == Some(title.as_str())),
                    "missing accessible title on {page:?} at {width}"
                );
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn narrow_library_ellipsizes_labels_and_keeps_full_accessible_names() {
        use crate::i18n::Locale;

        for (locale, title) in [
            (
                Locale::English,
                "A long playlist title that cannot fit beside the pin",
            ),
            (
                Locale::Russian,
                "Длинное название плейлиста рядом со значком закрепления",
            ),
        ] {
            let (ctx, mut app) = accessible_app("library-overflow");
            let mut item = playlist(1);
            item.name = title.into();
            let owner = "Very long playlist owner name";
            item.owner.display_name = Some(owner.into());
            let subtitle =
                crate::i18n::gettext(locale, "Playlist • {owner}").replace("{owner}", owner);
            app.locale = locale;
            app.settings.sidebar_width = crate::ui::SIDEBAR_MIN_WIDTH;
            app.settings.sidebar_grid = false;
            app.settings.pinned_contexts = vec![item.uri.clone()];
            app.library.playlists = Loadable::Loaded(vec![item]);
            for compact in [false, true] {
                app.settings.sidebar_compact = compact;
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 800.0),
                        )),
                        ..Default::default()
                    },
                    |ui| crate::ui::sidebar::show(&mut app, ui),
                );
                out.textures_delta.clear();
                let tree = out.platform_output.accesskit_update.as_ref().unwrap();
                let row = tree
                    .nodes
                    .iter()
                    .find(|(_, n)| n.label() == Some(title))
                    .and_then(|(_, n)| n.bounds())
                    .expect("full accessible name");
                let painted = |text| {
                    out.shapes
                        .iter()
                        .find_map(|s| painted_label(&s.shape, text))
                };
                for text in [title, subtitle.as_str()] {
                    if compact && text != title {
                        assert!(painted(text).is_none());
                        continue;
                    }
                    let line = painted(text).expect("visible row text");
                    assert_eq!(line.galley.rows.len(), 1);
                    assert!(line.galley.rows[0].text().ends_with(crate::bidi::ELLIPSIS));
                    let end = line.pos.x + line.galley.size().x;
                    assert!(f64::from(end) <= row.x1 - 27.5, "overlap at {end}");
                }
            }
            app.backend.shutdown();
        }
    }

    /// #576: the Library heading never runs under the header's buttons. It
    /// shrinks a little for a long translation and gives way entirely in
    /// the narrowest sidebar, but stays where there is room.
    #[test]
    fn the_library_heading_never_overlaps_its_buttons() {
        fn texts(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::epaint::Shape::Text(text) => out.push((
                    text.galley.job.text.clone(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| texts(shape, out));
                }
                _ => {}
            }
        }
        for locale in [crate::i18n::Locale::English, crate::i18n::Locale::German] {
            for width in [210.0, 250.0, 420.0] {
                let (ctx, mut app) = accessible_app("library-heading");
                app.locale = locale;
                app.settings.sidebar_width = width;
                let heading = crate::i18n::gettext(locale, "Library").into_owned();
                let search = crate::i18n::gettext(locale, "Search Your Library").into_owned();
                let mut last = None;
                for _ in 0..2 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(1280.0, 800.0),
                            )),
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                    last = Some(output);
                }
                let output = last.unwrap();
                let mut drawn = Vec::new();
                output
                    .shapes
                    .iter()
                    .for_each(|shape| texts(&shape.shape, &mut drawn));
                let label = drawn
                    .iter()
                    .find(|(text, rect)| *text == heading && rect.top() < 300.0)
                    .map(|(_, rect)| *rect);
                let tree = output.platform_output.accesskit_update.unwrap();
                let button = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| node.label() == Some(search.as_str()))
                    .and_then(|(_, node)| node.bounds())
                    .expect("the Search Your Library button");
                if let Some(label) = label {
                    assert!(
                        f64::from(label.right()) <= button.x0,
                        "{locale:?} at {width}: the heading ends at {} but the button starts at {}",
                        label.right(),
                        button.x0
                    );
                }
                if width >= 250.0 {
                    assert!(
                        label.is_some(),
                        "{locale:?} at {width}: the heading has room"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn change_cover_button_dispatches_the_native_picker_action() {
        let (ctx, mut app) = accessible_app("cover-button");
        app.dialog = Some(Dialog::EditPlaylist {
            id: "pl1".into(),
            name: "Test".into(),
            description: String::new(),
            public: Some(false),
            cover: Default::default(),
        });
        let _ = accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let button = accessible_node(&tree, "Change cover", egui::accesskit::Role::Button);
        let _ = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                button,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        let Some(Dialog::EditPlaylist { cover, .. }) = &app.dialog else {
            panic!()
        };
        assert!(cover.request.is_some());
        app.backend.shutdown();
    }

    #[test]
    fn cover_editing_fits_large_and_narrow_windows_in_both_themes() {
        for (width, height) in [(1240.0, 800.0), (760.0, 520.0)] {
            for light in [false, true] {
                let (ctx, mut app) = accessible_app("cover-dialog");
                app.open(Page::Playlist("pl1".into()));
                app.dialog = Some(Dialog::EditPlaylist {
                    id: "pl1".into(),
                    name: "Test".into(),
                    description: String::new(),
                    public: Some(false),
                    cover: Default::default(),
                });
                if light {
                    app.settings.theme = crate::settings::ThemeChoice::Light;
                    app.actions.push(Action::SettingsChanged);
                }
                if let Some(Dialog::EditPlaylist { cover, .. }) = &mut app.dialog {
                    cover.error = Some("Spotify refused this cover. Check that you own the playlist, then sign in again to grant image upload permission.".into());
                }
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, height),
                            )),
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                }
                let rect = app.dialog_rect.unwrap();
                assert!(rect.left() >= 0.0 && rect.top() >= 0.0, "{rect:?}");
                assert!(rect.right() <= width && rect.bottom() <= height, "{rect:?}");
                app.backend.shutdown();
            }
        }
    }

    fn accessible_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> egui::accesskit::TreeUpdate {
        accessible_frame_height(ctx, app, events, 800.0)
    }

    fn accessible_frame_height(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        height: f32,
    ) -> egui::accesskit::TreeUpdate {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, height),
                )),
                events,
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();
        output
            .platform_output
            .accesskit_update
            .expect("screen-reader tree")
    }

    #[test]
    fn artist_upcoming_card_opens_countdown_without_saving_or_playing() {
        let (ctx, mut app) = accessible_app("artist-upcoming");
        let uri = "spotify:prerelease:08LfxqlFRyEpd5h32mB8ho";
        let release_unix = Timestamp::now().as_second() + 14 * 86400;
        app.artist_prereleases.insert(
            artist(0).uri,
            crate::prerelease::UpcomingRelease {
                uri: uri.into(),
                name: "A new chapter".into(),
                images: image(1),
                release_unix,
            },
        );
        app.open(Page::Artist("art0".into()));
        let _ = accessible_frame_height(&ctx, &mut app, vec![], 1200.0);
        let tree = accessible_frame_height(&ctx, &mut app, vec![], 1200.0);
        let button = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Button
                    && node
                        .label()
                        .is_some_and(|label| label.starts_with("Release countdown: A new chapter"))
            })
            .expect("upcoming release is an accessible button")
            .0;
        let saved_before = app.saved.clone();
        let playing_before = app.playing_context_uri();
        let _ = accessible_frame_height(
            &ctx,
            &mut app,
            vec![accessible_action(
                button,
                egui::accesskit::Action::Click,
                None,
            )],
            1200.0,
        );
        assert_eq!(app.pending_spotify_link(), Some(uri));
        assert_eq!(
            app.saved, saved_before,
            "opening the countdown does not pre-save"
        );
        assert_eq!(
            app.playing_context_uri(),
            playing_before,
            "opening the countdown does not play"
        );
        app.backend.shutdown();
    }

    fn accessible_node(
        tree: &egui::accesskit::TreeUpdate,
        label: &str,
        role: egui::accesskit::Role,
    ) -> egui::accesskit::NodeId {
        use egui::accesskit::Role;
        // fastframe-ui names its menu rows menu items, its checked menu
        // rows menu item check boxes and its switches switches, where
        // Spotifast's own widgets said button and check box.
        let same = |found: Role| {
            found == role
                || (role == Role::Button
                    && matches!(found, Role::MenuItem | Role::MenuItemCheckBox))
                || (role == Role::CheckBox
                    && matches!(found, Role::Switch | Role::MenuItemCheckBox))
        };
        tree.nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label) && same(node.role()))
            .unwrap_or_else(|| {
                let named: Vec<_> = tree
                    .nodes
                    .iter()
                    .filter_map(|(_, node)| Some((node.label()?, node.role())))
                    .collect();
                panic!("missing {label:?} with role {role:?} among {named:?}")
            })
            .0
    }

    fn accessible_action(
        target: egui::accesskit::NodeId,
        action: egui::accesskit::Action,
        data: Option<egui::accesskit::ActionData>,
    ) -> egui::Event {
        egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: target,
            action,
            data,
        })
    }

    fn keyboard(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn application_menu_translates_commands_and_keeps_keyboard_targets_visible() {
        use crate::i18n::{LOCALES, Locale, gettext};
        use egui::{Key, Modifiers, accesskit::Role};
        let (ctx, mut app) = accessible_app("application-menu-navigation");
        app.backend.set_offline(true);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(304.0, 208.0));
        let draw = |app: &mut App, events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            out.textures_delta.clear();
            out.platform_output.accesskit_update.unwrap()
        };
        let open = |app: &mut App| {
            draw(app, vec![]);
            draw(
                app,
                pointer_click(egui::pos2(24.0, 28.0), egui::PointerButton::Primary),
            );
            draw(app, vec![]);
            draw(app, vec![])
        };
        app.locale = Locale::German;
        let tree = open(&mut app);
        accessible_node(&tree, "Befehle (Ctrl+K)", Role::MenuItem);
        for &locale in LOCALES {
            app.locale = locale;
            let tree = draw(&mut app, vec![]);
            accessible_node(
                &tree,
                &gettext(locale, "Command Palette (Ctrl+K)"),
                Role::MenuItem,
            );
            accessible_node(
                &tree,
                &gettext(locale, "Local only until exit"),
                Role::MenuItemCheckBox,
            );
        }
        let press = |app: &mut App, key| {
            draw(app, vec![keyboard(key, Modifiers::NONE)]);
            draw(app, vec![])
        };
        press(&mut app, Key::End);
        for _ in 0..15 {
            draw(&mut app, vec![]);
        }
        let tree = draw(&mut app, vec![]);
        let quit = accessible_node(&tree, &gettext(app.locale, "Quit"), Role::MenuItem);
        assert_eq!(tree.focus, quit);
        let bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == quit)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        assert!(
            bounds.y0 >= 0.0 && bounds.y1 <= screen.bottom() as f64 + 0.5,
            "{bounds:?}"
        );
        for _ in 0..4 {
            press(&mut app, Key::ArrowUp);
        }
        let tree = draw(&mut app, vec![]);
        let local = gettext(app.locale, "Local only until exit");
        let target = accessible_node(&tree, &local, Role::MenuItemCheckBox);
        assert_eq!(tree.focus, target);
        assert!(!app.backend.local_output_only);
        press(&mut app, Key::Enter);
        assert!(app.backend.local_output_only);
        let tree = open(&mut app);
        let target = accessible_node(&tree, &local, Role::MenuItemCheckBox);
        assert_eq!(
            tree.nodes
                .iter()
                .find(|(id, _)| *id == target)
                .unwrap()
                .1
                .toggled(),
            Some(egui::accesskit::Toggled::True)
        );
        press(&mut app, Key::Escape);
        assert!(app.backend.local_output_only);
        app.backend.shutdown();
    }

    #[test]
    fn application_menu_keeps_focus_when_the_memory_reading_changes() {
        use egui::{Key, Modifiers, accesskit::Role};
        let (ctx, mut app) = accessible_app("application-menu-ram");
        app.backend.set_offline(true);
        app.open(Page::Artist("art0".into()));
        let sample = |size: f64| {
            ctx.data_mut(|data| {
                data.insert_temp(
                    egui::Id::unique("menu-working-set"),
                    (std::time::Instant::now(), Some(size)),
                )
            });
        };
        sample(99.0);
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(egui::pos2(27.0, 28.0), egui::PointerButton::Primary),
        );
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![keyboard(Key::Home, Modifiers::NONE)]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let row = accessible_node(&tree, "Clear cache · RAM 99 MiB", Role::MenuItem);
        assert_eq!(tree.focus, row);
        sample(100.0);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(
            accessible_node(&tree, "Clear cache · RAM 100 MiB", Role::MenuItem),
            row
        );
        assert_eq!(tree.focus, row);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(Key::ArrowDown, Modifiers::NONE)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(
            tree.focus,
            accessible_node(&tree, "Command Palette (Ctrl+K)", Role::MenuItem)
        );
        accessible_frame(&ctx, &mut app, vec![keyboard(Key::Enter, Modifiers::NONE)]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(crate::ui::palette::is_open(&ctx));
        assert_eq!(app.page(), &Page::Artist("art0".into()));
        accessible_frame(&ctx, &mut app, vec![keyboard(Key::Enter, Modifiers::NONE)]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(!crate::ui::palette::is_open(&ctx));
        assert_eq!(app.page(), &Page::Home);
        app.backend.shutdown();
    }

    #[cfg(windows)]
    #[test]
    fn ellipsis_menu_stays_open_across_artist_frames() {
        let (ctx, mut app) = accessible_app("artist-ellipsis");
        app.open(Page::Artist("art0".into()));
        let mut frame = |events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            out.textures_delta.clear();
            menu_text(&out)
        };
        let pos = egui::pos2(27.0, 28.0);
        frame(vec![]);
        frame(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        frame(vec![]);
        let mut times = Vec::new();
        for _ in 0..60 {
            let start = std::time::Instant::now();
            let text = frame(vec![]);
            times.push(start.elapsed().as_micros());
            assert!(
                text.iter().any(|(s, _)| s.contains("Ctrl+K")),
                "menu closed unexpectedly"
            );
            assert!(
                text.iter().any(|(s, _)| s == "Clear cache")
                    && text
                        .iter()
                        .any(|(s, _)| s.starts_with("RAM ") && s.ends_with(" MiB")),
                "missing working set"
            );
        }
        times.sort_unstable();
        eprintln!(
            "artist menu, 60 UI frames with AccessKit, median {} us, p95 {} us",
            times[29], times[56]
        );
        app.backend.shutdown();
    }

    #[cfg(all(windows, feature = "demo"))]
    #[test]
    fn home_probe_stays_paused_without_menu_or_navigation_events() {
        let (ctx, mut app) = accessible_app("paused-home-probe");
        runtime::start_home(&mut app, std::time::Duration::from_secs(60));
        assert!(app.show_queue_panel);
        for _ in 0..170 {
            let mut input = egui::RawInput::default();
            app.runtime_probe.as_mut().unwrap().input(&mut input);
            assert!(input.events.is_empty());
            let mut out = ctx.run_ui(input, |_| app.background_frame(&ctx));
            app.runtime_probe.as_mut().unwrap().frame_done(&out);
            out.textures_delta.clear();
            assert_eq!(app.page(), &Page::Home);
            assert_eq!(app.local.playback, crate::player::Playback::Paused);
            assert!(!app.hide_intent);
        }
        app.backend.shutdown();
    }

    #[cfg(all(windows, feature = "demo"))]
    #[test]
    fn menu_probe_records_two_visible_outputs_even_with_extra_layout_passes() {
        let (ctx, mut app) = accessible_app("artist-menu-probe");
        runtime::start(&mut app, 1, std::time::Duration::from_secs(2));
        for frame in 0..90 {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                ..Default::default()
            };
            app.runtime_probe.as_mut().unwrap().input(&mut input);
            let mut out = ctx.run_ui(input, |ui| {
                app.background_frame(&ctx);
                let start = Instant::now();
                app.frame_ui(ui);
                app.runtime_probe.as_mut().unwrap().drawn(start.elapsed());
                if frame == 8 && ctx.current_pass_index() == 0 {
                    ctx.request_discard("exercise repeated layout on press");
                }
            });
            app.runtime_probe.as_mut().unwrap().frame_done(&out);
            let open = menu_text(&out).iter().any(|(s, _)| s.contains("Ctrl+K"));
            out.textures_delta.clear();
            match frame {
                16 | 60 => assert!(open, "missing menu at frame {frame}"),
                50 | 89 => assert!(!open, "menu stayed open at frame {frame}"),
                _ => {}
            }
        }
        app.backend.shutdown();
    }

    #[test]
    #[ignore = "long-running offline memory probe, run in a dedicated test process"]
    fn offline_navigation_memory_probe() {
        let (mut ctx, mut app, waker) = blank_app("memory-probe");
        populate(&mut app);
        let pages = [
            Page::Home,
            Page::Playlist("pl1".into()),
            Page::Artist("art0".into()),
            Page::Album("alb0".into()),
            Page::LikedSongs,
        ];
        app.remote.as_mut().unwrap().state.is_playing = false;
        let before = app.now_playing().map(|n| (n.uri.clone(), n.playing));
        for cycle in 1..=1000 {
            // Keep the mock snapshot fresh over a multi-minute run.
            app.remote.as_mut().unwrap().received_at = Instant::now();
            for _ in 0..10 {
                for page in &pages {
                    app.open(page.clone());
                    for _ in 0..3 {
                        // Match the native event loop. Rendering alone leaves
                        // artwork results queued until the end of the run.
                        app.handle_events();
                        accessible_frame(&ctx, &mut app, vec![]);
                    }
                }
            }
            eprintln!(
                "cycle={cycle} active_mib={:?}",
                crate::theme::process_ram_mb()
            );
            // Mirror fastframe's Shell and Lease. Otherwise artwork wakes
            // accumulate in the first context after it stops drawing.
            waker.detach();
            app.window_gone();
            assert_eq!(app.table_rows_retained_bytes(), 0);
            drop(ctx);
            eprintln!(
                "cycle={cycle} hidden_mib={:?}",
                crate::theme::process_ram_mb()
            );
            ctx = egui::Context::default();
            ctx.enable_accesskit();
            waker.attach(&ctx);
            app.attach(&ctx);
        }
        assert_eq!(
            before,
            app.now_playing().map(|n| (n.uri.clone(), n.playing))
        );
        app.backend.shutdown();
    }

    #[test]
    fn palette_escape_and_shortcuts_leave_the_underlying_page_alone() {
        use crate::ui::palette;
        let (ctx, mut app) = accessible_app("palette-isolation");
        app.backend.set_offline(true);
        app.open(Page::Artist("art0".into()));
        app.lyrics_fullscreen = Some(false);
        let press = |key, modifiers| vec![keyboard(key, modifiers)];
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(
            &ctx,
            &mut app,
            press(egui::Key::K, egui::Modifiers::COMMAND),
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(palette::is_open(&ctx));
        accessible_frame(
            &ctx,
            &mut app,
            press(egui::Key::Escape, egui::Modifiers::NONE),
        );
        assert!(!palette::is_open(&ctx));
        assert_eq!(app.lyrics_fullscreen, Some(false));
        app.lyrics_fullscreen = None;
        accessible_frame(
            &ctx,
            &mut app,
            press(egui::Key::K, egui::Modifiers::COMMAND),
        );
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(
            &ctx,
            &mut app,
            press(egui::Key::Comma, egui::Modifiers::COMMAND),
        );
        assert!(palette::is_open(&ctx));
        assert_eq!(app.page(), &Page::Artist("art0".into()));
        app.backend.shutdown();
    }

    #[test]
    fn palette_fits_small_windows_and_keeps_keyboard_selection_visible() {
        use crate::i18n::{Locale, gettext};
        use crate::ui::palette;
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("palette-fit");
        app.backend.set_offline(true);
        for locale in [Locale::Russian, Locale::English] {
            app.locale = locale;
            for colors in [
                crate::theme::Palette::dark(),
                crate::theme::Palette::light(),
            ] {
                app.palette = colors;
                crate::theme::apply(&ctx, &colors);
                for (width, height) in [
                    (304.0, 208.0),
                    (380.0, 260.0),
                    (760.0, 520.0),
                    (1280.0, 800.0),
                    (3840.0, 2160.0),
                ] {
                    let screen =
                        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
                    let mut draw = |events| {
                        let mut out = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                events,
                                ..Default::default()
                            },
                            |ui| {
                                palette::show(&mut app, ui.ctx());
                            },
                        );
                        out.textures_delta.clear();
                        out.platform_output.accesskit_update.unwrap()
                    };
                    palette::toggle(&ctx);
                    draw(vec![]);
                    let tree = draw(vec![]);
                    let modal = ctx
                        .memory(|m| m.area_rect(egui::Id::unique("cmd-palette-modal")))
                        .unwrap();
                    assert!(
                        screen.expand(1.0).contains_rect(modal),
                        "{width}x{height}: {modal:?}"
                    );
                    let field = tree
                        .nodes
                        .iter()
                        .find(|(_, n)| n.role() == Role::TextInput)
                        .unwrap();
                    assert_eq!(tree.focus, field.0);
                    draw(vec![
                        keyboard(egui::Key::ArrowDown, egui::Modifiers::NONE);
                        7
                    ]);
                    let tree = draw(vec![]);
                    let settings = gettext(locale, "Settings");
                    let id = accessible_node(&tree, &settings, Role::Button);
                    let row = tree
                        .nodes
                        .iter()
                        .find(|(node, _)| *node == id)
                        .unwrap()
                        .1
                        .bounds()
                        .unwrap();
                    assert!(
                        row.y0 >= field.1.bounds().unwrap().y1 && row.y1 <= modal.bottom() as f64,
                        "{} {width}x{height}: {row:?} field {:?}, modal {modal:?}",
                        locale.tag(),
                        field.1.bounds()
                    );
                    draw(vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)]);
                    assert!(
                        matches!(app.actions.as_slice(), [Action::Open(Page::Settings)]),
                        "{:?}",
                        app.actions
                    );
                    assert!(!palette::is_open(&ctx));
                    app.actions.clear();
                }
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn palette_tracks_the_selected_playlist_across_a_library_refresh() {
        use crate::ui::palette;
        use egui::{Key, Modifiers};
        let (ctx, mut app) = accessible_app("palette-refresh");
        app.backend.set_offline(true);
        let draw = |app: &mut App, events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| palette::show(app, ui.ctx()),
            );
            out.textures_delta.clear();
            out.platform_output.accesskit_update.unwrap()
        };
        let key = |k| vec![keyboard(k, Modifiers::NONE)];
        let choose_second = |app: &mut App| {
            app.actions.clear();
            app.library.playlists = Loadable::Loaded(
                (0..3)
                    .map(|i| Playlist {
                        name: format!("Zebra {i}"),
                        ..playlist(i)
                    })
                    .collect(),
            );
            palette::toggle(&ctx);
            draw(app, vec![]);
            draw(app, vec![]);
            draw(app, vec![egui::Event::Text("zebra".into())]);
            draw(app, key(Key::ArrowDown))
        };

        choose_second(&mut app);
        app.library.playlists.get_mut().unwrap().swap(0, 1);
        draw(&mut app, key(Key::Enter));
        assert!(
            matches!(app.actions.as_slice(), [Action::Open(Page::Playlist(id))] if id == "pl1"),
            "{:?}",
            app.actions
        );
        assert!(!palette::is_open(&ctx));

        let tree = choose_second(&mut app);
        let old = accessible_node(&tree, "Zebra 1", egui::accesskit::Role::Button);
        let row = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == old)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        let pos = egui::pos2(row.x0 as f32 + 40.0, row.y0 as f32 + 18.0);
        let mut press = pointer_click(pos, egui::PointerButton::Primary);
        let release = press.pop().unwrap();
        draw(&mut app, press);
        app.library.playlists.get_mut().unwrap().remove(1);
        draw(&mut app, vec![release]);
        draw(&mut app, vec![]);
        draw(&mut app, key(Key::Enter));
        draw(
            &mut app,
            vec![accessible_action(old, egui::accesskit::Action::Click, None)],
        );
        assert!(app.actions.is_empty() && palette::is_open(&ctx));
        draw(&mut app, key(Key::ArrowDown));
        draw(&mut app, key(Key::Enter));
        assert!(
            matches!(app.actions.as_slice(), [Action::Open(Page::Playlist(id))] if id == "pl0")
        );
        choose_second(&mut app);
        draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
        assert!(
            matches!(app.actions.as_slice(), [Action::Open(Page::Playlist(id))] if id == "pl1")
        );
        app.backend.shutdown();
    }

    #[test]
    fn palette_discards_the_editor_when_a_query_is_closed() {
        use crate::ui::palette;
        let (ctx, mut app) = accessible_app("palette-undo");
        app.backend.set_offline(true);
        let id = egui::Id::unique("cmd-palette-input");
        palette::toggle(&ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(
            &ctx,
            &mut app,
            vec![egui::Event::Paste("spotify:playlist:AbC123".into())],
        );
        assert!(egui::text_edit::TextEditState::load(&ctx, id).is_some());
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(!palette::is_open(&ctx));
        assert!(egui::text_edit::TextEditState::load(&ctx, id).is_none());
        app.backend.shutdown();
    }

    #[test]
    fn palette_closing_clears_the_query_and_reopening_resets_scroll() {
        use crate::ui::palette;
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("palette-reset");
        app.backend.set_offline(true);
        let before = app.now_playing().map(|n| (n.uri.clone(), n.playing));
        let mut frame = |events| accessible_frame_height(&ctx, &mut app, events, 300.0);
        let ctrl_k = || vec![keyboard(egui::Key::K, egui::Modifiers::COMMAND)];
        frame(vec![]);
        frame(ctrl_k());
        frame(vec![]);
        frame(vec![keyboard(egui::Key::ArrowUp, egui::Modifiers::NONE)]);
        frame(vec![]);
        frame(vec![egui::Event::Paste("spotify:playlist:AbC123".into())]);
        let tree = frame(vec![]);
        accessible_node(&tree, "Open Spotify link", Role::Button);
        frame(ctrl_k());
        assert!(!palette::is_open(&ctx));
        frame(ctrl_k());
        let tree = frame(vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, n)| n.label() == Some("Open Spotify link"))
        );
        let modal = ctx
            .memory(|m| m.area_rect(egui::Id::unique("cmd-palette-modal")))
            .unwrap();
        let inside = |label| {
            tree.nodes.iter().any(|(_, n)| {
                n.label() == Some(label)
                    && n.bounds().is_some_and(|b| {
                        b.x0 >= modal.left() as f64
                            && b.x1 <= modal.right() as f64
                            && b.y0 > modal.top() as f64
                            && b.y1 <= modal.bottom() as f64
                    })
            })
        };
        assert!(inside("Home") && inside("Next track"), "{modal:?}");
        frame(pointer_click(
            egui::pos2(16.0, 100.0),
            egui::PointerButton::Primary,
        ));
        assert!(!palette::is_open(&ctx));
        assert_eq!(
            before,
            app.now_playing().map(|n| (n.uri.clone(), n.playing))
        );
        palette::toggle(&ctx);
        app.auth = AuthStatus::SignedOut;
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(!palette::is_open(&ctx));
        app.backend.shutdown();
    }

    #[test]
    fn multiple_pasted_links_keep_the_palette_open_and_show_search_guidance() {
        let (ctx, mut app) = accessible_app("palette-link-list");
        app.open(Page::Artist("art0".into()));
        let links = "https://open.spotify.com/playlist/AbC123?si=test spotify:album:Other";
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::K, egui::Modifiers::COMMAND)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![egui::Event::Paste(links.into())]);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(crate::ui::palette::is_open(&ctx));
        assert_eq!(app.page(), &Page::Artist("art0".into()));
        crate::ui::palette::close(&ctx);
        app.search.query = links.into();
        let text = search_frame(&ctx, &mut app, vec![]);
        assert!(
            text.iter()
                .any(|(s, _)| s == "Paste one Spotify link at a time")
        );
        assert!(!text.iter().any(|(s, _)| s == "Open Spotify link"));
        app.backend.shutdown();
    }

    #[test]
    fn pasted_link_labels_follow_the_active_language_in_search_and_the_palette() {
        use crate::i18n::{LOCALES, Locale, gettext};
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("translated-pasted-link");
        app.backend.set_offline(true);
        let link = "spotify:playlist:AbC123";
        app.locale = Locale::German;
        app.search.query = link.into();
        let text = search_frame(&ctx, &mut app, vec![]);
        assert!(text.iter().any(|(s, _)| s == "Spotify-Link öffnen"));
        for &locale in LOCALES {
            app.locale = locale;
            app.search.query = format!("{link} spotify:album:Other");
            let text = search_frame(&ctx, &mut app, vec![]);
            let hint = gettext(locale, "Paste one Spotify link at a time");
            assert!(text.iter().any(|(s, _)| s == &hint), "{}", locale.tag());
        }
        app.open(Page::Home);
        accessible_frame(&ctx, &mut app, vec![]);
        crate::ui::palette::toggle(&ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        for &locale in LOCALES {
            app.locale = locale;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            for command in ["Play / Pause", "Next track", "Clear RAM cache"] {
                accessible_node(&tree, &gettext(locale, command), Role::Button);
            }
        }
        accessible_frame(&ctx, &mut app, vec![egui::Event::Paste(link.into())]);
        for &locale in LOCALES {
            app.locale = locale;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let title = gettext(locale, "Open Spotify link");
            accessible_node(&tree, &title, Role::Button);
        }
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.page(), &Page::Playlist("AbC123".into()));
        app.backend.shutdown();
    }

    #[test]
    fn palette_opens_a_pasted_playlist_without_playing() {
        let (ctx, mut app) = accessible_app("palette-link");
        app.backend.set_offline(true);
        app.open(Page::Artist("art0".into()));
        let before = app.now_playing().map(|n| (n.uri.clone(), n.playing));
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::K, egui::Modifiers::COMMAND)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(
            &ctx,
            &mut app,
            vec![egui::Event::Paste(
                "https://open.spotify.com/playlist/AbC123?si=shared".into(),
            )],
        );
        accessible_node(&tree, "Open Spotify link", egui::accesskit::Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(!crate::ui::palette::is_open(&ctx));
        assert_eq!(app.page(), &Page::Playlist("AbC123".into()));
        assert_eq!(
            before,
            app.now_playing().map(|n| (n.uri.clone(), n.playing))
        );
        app.backend.shutdown();
    }

    #[test]
    fn palette_opens_from_keyboard_and_escapes_without_playing() {
        let (ctx, mut app) = accessible_app("palette-keyboard");
        app.open(Page::Artist("art0".into()));
        let before = app.now_playing().map(|n| (n.uri.clone(), n.playing));
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::K, egui::Modifiers::COMMAND)],
        );
        assert!(crate::ui::palette::is_open(&ctx));
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Next track", egui::accesskit::Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(!crate::ui::palette::is_open(&ctx));
        assert_eq!(
            before,
            app.now_playing().map(|n| (n.uri.clone(), n.playing))
        );
        assert_eq!(app.page(), &Page::Artist("art0".into()));
        app.backend.shutdown();
    }

    #[test]
    fn account_menu_opens_the_signed_in_profile_without_changing_playback() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("profile-account");
        let before = app.playing_context_uri();
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let avatar = accessible_node(&tree, DEMO_DISPLAY_NAME, Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(avatar, Action::Click, None)],
        );
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let profile = accessible_node(&tree, "Profile", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(profile, Action::Click, None)],
        );
        assert_eq!(app.page(), &Page::User("demo".into()));
        assert_eq!(app.playing_context_uri(), before);
        app.backend.shutdown();
    }

    #[test]
    fn private_charts_and_creation_are_exclusive_to_the_current_account() {
        use crate::i18n::{Locale, gettext};
        let (ctx, mut app) = accessible_app("profile-empty");
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::collection::profile(app, ui, "demo");
        app.network_reachable = true;
        app.offline = false;
        empty_profile_preview(&mut app);
        for (locale, width) in [(Locale::English, 380.0), (Locale::Russian, 1100.0)] {
            app.locale = locale;
            let size = egui::vec2(width, 1800.0);
            let draw = |app: &mut App, events| view_frame_sized(&ctx, app, events, view, size);
            let create = gettext(locale, "Create a playlist");
            let private = gettext(locale, "Only you can see these stats");
            let artists = gettext(locale, "Your top artists");
            let songs = gettext(locale, "Your top songs");
            let empty = gettext(locale, "No public playlists");
            let filter = gettext(locale, "Search loaded playlists");
            let account = app.user.clone().unwrap();
            draw(&mut app, vec![]);
            let data = draw(&mut app, vec![]);
            for label in [&create, &private, &artists, &songs, &empty] {
                let rect = sidebar_text(&data, label);
                assert!(
                    rect.left() >= 0.0 && rect.right() <= width + 0.5,
                    "{label}: {rect:?}"
                );
            }
            assert!(data.iter().all(|(text, _)| text != filter.as_ref()));
            let click = |app: &mut App, label: &str| {
                app.actions.clear();
                draw(
                    app,
                    pointer_click(
                        sidebar_text(&data, label).center(),
                        egui::PointerButton::Primary,
                    ),
                );
            };
            click(&mut app, &create);
            assert!(matches!(
                app.actions.as_slice(),
                [Action::ShowDialog(crate::model::Dialog::CreatePlaylist {
                    public: false,
                    ..
                })]
            ));
            click(&mut app, &songs);
            assert!(matches!(
                app.actions.as_slice(),
                [Action::Open(Page::TopSongs)]
            ));
            click(&mut app, &artists);
            assert!(matches!(
                app.actions.as_slice(),
                [Action::Open(Page::HomeSection(
                    crate::model::HomeSection::TopArtists
                ))]
            ));
            for visitor in [
                Some(User {
                    id: "other".into(),
                    ..Default::default()
                }),
                None,
            ] {
                app.user = visitor;
                let data = draw(&mut app, vec![]);
                assert!(data.iter().any(|(s, _)| s == empty.as_ref()));
                for label in [&create, &private, &artists, &songs] {
                    assert!(data.iter().all(|(s, _)| s != label.as_ref()), "{label}");
                }
            }
            app.user = Some(account);
        }
        app.home.top_artists = Loadable::Loaded(vec![]);
        app.home.top_tracks = Loadable::Failed("Forbidden".into());
        let data = view_frame(&ctx, &mut app, vec![], view);
        assert!(
            data.iter()
                .all(|(s, _)| s != "Forbidden" && s != "Эта статистика видна только тебе")
        );
        app.backend.shutdown();
    }

    #[test]
    fn profile_header_wraps_reported_counts_and_omits_unknown_totals() {
        use crate::i18n::Locale;
        let (ctx, mut app) = accessible_app("profile-counts");
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::collection::profile(app, ui, "demo");
        empty_profile_preview(&mut app);
        for (locale, width, following, fans, follows) in [
            (Locale::English, 320.0, 0, "22 followers", "Following 0"),
            (Locale::Russian, 380.0, 21, "22 подписчика", "21 подписка"),
            (Locale::Russian, 730.0, 22, "22 подписчика", "22 подписки"),
            (Locale::Russian, 1200.0, 11, "22 подписчика", "11 подписок"),
        ] {
            app.locale = locale;
            let profile = app.profile_page.as_mut().unwrap();
            profile.followers = Some(22);
            profile.following = Some(following);
            let size = egui::vec2(width, 1000.0);
            let draw = |app: &mut App| view_frame_sized(&ctx, app, vec![], view, size);
            draw(&mut app);
            let painted = draw(&mut app);
            let first = sidebar_text(&painted, fans);
            let second = sidebar_text(&painted, follows);
            assert!(!first.intersects(second));
            assert!(first.right() <= width && second.right() <= width);
            let profile = app.profile_page.as_mut().unwrap();
            profile.followers = None;
            profile.following = None;
            assert!(
                draw(&mut app)
                    .iter()
                    .all(|(text, _)| text != fans && text != follows)
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn profile_counts_open_connections_and_filter_by_identity() {
        use crate::session_reads::{ConnectionKind, ProfileConnection};
        let (ctx, mut app) = accessible_app("profile-connections");
        app.locale = crate::i18n::Locale::English;
        profile_preview(&mut app);
        app.network_reachable = true;
        app.offline = false;
        let draw = |app: &mut App, events| {
            app.actions.clear();
            view_frame_sized(
                &ctx,
                app,
                events,
                |app, ui| crate::ui::collection::profile(app, ui, "demo"),
                egui::vec2(830.0, 1100.0),
            )
        };
        draw(&mut app, vec![]);
        let painted = draw(&mut app, vec![]);
        let label = sidebar_text(&painted, "Following 21");
        let click = |rect: egui::Rect| pointer_click(rect.center(), egui::PointerButton::Primary);
        draw(&mut app, click(label));
        assert!(matches!(
            app.actions.as_slice(),
            [Action::ProfileConnections(Some(ConnectionKind::Following))]
        ));
        app.profile_page.as_mut().unwrap().connections = Some(crate::model::ProfileConnections {
            retry_after_connect: false,
            kind: ConnectionKind::Following,
            generation: 1,
            filter: Default::default(),
            rows: Loadable::Loaded(vec![
                ProfileConnection {
                    uri: "spotify:artist:a".into(),
                    name: "Other".into(),
                    image_url: None,
                    followers: None,
                },
                ProfileConnection {
                    uri: "spotify:user:zoe".into(),
                    name: "Zoé".into(),
                    image_url: None,
                    followers: Some(0),
                },
            ]),
        });
        app.profile_page
            .as_mut()
            .unwrap()
            .connections
            .as_mut()
            .unwrap()
            .filter
            .query = "zoÉ".into();
        draw(&mut app, vec![]);
        let painted = draw(&mut app, vec![]);
        assert!(!painted.iter().any(|(s, _)| s == "Other"));
        draw(&mut app, click(sidebar_text(&painted, "Zoé")));
        assert!(matches!(app.actions.as_slice(),[Action::OpenUri(uri)] if uri=="spotify:user:zoe"));
        draw(&mut app, click(sidebar_text(&painted, "Back")));
        assert!(matches!(
            app.actions.as_slice(),
            [Action::ProfileConnections(None)]
        ));
        app.backend.shutdown();
    }

    #[test]
    fn profile_search_keeps_distinct_owners_and_opens_only_the_clicked_user() {
        let (ctx, mut app) = accessible_app("profile-search");
        app.locale = crate::i18n::Locale::English;
        app.search.committed = "zoÉ".into();
        app.search.query = app.search.committed.clone();
        app.search.results = Loadable::Failed("offline".into());
        app.set_user_name("one".into(), Some("Zoé".into()));
        let by = |uri: &str, name: &str| Playlist {
            owner: Owner {
                uri: Some(uri.into()),
                display_name: Some(name.into()),
                ..Default::default()
            },
            ..Default::default()
        };
        app.library.playlists = Loadable::Loaded(vec![
            by("spotify:user:one", "Zoé"),
            by("spotify:user:Zo%C3%A9", "Zoé"),
            by("spotify:user:bad%2Fid", "Zoé"),
            by("spotify:artist:art0", "Zoé"),
            by("spotify:user:three", "More Zoé"),
        ]);
        let draw = |app: &mut App, events| {
            app.actions.clear();
            view_frame_sized(
                &ctx,
                app,
                events,
                crate::ui::search::show,
                egui::vec2(920.0, 720.0),
            )
        };
        let click = |rect: egui::Rect| pointer_click(rect.center(), egui::PointerButton::Primary);
        draw(&mut app, vec![]);
        let painted = draw(&mut app, vec![]);
        draw(&mut app, click(sidebar_text(&painted, "Profiles")));
        assert!(matches!(
            app.actions.as_slice(),
            [Action::SetSearchFilter(SearchFilter::Profiles)]
        ));
        app.search.filter = SearchFilter::Profiles;
        draw(&mut app, vec![]);
        let before = app.search.profiles.as_ref().unwrap().1.clone();
        let painted = draw(&mut app, vec![]);
        assert!(Arc::ptr_eq(
            &before,
            &app.search.profiles.as_ref().unwrap().1
        ));
        assert_eq!(
            before.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            ["Zoé", "one", "three"]
        );
        assert_eq!(
            painted.iter().filter(|(label, _)| label == "Zoé").count(),
            2
        );
        assert!(painted.iter().any(|(s, _)| s == "one"));
        draw(&mut app, click(sidebar_text(&painted, "More Zoé")));
        assert!(matches!(app.actions.as_slice(), [Action::Open(Page::User(id))] if id=="three"));
        app.library.playlists.get_mut().unwrap()[4] = by("spotify:user:four", "More Zoé");
        draw(&mut app, vec![]);
        assert_eq!(app.search.profiles.as_ref().unwrap().1[2].id, "four");
        app.search.query = "FOUR".into();
        app.search.committed = "FOUR".into();
        draw(&mut app, vec![]);
        assert_eq!(app.search.profiles.as_ref().unwrap().1.len(), 1);
        assert!(app.can_load_more_search().is_none());
        app.backend.shutdown();
    }

    #[test]
    fn profile_search_finds_loaded_connections_when_the_catalog_is_empty() {
        let (ctx, mut app) = accessible_app("profile-search-connection");
        app.search.query = "cypress".into();
        app.search.committed = app.search.query.clone();
        app.search.results = Loadable::Loaded(Arc::new(SearchResults::default()));
        app.profile_page = Some(ProfilePage {
            connections: Some(ProfileConnections {
                retry_after_connect: false,
                kind: crate::session_reads::ConnectionKind::Following,
                generation: 321,
                filter: Default::default(),
                rows: Loadable::Loaded(vec![crate::session_reads::ProfileConnection {
                    uri: "spotify:user:tree".into(),
                    name: "Cypress".into(),
                    image_url: Some("https://i.scdn.co/image/test".into()),
                    followers: None,
                }]),
            }),
            ..Default::default()
        });
        let draw = |app: &mut App| {
            view_frame_sized(
                &ctx,
                app,
                vec![],
                crate::ui::search::show,
                egui::vec2(830.0, 550.0),
            )
        };
        draw(&mut app);
        let painted = draw(&mut app);
        assert!(painted.iter().any(|(s, _)| s == "Cypress"));
        assert_eq!(
            app.search.profiles.as_ref().unwrap().1[0].image.as_deref(),
            Some("https://i.scdn.co/image/test")
        );
        app.profile_page = None;
        assert!(!draw(&mut app).iter().any(|(s, _)| s == "Cypress"));
        app.backend.shutdown();
    }

    #[test]
    fn profile_link_round_trips_and_refresh_targets_the_visible_owner() {
        use egui::accesskit::{Action as Access, Role};
        let (ctx, mut app) = accessible_app("profile-links");
        app.locale = crate::i18n::Locale::English;
        app.network_reachable = true;
        app.offline = false;
        empty_profile_preview(&mut app);
        let id = "Zoé~3";
        app.profile_page.as_mut().unwrap().owner = id.into();
        let draw = |app: &mut App, events| {
            app.actions.clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(356.0, 760.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::collection::profile(app, ui, id),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        draw(&mut app, vec![]);
        let tree = draw(&mut app, vec![]);
        let share = accessible_node(&tree, "Copy link", Role::Button);
        let refresh = accessible_node(&tree, "Refresh", Role::Button);
        draw(
            &mut app,
            vec![accessible_action(share, Access::Click, None)],
        );
        let [Action::CopyLink(uri)] = app.actions.as_slice() else {
            panic!("expected a profile link")
        };
        let link = crate::util::open_spotify_url(uri).unwrap();
        assert_eq!(link, "https://open.spotify.com/user/Zo%C3%A9~3");
        assert_eq!(
            crate::link::navigation_target(&link).as_deref(),
            Some("spotify:user:Zoé~3")
        );
        draw(
            &mut app,
            vec![accessible_action(refresh, Access::Click, None)],
        );
        assert!(matches!(app.actions.as_slice(),[Action::Reload(Page::User(owner))] if owner==id));
        app.backend.shutdown();
    }

    #[test]
    fn public_profile_cards_keep_their_own_menu() {
        for own in [true, false] {
            let (ctx, mut app) = accessible_app("profile-cards");
            app.locale = crate::i18n::Locale::English;
            profile_preview(&mut app);
            if !own {
                app.user.as_mut().unwrap().id = "someone-else".into();
            }
            let card = app.profile_page.as_ref().unwrap().playlists.items[1].clone();
            let labels = if own {
                vec!["Edit details", "Delete"]
            } else {
                vec!["Remove from Your Library"]
            };
            check_card_menu(
                &mut app,
                &ctx,
                |app, ui| crate::ui::collection::profile(app, ui, "demo"),
                "Public playlists",
                &card.name,
                &card.uri,
                &labels,
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn failed_own_profile_only_previews_verified_public_library_rows() {
        let (ctx, mut app) = accessible_app("profile-library");
        app.locale = crate::i18n::Locale::English;
        library_profile_fixture(&mut app);
        let mut unknown = playlist(6);
        unknown.public = None;
        let mut mismatched = playlist(8);
        mismatched.uri = playlist(2).uri;
        app.library.playlists = Loadable::Loaded(vec![
            playlist(0),
            playlist(1),
            unknown,
            mismatched,
            playlist(2),
            playlist(2),
        ]);
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::collection::profile(app, ui, "demo");
        let draw = |app: &mut App, events| {
            view_frame_sized(&ctx, app, events, view, egui::vec2(850., 1800.))
        };
        draw(&mut app, vec![]);
        let data = draw(&mut app, vec![]);
        for name in [
            "From your library",
            "Sunday morning",
            "Retry",
            "Create a playlist",
        ] {
            assert_eq!(data.iter().filter(|(s, _)| s == name).count(), 1, "{name}");
        }
        for name in [
            "No public playlists",
            "Discover Weekly",
            "Late night focus",
            "Dinner party",
            "Road trip",
        ] {
            assert!(!data.iter().any(|(s, _)| s == name), "{name}");
        }
        for (name, expected) in [
            ("Sunday morning", Page::Playlist("pl2".into())),
            ("Retry", Page::User("demo".into())),
        ] {
            app.actions.clear();
            draw(
                &mut app,
                pointer_click(
                    sidebar_text(&data, name).center(),
                    egui::PointerButton::Primary,
                ),
            );
            assert!(app.actions.iter().any(
                |a| matches!(a,Action::Open(p) if *p==expected && name!="Retry")
                    || matches!(a,Action::Reload(p) if *p==expected && name=="Retry")
            ));
        }
        assert!(
            app.profile_page
                .as_ref()
                .unwrap()
                .playlists
                .items
                .is_empty()
        );
        // A second read must keep the same preview but disable the retry
        // affordance. A successful empty shelf then replaces the preview.
        let profile = app.profile_page.as_mut().unwrap();
        profile.playlists.error = None;
        profile.playlists.loading = true;
        profile.retrying_unavailable = true;
        let pending = draw(&mut app, vec![]);
        assert!(pending.iter().any(|(s, _)| s == "Sunday morning"));
        assert!(!pending.iter().any(|(s, _)| s == "Retry"));
        let profile = app.profile_page.as_mut().unwrap();
        profile.playlists.loading = false;
        profile.playlists.next_offset = Some(150);
        let paused = draw(&mut app, vec![]);
        assert!(paused.iter().any(|(s, _)| s == "Sunday morning"));
        assert_eq!(paused.iter().filter(|(s, _)| s == "Load more").count(), 1);
        let profile = app.profile_page.as_mut().unwrap();
        profile.playlists.next_offset = None;
        profile.retrying_unavailable = false;
        profile.public_total = Some(0);
        profile.playlists.fail("Unavailable".into());
        let confirmed = draw(&mut app, vec![]);
        assert!(!confirmed.iter().any(|(s, _)| s == "Sunday morning"));
        assert!(confirmed.iter().any(|(s, _)| s == "Retry"));
        app.profile_page.as_mut().unwrap().public_total = None;
        app.network_reachable = false;
        let offline = draw(&mut app, vec![]);
        assert!(offline.iter().any(|(s, _)| s == "Sunday morning"));
        assert!(
            !offline
                .iter()
                .any(|(s, _)| s == "Retry" || s == "Create a playlist")
        );
        app.user.as_mut().unwrap().id = "visitor".into();
        let other = draw(&mut app, vec![]);
        assert!(
            !other
                .iter()
                .any(|(s, _)| s == "From your library" || s == "Sunday morning")
        );
        app.user.as_mut().unwrap().id = "demo".into();
        app.network_reachable = true;
        empty_profile_preview(&mut app);
        let empty = draw(&mut app, vec![]);
        assert!(empty.iter().any(|(s, _)| s == "No public playlists"));
        assert!(!empty.iter().any(|(s, _)| s == "Sunday morning"));
        app.backend.shutdown();
    }

    #[test]
    fn offline_profile_keeps_cards_without_dead_paging_controls() {
        let (ctx, mut app) = accessible_app("profile-offline");
        app.locale = crate::i18n::Locale::English;
        profile_preview(&mut app);
        app.network_reachable = false;
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::collection::profile(app, ui, "demo");
        let title = app.profile_page.as_ref().unwrap().playlists.items[0]
            .name
            .clone();
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(painted.iter().any(|(s, _)| s == &title));
        assert!(painted.iter().any(|(s, _)| s == "You're offline"));
        assert!(
            !painted
                .iter()
                .any(|(s, _)| matches!(s.as_str(), "Find more playlists" | "Load more" | "Retry"))
        );
        app.profile_page.as_mut().unwrap().playlists = PagedList::default();
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(painted.iter().any(|(s, _)| s == "You're offline"));
        assert!(!painted.iter().any(|(s, _)| s == "No public playlists"));
        app.backend.shutdown();
    }

    #[test]
    fn unavailable_profile_catalog_keeps_the_count_without_a_dead_button() {
        let (ctx, mut app) = accessible_app("profile-limits");
        app.locale = crate::i18n::Locale::English;
        app.network_reachable = true;
        app.shared_grant = false;
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::collection::profile(app, ui, "other");
        let mut profile = ProfilePage {
            owner: "other".into(),
            public_total: Some(200),
            ..Default::default()
        };
        profile
            .playlists
            .absorb(0, crate::api::models::Page::whole(vec![playlist(0)]));
        app.profile_page = Some(profile);
        let draw =
            |app: &mut App| view_frame_sized(&ctx, app, vec![], view, egui::vec2(850., 1200.));
        draw(&mut app);
        let limited = draw(&mut app);
        assert!(limited.iter().any(|(s, _)| s == "Showing 1 of 200"));
        assert!(!limited.iter().any(|(s, _)| matches!(
            s.as_str(),
            "Find more playlists" | "Load more" | "No public playlists"
        )));
        app.profile_page.as_mut().unwrap().next_shelf_limit = Some(200);
        let with_session = draw(&mut app);
        assert!(with_session.iter().any(|(s, _)| s == "Find more playlists"));
        app.profile_page.as_mut().unwrap().next_shelf_limit = None;
        app.shared_grant = true;
        let with_catalog = draw(&mut app);
        assert!(with_catalog.iter().any(|(s, _)| s == "Find more playlists"));
        app.backend.shutdown();
    }

    #[test]
    fn public_profile_expansion_button_works_with_a_filter_and_unknown_total() {
        use crate::i18n::{Locale, gettext};
        let (ctx, mut app) = accessible_app("profile-expand");
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::collection::profile(app, ui, "demo");
        for locale in [Locale::Russian, Locale::English] {
            app.locale = locale;
            let mut profile = ProfilePage {
                owner: "demo".into(),
                shelf_capped: true,
                ..Default::default()
            };
            profile
                .playlists
                .absorb(0, crate::api::models::Page::whole(vec![playlist(0)]));
            profile.filter.query = "nomatch".into();
            app.profile_page = Some(profile);
            let size = egui::vec2(360.0, 900.0);
            view_frame_sized(&ctx, &mut app, vec![], view, size);
            let labels = view_frame_sized(&ctx, &mut app, vec![], view, size);
            let rect = sidebar_text(&labels, &gettext(locale, "Find more playlists"));
            assert!(rect.left() >= 0.0 && rect.right() <= size.x);
            app.actions.clear();
            view_frame_sized(
                &ctx,
                &mut app,
                pointer_click(rect.center(), egui::PointerButton::Primary),
                view,
                size,
            );
            assert!(
                app.actions
                    .iter()
                    .any(|a| matches!(a,Action::LoadMore(Page::User(id)) if id=="demo"))
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn accessible_navigation_and_pause_work_without_a_pointer() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("navigate");
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let liked = accessible_node(&tree, "Liked Songs", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(liked, Action::Click, None)],
        );
        assert_eq!(app.page(), &Page::LikedSongs);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let pause = accessible_node(&tree, "Pause", Role::Button);
        assert!(app.believed_playing());
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(pause, Action::Focus, None)],
        );
        let tree = accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Space, egui::Modifiers::NONE)],
        );
        assert!(
            !app.believed_playing(),
            "focused Space must pause once, without firing the global shortcut too"
        );
        assert_eq!(tree.focus, pause);
        app.backend.shutdown();
    }

    /// #990: Page Up/Down scroll the main page, Home/End jump to its ends.
    /// The selection, page, navigation history and playback state stay put,
    /// at a normal and a narrow window size in both themes.
    #[test]
    fn page_navigation_scrolls_the_main_page() {
        let command = if cfg!(target_os = "macos") {
            egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND
        } else {
            egui::Modifiers::CTRL | egui::Modifiers::COMMAND
        };
        for (width, height) in [(1280.0, 800.0), (800.0, 600.0)] {
            for light in [false, true] {
                let (ctx, mut app) =
                    accessible_app(&format!("page-navigation-{width}x{height}-{light}"));
                let page = Page::Playlist("pl1".into());
                app.open(page.clone());
                app.settings.theme = if light {
                    crate::settings::ThemeChoice::Light
                } else {
                    crate::settings::ThemeChoice::Dark
                };
                app.actions.push(Action::SettingsChanged);
                let mut time = 0.0;
                let mut frame = |app: &mut App, events: Vec<egui::Event>| -> f32 {
                    time += 1.0 / 60.0;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, height),
                            )),
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                    app.page_scroll.offset()
                };
                let settle =
                    |app: &mut App, frame: &mut dyn FnMut(&mut App, Vec<egui::Event>) -> f32| {
                        let mut offset = 0.0;
                        for _ in 0..30 {
                            offset = frame(app, vec![]);
                        }
                        offset
                    };
                let press = |app: &mut App,
                             frame: &mut dyn FnMut(&mut App, Vec<egui::Event>) -> f32,
                             key: egui::Key| {
                    frame(app, vec![keyboard(key, egui::Modifiers::NONE)]);
                    settle(app, frame)
                };

                settle(&mut app, &mut frame);
                assert_eq!(
                    frame(&mut app, vec![]),
                    0.0,
                    "{width}x{height} light={light}"
                );
                assert_eq!(
                    app.palette.dark, !light,
                    "{width}x{height} light={light}: the theme applied"
                );

                // A real selection: Ctrl+A picks every song in the list.
                frame(&mut app, vec![keyboard(egui::Key::A, command)]);
                let selection = app.picked_rows(&page).cloned();
                assert!(
                    selection.as_ref().is_some_and(|rows| rows.len() > 10),
                    "{width}x{height} light={light}: the demo playlist selects"
                );
                let history = app.history.clone();
                let playing = app.now_playing().map(|now| (now.uri, now.playing));

                let first = press(&mut app, &mut frame, egui::Key::PageDown);
                assert!(
                    first > 0.0,
                    "{width}x{height} light={light}: Page Down scrolls"
                );
                let second = press(&mut app, &mut frame, egui::Key::PageDown);
                assert!(
                    second >= first,
                    "{width}x{height} light={light}: another Page Down grows or clamps"
                );
                let back = press(&mut app, &mut frame, egui::Key::PageUp);
                assert!(
                    back < second,
                    "{width}x{height} light={light}: Page Up moves back up"
                );
                let bottom = press(&mut app, &mut frame, egui::Key::End);
                assert!(
                    bottom > second,
                    "{width}x{height} light={light}: End reaches the bottom"
                );
                let again = press(&mut app, &mut frame, egui::Key::PageDown);
                assert_eq!(
                    again, bottom,
                    "{width}x{height} light={light}: Page Down past the bottom stays"
                );
                let top = press(&mut app, &mut frame, egui::Key::Home);
                assert_eq!(
                    top, 0.0,
                    "{width}x{height} light={light}: Home returns to the top"
                );

                assert_eq!(
                    app.picked_rows(&page).cloned(),
                    selection,
                    "{width}x{height} light={light}: scrolling keeps the selection"
                );
                assert_eq!(
                    app.page(),
                    &page,
                    "{width}x{height} light={light}: page scrolling keeps the current page"
                );
                assert_eq!(
                    app.history, history,
                    "{width}x{height} light={light}: page scrolling keeps navigation history"
                );
                assert_eq!(
                    app.now_playing().map(|now| (now.uri, now.playing)),
                    playing,
                    "{width}x{height} light={light}: page scrolling keeps playback unchanged"
                );

                // An open dialog owns the keys.
                app.dialog = Some(Dialog::Shortcuts);
                let offset = press(&mut app, &mut frame, egui::Key::PageDown);
                assert_eq!(
                    offset, 0.0,
                    "{width}x{height} light={light}: a dialog keeps Page Down"
                );
                app.dialog = None;

                // So does the device picker, an Area rather than a Popup.
                app.show_devices = true;
                let offset = press(&mut app, &mut frame, egui::Key::PageDown);
                assert_eq!(
                    offset, 0.0,
                    "{width}x{height} light={light}: the device picker keeps Page Down"
                );
                app.show_devices = false;
                app.backend.shutdown();
            }
        }
    }

    /// #990: the same keys scroll Liked Songs and an album page, the two
    /// other lists the issue names.
    #[test]
    fn page_navigation_scrolls_liked_songs_and_albums() {
        for page in [Page::LikedSongs, Page::Album("alb0".into())] {
            let (ctx, mut app) = accessible_app(&format!("page-navigation-{}", page.encode()));
            app.open(page.clone());
            let mut time = 0.0;
            let mut frame = |app: &mut App, events: Vec<egui::Event>| -> f32 {
                time += 1.0 / 60.0;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(800.0, 600.0),
                        )),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                app.page_scroll.offset()
            };
            for _ in 0..5 {
                frame(&mut app, vec![]);
            }
            frame(
                &mut app,
                vec![keyboard(egui::Key::PageDown, egui::Modifiers::NONE)],
            );
            let mut offset = 0.0;
            for _ in 0..30 {
                offset = frame(&mut app, vec![]);
            }
            assert!(offset > 0.0, "{page:?}: Page Down scrolls the page");
            frame(
                &mut app,
                vec![keyboard(egui::Key::Home, egui::Modifiers::NONE)],
            );
            for _ in 0..30 {
                offset = frame(&mut app, vec![]);
            }
            assert_eq!(offset, 0.0, "{page:?}: Home returns to the top");
            app.backend.shutdown();
        }
    }

    /// Drive By You through accessible button actions, verify owned rows remain
    /// visible, and confirm switching shelves preserves the remembered choice.
    #[test]
    fn by_you_sidebar_filter_can_be_toggled_and_survives_shelf_switches() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("by-you");
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let playlists = accessible_node(&tree, "Playlists", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(playlists, AccessibleAction::Click, None)],
        );
        app.settings.art_expanded = false;
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Discover Weekly", Role::Button);
        let by_you = accessible_node(&tree, "By You", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(by_you, AccessibleAction::Click, None)],
        );
        assert!(app.settings.library_by_you);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Liked Songs", Role::Button);
        accessible_node(&tree, "Late night focus", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Discover Weekly"))
        );
        let albums = accessible_node(&tree, "Albums", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(albums, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("By You"))
        );
        let playlists = accessible_node(&tree, "Playlists", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(playlists, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let by_you = accessible_node(&tree, "By You", Role::Button);
        assert!(app.settings.library_by_you);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(by_you, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.library_by_you);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Discover Weekly", Role::Button);
        app.backend.shutdown();
    }

    #[test]
    fn translated_sidebar_keeps_keyboard_navigation_and_accessible_names() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};
        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-sidebar-{locale:?}"));
            app.locale = locale;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let home = accessible_node(&tree, &gettext(locale, "Home"), Role::Button);
            let search = accessible_node(
                &tree,
                &gettext(locale, "What do you want to play?"),
                Role::TextInput,
            );
            accessible_node(&tree, &gettext(locale, "Create a playlist"), Role::Button);
            accessible_node(&tree, &gettext(locale, "Albums"), Role::Button);
            accessible_node(&tree, &gettext(locale, "Artists"), Role::Button);
            // Home can show a tile with the same name. That tile disappears
            // when Tab enters search. Keep the actual library row across pages.
            let sidebar = egui::containers::panel::PanelState::load(
                &ctx,
                crate::ui::root_panel_id("sidebar"),
            )
            .expect("library panel")
            .outer_rect;
            let liked_label = gettext(locale, "Liked Songs");
            let liked = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node.label() == Some(liked_label.as_ref())
                        && node
                            .bounds()
                            .is_some_and(|b| b.x1 <= f64::from(sidebar.right()))
                })
                .expect("Liked Songs in the library")
                .0;
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(home, AccessibleAction::Focus, None)],
            );
            let tree = accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)],
            );
            assert_eq!(tree.focus, search, "Tab order must survive translation");
            let focused = accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(liked, AccessibleAction::Focus, None)],
            );
            assert_eq!(focused.focus, liked, "library focus in {locale:?}");
            accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
            );
            assert_eq!(app.page(), &Page::LikedSongs, "Enter in {locale:?}");

            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let library_search =
                accessible_node(&tree, &gettext(locale, "Search Your Library"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(
                    library_search,
                    AccessibleAction::Click,
                    None,
                )],
            );
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(
                &tree,
                &gettext(locale, "Search in Your Library"),
                Role::TextInput,
            );
            app.library.filter = gettext(locale, "Liked Songs").to_uppercase();
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(&tree, &gettext(locale, "Liked Songs"), Role::Button);
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Discover Weekly"))
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn mini_seek_stays_with_its_song_and_output() {
        use egui::accesskit::{Action as Access, Role};
        for change_track in [false, true] {
            let (ctx, mut app) = accessible_app("mini-seek");
            app.backend.set_offline(true);
            app.locale = crate::i18n::Locale::English;
            app.remote.as_mut().unwrap().state.is_playing = false;
            let frame = |app: &mut App, events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(340.0, 340.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| crate::ui::mini::draw(app, ui, true),
                );
                out.textures_delta.clear();
                let tree = out.platform_output.accesskit_update.unwrap();
                accessible_node(&tree, "Playback position (%)", Role::Slider)
            };
            let old = frame(&mut app, vec![]);
            let pos = egui::pos2(170.0, 330.0);
            let end = pos + egui::vec2(50.0, 0.0);
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(
                &mut app,
                vec![egui::Event::PointerMoved(pos), button(pos, true)],
            );
            frame(&mut app, vec![egui::Event::PointerMoved(end)]);
            if change_track {
                app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(track(42)));
            } else {
                app.selected_device = Some("different-output".into());
            }
            let current = frame(&mut app, vec![button(end, false)]);
            assert!(
                app.actions.is_empty(),
                "old drag must not seek a new target"
            );
            assert_ne!(old, current);
            frame(
                &mut app,
                vec![accessible_action(old, Access::Increment, None)],
            );
            assert!(app.actions.is_empty());
            frame(&mut app, pointer_click(pos, egui::PointerButton::Primary));
            assert!(matches!(
                app.actions.as_slice(),
                [crate::model::Action::Seek(_)]
            ));
        }
    }

    #[test]
    fn player_bar_drops_stale_slider_gestures_after_skips_and_device_changes() {
        use egui::accesskit::{Action as Access, Role};
        for label in ["Volume (%)", "Playback position (%)"] {
            let (ctx, mut app) = accessible_app(label);
            app.backend.set_offline(true);
            app.locale = crate::i18n::Locale::English;
            app.remote.as_mut().unwrap().state.is_playing = false;

            let frame = |app: &mut App, events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(304.0, 208.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| crate::ui::player_bar::show(app, ui),
                );
                out.textures_delta.clear();
                out
            };
            let slider = |out: &egui::FullOutput| {
                let tree = out.platform_output.accesskit_update.as_ref().unwrap();
                let id = accessible_node(tree, label, Role::Slider);
                let b = tree
                    .nodes
                    .iter()
                    .find(|(node_id, _)| node_id == &id)
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap();
                (
                    id,
                    egui::pos2(((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32),
                )
            };
            frame(&mut app, vec![]);
            let (old, center) = slider(&frame(&mut app, vec![]));
            let press = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            // The release may arrive on a frame without a player bar.
            frame(
                &mut app,
                vec![egui::Event::PointerMoved(center), press(center, true)],
            );
            assert!(app.volume_preview.is_some() || app.seek_preview.is_some());
            app.actions.clear();
            let mut hidden = ctx.run_ui(
                egui::RawInput {
                    events: vec![press(center, false)],
                    ..Default::default()
                },
                |_| {},
            );
            hidden.textures_delta.clear();
            frame(&mut app, vec![]);
            assert_eq!(app.volume_preview, None);
            assert_eq!(app.seek_preview, None);
            assert!(app.actions.is_empty());
            frame(&mut app, vec![]);
            frame(
                &mut app,
                vec![egui::Event::PointerMoved(center), press(center, true)],
            );
            let end = center + egui::vec2(16.0, 0.0);
            frame(&mut app, vec![egui::Event::PointerMoved(end)]);
            if label == "Volume (%)" {
                assert!(app.volume_preview.is_some_and(|value| value > 0.5));
                assert!(matches!(
                    app.actions.last(),
                    Some(crate::model::Action::PreviewVolume(_))
                ));
                app.actions.clear();
                // Keep the display name and the playing item identical. Only the
                // destination of playback commands changes.
                app.selected_device = Some("different-output".into());
                frame(&mut app, vec![press(end, false)]);
                assert!(
                    app.actions.is_empty(),
                    "a stale release must not change the new device's volume"
                );
                assert_eq!(app.volume_preview, None);
                frame(
                    &mut app,
                    vec![accessible_action(old, Access::Increment, None)],
                );
                assert!(app.actions.is_empty());
                let (current, pos) = slider(&frame(&mut app, vec![]));
                // A normal track change on the same device keeps the volume
                // control alive and the current gesture intact.
                frame(
                    &mut app,
                    vec![egui::Event::PointerMoved(pos), press(pos, true)],
                );
                app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(track(42)));
                let (after_skip, _) =
                    slider(&frame(&mut app, vec![egui::Event::PointerMoved(end)]));
                assert_eq!(current, after_skip);
                app.actions.clear();
                frame(&mut app, vec![press(end, false)]);
                assert!(
                    matches!(app.actions.as_slice(), [crate::model::Action::SetVolume(percent)] if *percent>50)
                );
                app.actions.clear();
                assert_ne!(old, current);
                frame(&mut app, pointer_click(pos, egui::PointerButton::Primary));
                assert!(matches!(
                    app.actions.as_slice(),
                    [crate::model::Action::SetVolume(50)]
                ));
            } else {
                assert!(app.seek_preview.is_some());
                assert!(app.actions.is_empty());
                let next = track(42);
                let duration = next.duration_ms;
                app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(next));
                frame(&mut app, vec![press(end, false)]);
                assert!(
                    app.actions.is_empty(),
                    "a stale release must not seek the new song"
                );
                assert_eq!(app.seek_preview, None);
                frame(
                    &mut app,
                    vec![accessible_action(old, Access::Increment, None)],
                );
                assert!(
                    app.actions.is_empty(),
                    "a delayed assistive action targets the old song"
                );
                let (current, pos) = slider(&frame(&mut app, vec![]));
                frame(&mut app, pointer_click(pos, egui::PointerButton::Primary));
                assert!(
                    matches!(app.actions.as_slice(), [crate::model::Action::Seek(ms)] if ms.abs_diff(duration/2)<20)
                );
                app.actions.clear();
                frame(
                    &mut app,
                    vec![
                        egui::Event::PointerGone,
                        accessible_action(current, Access::Focus, None),
                    ],
                );
                let out = frame(&mut app, vec![]);
                let now = app.now_playing().unwrap();
                let times = format!(
                    "{} / {}",
                    crate::util::format_duration_ms(now.position_ms),
                    crate::util::format_duration_ms(duration)
                );
                assert!(
                    out.shapes
                        .iter()
                        .any(|s| painted_label(&s.shape, &times).is_some()),
                    "focused compact slider exposes the time without a pointer"
                );
                frame(
                    &mut app,
                    vec![keyboard(egui::Key::ArrowRight, egui::Modifiers::NONE)],
                );
                assert!(matches!(
                    app.actions.as_slice(),
                    [crate::model::Action::Seek(_)]
                ));
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn player_bar_picker_keeps_done_reachable_and_drops_stale_edits() {
        use crate::i18n::{Locale, gettext};
        use egui::accesskit::{Action as Access, Role};
        for locale in [Locale::English, Locale::Russian] {
            let (ctx, mut app) = accessible_app(&format!("bar-picker-{locale:?}"));
            app.backend.set_offline(true);
            app.locale = locale;
            app.remote.as_mut().unwrap().state.is_playing = false;
            let original = app.now_playing().unwrap().uri;
            let frame = |app: &mut App, width, height, events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, height),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| crate::ui::player_bar::show(app, ui),
                );
                out.textures_delta.clear();
                out.platform_output.accesskit_update.unwrap()
            };
            let compact = |app: &mut App, events| frame(app, 304.0, 208.0, events);
            let bounds = |tree: &egui::accesskit::TreeUpdate, label, role| {
                let id = accessible_node(tree, &gettext(locale, label), role);
                tree.nodes
                    .iter()
                    .find(|(node_id, _)| node_id == &id)
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap()
            };
            let invoke = |app: &mut App, label, role| {
                let tree = compact(app, vec![]);
                // Exercise both AccessKit activation and pointer hit
                // testing. Bounds alone can still include a clipped control.
                let events = if locale == Locale::Russian {
                    let b = bounds(&tree, label, role);
                    let center =
                        egui::pos2(((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32);
                    pointer_click(center, egui::PointerButton::Primary)
                } else {
                    let id = accessible_node(&tree, &gettext(locale, label), role);
                    vec![accessible_action(id, Access::Click, None)]
                };
                compact(app, events);
            };
            compact(&mut app, vec![]);
            invoke(&mut app, "Add to playlist", Role::Button);
            for (w, h) in [
                (304.0, 208.0),
                (1280.0, 800.0),
                (340.0, 232.0),
                (304.0, 208.0),
            ] {
                for _ in 0..3 {
                    frame(&mut app, w, h, vec![]);
                }
                let tree = frame(&mut app, w, h, vec![]);
                for (label, role) in [
                    ("Filter playlists", Role::TextInput),
                    ("Liked Songs", Role::CheckBox),
                    ("Done", Role::Button),
                ] {
                    let b = bounds(&tree, label, role);
                    assert!(
                        b.x0 >= 0.0 && b.y0 >= 0.0 && b.x1 <= w as f64 && b.y1 <= h as f64,
                        "{w}x{h}: {label} {b:?}"
                    );
                }
            }
            invoke(&mut app, "Liked Songs", Role::CheckBox);
            assert!(app.actions.is_empty());
            let remote = app.remote.take();
            compact(&mut app, vec![]);
            app.remote = remote;
            let tree = compact(&mut app, vec![]);
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, n)| n.label() == Some(gettext(locale, "Done").as_ref()))
            );
            invoke(&mut app, "Add to playlist", Role::Button);
            compact(&mut app, vec![]);
            invoke(&mut app, "Liked Songs", Role::CheckBox);
            invoke(&mut app, "Done", Role::Button);
            assert!(
                matches!(app.actions.as_slice(), [crate::model::Action::ToggleSaved(uri)] if uri == &original)
            );
            app.actions.clear();
            compact(&mut app, vec![]);
            invoke(&mut app, "Add to playlist", Role::Button);
            compact(&mut app, vec![]);
            invoke(&mut app, "Liked Songs", Role::CheckBox);
            let mut ep = episode(0, 1);
            ep.id = "next123".into();
            ep.uri = format!("spotify:episode:{}", ep.id);
            app.saved.insert(ep.uri.clone(), false);
            app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(ep.clone()));
            let tree = compact(&mut app, vec![]);
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, n)| n.label() == Some(gettext(locale, "Done").as_ref()))
            );
            assert!(app.actions.is_empty());
            assert_eq!(app.is_saved(&original), Some(true));
            invoke(&mut app, "Save episode", Role::Button);
            assert!(
                matches!(app.actions.as_slice(), [crate::model::Action::ToggleSaved(uri)] if uri == &ep.uri)
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn player_bar_keeps_controls_separate_at_high_zoom_and_during_resize() {
        use crate::i18n::{Locale, gettext};
        use egui::accesskit::Role;

        let (ctx, mut app) = accessible_app("player-layout");
        app.backend.set_offline(true);
        let state = &mut app.remote.as_mut().unwrap().state;
        state.is_playing = false;
        state.device.as_mut().unwrap().name = "Устройство с длинным именем ".repeat(5);
        if let Some(PlayableItem::Track(track)) = &mut state.item {
            let track = std::sync::Arc::make_mut(track);
            track.name = "Long title • Очень длинное название ".repeat(5);
            track.artists[0].name = "Исполнитель ".repeat(8);
        }
        for locale in [Locale::Russian, Locale::English] {
            app.locale = locale;
            for palette in [
                crate::theme::Palette::dark(),
                crate::theme::Palette::light(),
            ] {
                app.palette = palette;
                crate::theme::apply(&ctx, &palette);
                for width in [
                    304.0, 340.0, 415.0, 416.0, 460.0, 520.0, 630.0, 709.0, 710.0, 760.0, 870.0,
                    938.0, 1280.0, 3840.0,
                ] {
                    let screen =
                        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 208.0));
                    let mut out = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        },
                        |ui| crate::ui::player_bar::show(&mut app, ui),
                    );
                    out.textures_delta.clear();
                    let tree = out.platform_output.accesskit_update.unwrap();
                    for (label, role) in [
                        ("Shuffle", Role::CheckBox),
                        ("Previous", Role::Button),
                        ("Play", Role::Button),
                        ("Next", Role::Button),
                        ("Repeat", Role::Button),
                        ("Playback position (%)", Role::Slider),
                        ("Volume (%)", Role::Slider),
                        ("Mute", Role::Button),
                        ("Connect to a device", Role::Button),
                        ("Queue", Role::Button),
                        ("Lyrics", Role::Button),
                        ("Now playing", Role::Button),
                    ] {
                        accessible_node(&tree, &gettext(locale, label), role);
                    }
                    let mut targets: Vec<(Option<&str>, egui::Rect)> = Vec::new();
                    for (_, node) in &tree.nodes {
                        if !matches!(
                            node.role(),
                            Role::Button | Role::CheckBox | Role::Slider | Role::Link
                        ) {
                            continue;
                        }
                        let Some(b) = node.bounds() else {
                            continue;
                        };
                        let rect = egui::Rect::from_min_max(
                            egui::pos2(b.x0 as f32, b.y0 as f32),
                            egui::pos2(b.x1 as f32, b.y1 as f32),
                        );
                        assert!(
                            screen.contains_rect(rect),
                            "{width}: {:?} {rect:?}",
                            node.label()
                        );
                        if node.role() == Role::Slider {
                            assert!(rect.width() >= 48.0, "{width}: {:?} {rect:?}", node.label());
                        }
                        for &(other, bounds) in &targets {
                            assert!(
                                !rect.intersect(bounds).is_positive(),
                                "{width}: {:?} {rect:?} overlaps {other:?} {bounds:?}",
                                node.label()
                            );
                        }
                        targets.push((node.label(), rect));
                    }
                }
            }
        }
        assert!(app.actions.is_empty());
        app.backend.shutdown();
    }

    #[test]
    fn playlist_toolbar_filters_sorts_and_restores_the_original_order() {
        use crate::model::{SortColumn, TableSort};
        use egui::accesskit::{Action as Access, Role};
        let (ctx, mut app) = accessible_app("playlist-tools");
        app.locale = crate::i18n::Locale::English;
        let page = Page::Playlist("pl1".into());
        app.open(page.clone());
        let frame = |app: &mut App, events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1050.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::collection::playlist(app, ui, "pl1"),
            );
            out.textures_delta.clear();
            out.platform_output.accesskit_update.unwrap()
        };
        let click = |app: &mut App, label: &str| {
            frame(app, vec![]);
            let tree = frame(app, vec![]);
            let id = accessible_node(&tree, label, Role::Button);
            frame(app, vec![accessible_action(id, Access::Click, None)]);
        };
        click(&mut app, "Search in playlist");
        frame(&mut app, vec![]);
        frame(&mut app, vec![egui::Event::Text("Bonobo".into())]);
        assert_eq!(app.playlist_pages["pl1"].filter, "Bonobo");
        frame(
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert_eq!(app.playlist_pages["pl1"].filter, "");
        click(&mut app, "Custom order");
        click(&mut app, "Artist");
        assert_eq!(
            app.table_sorts.get(&page),
            Some(&TableSort {
                column: SortColumn::Artist,
                ascending: true
            })
        );
        click(&mut app, "Artist");
        click(&mut app, "Descending");
        assert!(!app.table_sorts[&page].ascending);
        click(&mut app, "Artist");
        click(&mut app, "Custom order");
        assert!(!app.table_sorts.contains_key(&page));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn playlist_banner_preserves_all_metadata_and_collapses_in_narrow_views() {
        let (ctx, mut app) = accessible_app("playlist-photo");
        apply_flags(&mut app, Some("playlist:pl1"), Some("playlist-banner"));
        app.locale = crate::i18n::Locale::Russian;
        let page =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::collection::playlist(app, ui, "pl1");
        for (width, height) in [
            (1690.0, 1240.0),
            (720.0, 510.0),
            (522.0, 840.0),
            (480.0, 650.0),
            (2550.0, 1430.0),
        ] {
            let frame = view_frame_sized(&ctx, &mut app, vec![], page, egui::vec2(width, height));
            let bounds = |prefix: &str| {
                frame
                    .iter()
                    .find(|(text, _)| text.starts_with(prefix))
                    .unwrap_or_else(|| panic!("missing {prefix} at {width}"))
                    .1
            };
            let name = bounds("Late night focus");
            let description = bounds("Quiet electronics");
            let owner = bounds(DEMO_DISPLAY_NAME);
            let saves = bounds("12");
            let heading = bounds("Название");
            assert!(name.bottom() <= description.top() && description.bottom() <= owner.top());
            assert!(owner.bottom() < heading.top() && saves.bottom() < heading.top());
            assert!(name.right() <= width && name.left() >= 0.0);
            if width >= 520.0 {
                assert!(name.left() < 5.0 && owner.left() < 40.0);
            } else {
                assert!(name.left() > 100.0);
            }
            if width == 1690.0 {
                assert!((owner.bottom() - 520.0).abs() < 16.0);
            } else if width == 522.0 {
                assert!((owner.bottom() - 309.0).abs() < 16.0);
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn artist_playlist_menu_uses_a_supplied_owner_or_resolves_on_click() {
        for (title, known) in [("Late night focus", false), ("Sunday morning", true)] {
            let (ctx, mut app) = accessible_app("artist-playlists");
            app.locale = crate::i18n::Locale::English;
            artist_overview_fixture(&mut app, true);
            app.offline = false;
            app.network_reachable = !known;
            app.library.playlists = Loadable::Loaded(Vec::new());
            app.home.made_for_you = Loadable::Loaded(Vec::new());
            app.home.top_mixes = Loadable::Loaded(Vec::new());
            app.search.results = Loadable::Loaded(Arc::new(SearchResults::default()));
            app.playlist_pages.clear();
            let view =
                |app: &mut App, ui: &mut egui::Ui| crate::ui::artist::show(app, ui, "art0", None);
            let draw = |app: &mut App, events| {
                view_frame_sized(&ctx, app, events, view, egui::vec2(1250., 6000.))
            };
            draw(&mut app, vec![]);
            let labels = draw(&mut app, vec![]);
            let card = sidebar_text(&labels, title).center();
            app.actions.clear();
            draw(
                &mut app,
                pointer_click(card, egui::PointerButton::Secondary),
            );
            let menu = draw(&mut app, vec![]);
            assert!(
                !app.actions
                    .iter()
                    .any(|a| matches!(a, Action::OpenPlaylistOwner(_)))
            );
            let item = sidebar_text(&menu, "View owner’s profile").center();
            draw(&mut app, pointer_click(item, egui::PointerButton::Primary));
            if known {
                assert!(
                    app.actions
                        .iter()
                        .any(|a| matches!(a, Action::Open(Page::User(id)) if id == "curator"))
                );
                assert!(
                    !app.actions
                        .iter()
                        .any(|a| matches!(a, Action::OpenPlaylistOwner(_)))
                );
            } else {
                assert!(
                    app.actions
                        .iter()
                        .any(|a| matches!(a,Action::OpenPlaylistOwner(id) if id=="pl1"))
                );
            }
            assert!(played_contexts(&app).is_empty());
            app.backend.shutdown();
        }
    }

    #[test]
    fn artist_playlists_open_the_right_context_and_hide_missing_sections() {
        let (ctx, mut app) = accessible_app("artist-playlists");
        app.locale = crate::i18n::Locale::English;
        artist_overview_fixture(&mut app, true);
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::artist::show(app, ui, "art0", None);
        let frame = |app: &mut App, events| {
            view_frame_sized(&ctx, app, events, view, egui::vec2(1250., 6000.))
        };
        frame(&mut app, vec![]);
        let paint = frame(&mut app, vec![]);
        let featured = sidebar_text(&paint, "Featured on");
        let curated = sidebar_text(&paint, "Artist playlists");
        assert!(featured.top() < curated.top());
        assert!(paint.iter().any(|(s, _)| s == "Showing 1 of 5"));
        assert!(!paint.iter().any(|(s, _)| s == "Showing 8 of 8"));
        assert!(!paint.iter().any(|(s, _)| s == "Discovered on"));
        for (name, target) in [("Late night focus", "pl1"), ("Discover Weekly", "pl0")] {
            let at = sidebar_text(&paint, name).center();
            app.actions.clear();
            frame(&mut app, pointer_click(at, egui::PointerButton::Primary));
            assert!(
                app.actions
                    .iter()
                    .any(|a| matches!(a,Action::Open(Page::Playlist(id)) if id==target))
            );
            assert!(played_contexts(&app).is_empty());
        }
        let toggle = paint
            .iter()
            .find(|(s, r)| s == "Show all" && (r.center().y - featured.center().y).abs() < 15.)
            .unwrap()
            .1
            .center();
        frame(
            &mut app,
            pointer_click(toggle, egui::PointerButton::Primary),
        );
        assert_eq!(
            app.artist_pages["art0"].view.expanded_playlists,
            [true, false, false]
        );
        let grid = frame(&mut app, vec![]);
        assert!(
            sidebar_text(&grid, "Road trip").top()
                > sidebar_text(&grid, "Late night focus").bottom()
        );
        app.backend.shutdown();
    }

    #[test]
    fn artist_about_expands_and_stacks_the_store_without_losing_its_links() {
        let (ctx, mut app) = accessible_app("artist-banner");
        artist_overview_fixture(&mut app, false);
        app.locale = crate::i18n::Locale::Russian;
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::artist::show(app, ui, "art0", None);
        for width in [1910.0, 880.0, 372.0] {
            let frame = |app: &mut App, events| {
                view_frame_sized(&ctx, app, events, view, egui::vec2(width, 4800.0))
            };
            frame(&mut app, vec![]);
            let data = frame(&mut app, vec![]);
            let counter = sidebar_text(&data, "1 / 3");
            let previous = counter.left_center() - egui::vec2(16.0, 0.0);
            let next = counter.right_center() + egui::vec2(16.0, 0.0);
            assert!(next.x <= width);
            frame(&mut app, pointer_click(next, egui::PointerButton::Primary));
            assert_eq!(app.artist_pages["art0"].view.photo_index, 1);
            let changed = frame(&mut app, vec![]);
            assert!(changed.iter().any(|(s, _)| s == "2 / 3"));
            frame(
                &mut app,
                pointer_click(previous, egui::PointerButton::Primary),
            );
            assert_eq!(app.artist_pages["art0"].view.photo_index, 0);
            assert!(!app.artist_pages["art0"].view.expanded_biography);
            let rank = sidebar_text(&data, "#484");
            let label = sidebar_text(&data, "в мире");
            let product = sidebar_text(&data, "Live sessions on vinyl");
            let tokyo = sidebar_text(&data, "Tokyo");
            let osaka = sidebar_text(&data, "Osaka");
            let kyoto = sidebar_text(&data, "Kyoto");
            assert!(kyoto.right() <= width);
            if width >= 960.0 {
                assert!(tokyo.right() < osaka.left() && osaka.right() < kyoto.left());
            } else if width >= 640.0 {
                assert!(tokyo.right() < osaka.left() && kyoto.top() > osaka.bottom());
            } else {
                assert!(tokyo.bottom() < osaka.top() && osaka.bottom() < kyoto.top());
            }
            assert!(tokyo.right() <= width && tokyo.bottom() < product.top());
            app.actions.clear();
            frame(
                &mut app,
                pointer_click(tokyo.center(), egui::PointerButton::Primary),
            );
            assert!(app.actions.iter().any(|a|matches!(a,Action::OpenUrl(url) if url=="https://open.spotify.com/concert/demo0")));
            let bio = data
                .iter()
                .find(|(s, _)| s.starts_with("Field recordings"))
                .unwrap()
                .1;
            assert!(rank.bottom() <= label.top() + 3.0 && label.bottom() < bio.top());
            assert!(rank.right() <= width && bio.right() <= width && product.right() <= width);
            if width > 1060.0 {
                assert!(product.left() > rank.right() && product.top() < bio.top());
            } else {
                assert!(product.top() > bio.bottom());
            }
            app.actions.clear();
            frame(
                &mut app,
                pointer_click(product.center(), egui::PointerButton::Primary),
            );
            assert!(app.actions.iter().any(
                |a| matches!(a,Action::OpenUrl(url) if url=="https://example.invalid/demo/0")
            ));
            app.actions.clear();
            frame(
                &mut app,
                pointer_click(bio.center(), egui::PointerButton::Primary),
            );
            let open = frame(&mut app, vec![]);
            assert!(app.artist_pages["art0"].view.expanded_biography);
            let city = sidebar_text(&open, "London, GB");
            assert!(city.top() > bio.bottom() && city.right() <= width);
            let pick = sidebar_text(&open, "New album");
            assert!(pick.right() <= width);
            app.actions.clear();
            frame(
                &mut app,
                pointer_click(pick.center(), egui::PointerButton::Primary),
            );
            assert!(
                app.actions
                    .iter()
                    .any(|a| matches!(a,Action::Open(Page::Album(id)) if id=="alb0"))
            );
            let mut descriptions = open
                .iter()
                .filter(|(s, _)| s.starts_with("Field recordings"));
            let (full, position) = descriptions.next().expect("expanded biography");
            assert!(full.ends_with("cinema.") && position.top() > bio.bottom());
            assert!(
                descriptions.next().is_none(),
                "hide the preview while reading the full text"
            );
            frame(
                &mut app,
                pointer_click(bio.center(), egui::PointerButton::Primary),
            );
            assert!(!app.artist_pages["art0"].view.expanded_biography);
        }
        app.demo_artist_metadata(artist(0).uri, Default::default());
        let next = view_frame(&ctx, &mut app, vec![], view);
        assert!(next.iter().all(|(s, _)| s != "#484" && s != "Магазин"));
        app.backend.shutdown();
    }

    #[test]
    fn verified_artist_rows_use_only_the_current_profile_and_open_spotify_help() {
        let (ctx, mut app) = accessible_app("verified-artist");
        app.locale = crate::i18n::Locale::Russian;
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::artist::show(app, ui, "art0", None);
        let id = artist(0).uri;
        let label = "Подтверждено Spotify";
        let initial = view_frame(&ctx, &mut app, vec![], view);
        assert!(initial.iter().all(|(s, _)| s != label));
        for (banner, width) in [(true, 1690.0), (true, 484.0), (false, 415.0)] {
            let size = egui::vec2(width, 1240.0);
            app.demo_artist_metadata(
                id.clone(),
                crate::session_reads::PageMetadata {
                    artist_profile: crate::session_reads::ArtistProfile {
                        verified: true,
                        biography: Some("Short description".into()),
                        ..Default::default()
                    },
                    header_image: banner.then(|| image(100)[0].url.clone()),
                    play_counts: std::collections::HashMap::from([(id.clone(), 46_773_588)]),
                    ..Default::default()
                },
            );
            view_frame_sized(&ctx, &mut app, vec![], view, size);
            let visible = view_frame_sized(&ctx, &mut app, vec![], view, size);
            let name = sidebar_text(&visible, &artist(0).name);
            let badge = sidebar_text(&visible, label);
            let stats = visible
                .iter()
                .find(|(s, _)| s.contains("слушател"))
                .unwrap()
                .1;
            assert!(
                name.bottom() <= badge.top() && badge.bottom() <= stats.top(),
                "{name:?} {badge:?} {stats:?}"
            );
            assert!(badge.left() >= 0.0 && badge.right() <= width);
            app.actions.clear();
            view_frame_sized(
                &ctx,
                &mut app,
                pointer_click(badge.center(), egui::PointerButton::Primary),
                view,
                size,
            );
            assert!(app.actions.iter().any(|a|matches!(a,Action::OpenUrl(url) if url=="https://support.spotify.com/article/verified-by-spotify/")));
        }
        let side = crate::ui::now_playing::side_panel;
        view_frame(&ctx, &mut app, vec![], side);
        let panel = view_frame(&ctx, &mut app, vec![], side);
        assert!(panel.iter().any(|(s, _)| s == "Short description"));
        app.demo_artist_metadata(id, Default::default());
        let next = view_frame(&ctx, &mut app, vec![], side);
        assert!(next.iter().all(|(s, _)| s != "Short description"));
        let missing = view_frame(&ctx, &mut app, vec![], view);
        assert!(missing.iter().all(|(s, _)| s != label));
        app.backend.shutdown();
    }

    #[test]
    fn changing_native_dpi_keeps_text_and_artwork_on_the_current_display_scale() {
        fn check_text(shape: &egui::Shape, scale: f32) -> usize {
            match shape {
                egui::Shape::Text(text) => {
                    assert_eq!(
                        text.galley.pixels_per_point, scale,
                        "stale layout for {:?}",
                        text.galley.job.text,
                    );
                    1
                }
                egui::Shape::Vec(children) => children.iter().map(|s| check_text(s, scale)).sum(),
                _ => 0,
            }
        }

        let (ctx, mut app) = accessible_app("native-dpi");
        app.backend.set_offline(true);
        app.artist_headers
            .insert(artist(0).uri, image(100)[0].url.clone());
        let pages = [
            Page::Home,
            Page::Artist("art0".into()),
            Page::Playlist("pl1".into()),
            Page::Album("alb0".into()),
            Page::LikedSongs,
            Page::Search,
            Page::Queue,
            Page::Settings,
            Page::Podcasts,
            Page::Episodes,
            Page::User("demo".into()),
        ];
        for locale in [crate::i18n::Locale::Russian, crate::i18n::Locale::English] {
            app.locale = locale;
            for theme in [egui::Theme::Light, egui::Theme::Dark] {
                ctx.set_theme(theme);
                for page in &pages {
                    if matches!(page, Page::User(_)) {
                        profile_preview(&mut app);
                    } else {
                        app.open(page.clone());
                    }
                    let sidebar = app.settings.sidebar_width;
                    // Keep one live context throughout. A fresh context would
                    // hide stale text layouts and artwork decisions after a move.
                    for (scale, width, height) in [
                        (1.0, 1280.0, 800.0),
                        (1.25, 1280.0, 800.0),
                        (1.5, 1024.0, 720.0),
                        (2.0, 1920.0, 1080.0),
                        (1.0, 1280.0, 800.0),
                    ] {
                        let mut input = egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, height),
                            )),
                            ..Default::default()
                        };
                        input
                            .viewports
                            .entry(egui::ViewportId::ROOT)
                            .or_default()
                            .native_pixels_per_point = Some(scale);
                        let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
                        out.textures_delta.clear();
                        assert_eq!(out.pixels_per_point, scale);
                        assert_eq!(app.page(), page);
                        assert_eq!(
                            app.art_px(180.0),
                            crate::api::models::art_target(scale, 180.0)
                        );
                        let labels: usize =
                            out.shapes.iter().map(|s| check_text(&s.shape, scale)).sum();
                        assert!(labels > 3, "missing labels on {page:?} at {scale}");
                        let meshes = ctx.tessellate(out.shapes, scale);
                        assert!(!meshes.is_empty());
                        assert!(meshes.iter().all(|m| m.clip_rect.is_finite()));
                        assert_eq!(app.settings.sidebar_width, sidebar, "{page:?} at {scale}");
                        assert_eq!(app.palette.dark, theme == egui::Theme::Dark);
                    }
                }
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn artist_action_tint_follows_the_actual_banner_edge_and_scroll() {
        let (ctx, mut app) = accessible_app("artist-banner");
        let top = egui::Color32::from_rgb(112, 16, 16);
        let bottom = egui::Color32::from_rgb(18, 18, 18);
        let mid = top.lerp_to_gamma(bottom, 0.5);
        app.artist_headers
            .insert(artist(0).uri, image(100)[0].url.clone());
        for (width, scroll, expected) in [
            (1690.0, 0.0, 558.0),
            (1690.0, 220.0, 338.0),
            (484.0, 0.0, 220.0),
        ] {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 1240.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let body = egui::Rect::from_min_max(
                        egui::pos2(24.0, 12.0 - scroll),
                        egui::pos2(width - 24.0, 1240.0),
                    );
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
                    crate::ui::artist::show(&mut app, &mut child, "art0", Some((top, bottom)));
                },
            );
            out.textures_delta.clear();
            let gradient = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Mesh(mesh)
                        if mesh.vertices.first().is_some_and(|v| v.color == mid) =>
                    {
                        Some(mesh.calc_bounds())
                    }
                    _ => None,
                })
                .expect("visible artist action gradient");
            assert!((gradient.top() - expected).abs() <= 1.0, "{gradient:?}");
            assert_eq!(gradient.width(), width);
            assert_eq!(gradient.height(), 170.0);
            assert!(
                !out.shapes.iter().any(|s| matches!(&s.shape,
                egui::Shape::Mesh(mesh) if mesh.calc_bounds().top() < gradient.top()
                && mesh.vertices.iter().any(|v| v.color == mid))),
                "the action tint must never extend onto the artist photograph"
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn artist_likes_open_the_same_slice_in_stacked_and_wide_layouts() {
        use crate::model::{Action, RowContext};
        let page = Page::LikedByArtist("art0".into());
        assert_eq!(Page::decode(&page.encode()), Some(page.clone()));
        assert_eq!(Page::decode("liked-artist:"), None);
        assert_eq!(Page::decode("liked-artist:spotify:artist:art0"), None);
        for width in [620.0, 1240.0] {
            let (ctx, mut app) = accessible_app("artist-likes");
            app.locale = crate::i18n::Locale::English;
            app.open(Page::Artist("art0".into()));
            let mut other = track(1);
            other.artists[0].name = artist(0).name;
            other.artists[0].uri = Some(artist(0).uri);
            let mut collab = track(2);
            let mut guest = artist_ref(0);
            guest.id = None;
            collab.artists.push(guest);
            collab.name = "Guest appearance".into();
            let liked = &mut app.library.liked;
            liked.items = [track(0), other, collab]
                .into_iter()
                .map(|track| SavedTrack {
                    track: track.into(),
                    added_at: None,
                })
                .collect();
            liked.total = Some(3);
            liked.revision += 1;
            let size = egui::vec2(width, 2100.0);
            let artist_view =
                |app: &mut App, ui: &mut egui::Ui| crate::ui::artist::show(app, ui, "art0", None);
            view_frame_sized(&ctx, &mut app, vec![], artist_view, size);
            let painted = view_frame_sized(&ctx, &mut app, vec![], artist_view, size);
            let pos = sidebar_text(&painted, "By Bonobo").center();
            assert!(pos.x <= width && pos.y < size.y);
            sidebar_text(&painted, "2 songs");
            app.actions.clear();
            view_frame_sized(
                &ctx,
                &mut app,
                pointer_click(pos, egui::PointerButton::Primary),
                artist_view,
                size,
            );
            assert!(
                app.actions
                    .iter()
                    .any(|a| matches!(a, Action::Open(p) if p == &page))
            );
            app.actions.clear();
            app.open(page.clone());
            let likes = |app: &mut App, ui: &mut egui::Ui| {
                crate::ui::collection::liked_page(app, ui, app.page().clone())
            };
            view_frame_sized(&ctx, &mut app, vec![], likes, size);
            assert!(!app.library.liked.loading);
            let rows = &app.table_rows[&page];
            assert_eq!(rows.source_len, 3);
            assert_eq!(rows.items.len(), 2);
            assert_eq!(
                rows.duration_ms,
                Some(u64::from(track(0).duration_ms + track(2).duration_ms))
            );
            assert_eq!(
                rows.view.as_ref().unwrap().view_uris.as_deref().unwrap(),
                [track(0).uri, track(2).uri]
            );
            app.library
                .liked_filters
                .insert(page.clone(), "guest".into());
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| likes(&mut app, ui),
            );
            output.textures_delta.clear();
            let tree = output.platform_output.accesskit_update.unwrap();
            let play = accessible_node(&tree, "Play", egui::Role::Button);
            let rect = tree
                .nodes
                .iter()
                .find(|(id, _)| id == &play)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            let play_pos = egui::pos2(
                (rect.x0 + rect.x1) as f32 * 0.5,
                (rect.y0 + rect.y1) as f32 * 0.5,
            );
            app.actions.clear();
            view_frame_sized(
                &ctx,
                &mut app,
                pointer_click(play_pos, egui::PointerButton::Primary),
                likes,
                size,
            );
            assert!(app.actions.iter().any(|a| matches!(a, Action::PlayFromRow {
                context: RowContext::Uris(uris), uri, index: 0,
            } if uris.as_ref() == [track(2).uri] && uri == &track(2).uri)));
            app.actions.clear();
            app.apply(Action::Back, &ctx);
            assert_eq!(app.page(), &Page::Artist("art0".into()));
            app.backend.shutdown();
        }
    }

    #[test]
    fn playing_episode_menus_stay_bound_to_the_episode_and_open_its_show() {
        use crate::model::Action;
        use egui::accesskit::Role;
        for bar in [false, true] {
            let (ctx, mut app) = accessible_app(if bar {
                "episode-bar-menu"
            } else {
                "episode-panel-menu"
            });
            app.backend.set_offline(true);
            app.locale = crate::i18n::Locale::English;
            let mut ep = episode(0, 1);
            ep.id = "episode123".into();
            ep.uri = format!("spotify:episode:{}", ep.id);
            let state = &mut app.remote.as_mut().unwrap().state;
            state.is_playing = false;
            state.item = Some(PlayableItem::from(ep.clone()));
            app.saved.insert(ep.uri.clone(), false);
            let draw = |app: &mut App, events| {
                app.actions.clear();
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 800.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        if bar {
                            crate::ui::player_bar::show(app, ui);
                        } else {
                            crate::ui::now_playing::side_panel(app, ui);
                        }
                    },
                );
                out.textures_delta.clear();
                out.platform_output.accesskit_update.unwrap()
            };
            let click = |app: &mut App, label: &str, role, button| {
                let tree = draw(app, vec![]);
                let id = accessible_node(&tree, label, role);
                let b = tree
                    .nodes
                    .iter()
                    .find(|(node_id, _)| node_id == &id)
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap();
                let pos = egui::pos2(((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32);
                draw(app, pointer_click(pos, button));
            };
            let open = |app: &mut App| {
                if bar {
                    click(app, &ep.name, Role::Link, egui::PointerButton::Secondary);
                } else {
                    click(
                        app,
                        "More · Now playing",
                        Role::Button,
                        egui::PointerButton::Primary,
                    );
                }
                let tree = draw(app, vec![]);
                for label in ["Save episode", "Copy link", "Go to podcast", "Add to queue"] {
                    accessible_node(&tree, label, Role::Button);
                }
                assert!(!tree.nodes.iter().any(|(_, n)| matches!(
                    n.label(),
                    Some(
                        "Credits" | "Show the lyrics" | "Go to song radio" | "Save to Liked Songs"
                    )
                )));
            };
            draw(&mut app, vec![]);
            for (saved, label) in [(false, "Save episode"), (true, "Remove from Your Library")] {
                app.saved.insert(ep.uri.clone(), saved);
                click(&mut app, label, Role::Button, egui::PointerButton::Primary);
                assert!(
                    matches!(app.actions.as_slice(), [Action::ToggleSaved(uri)] if uri == &ep.uri)
                );
            }
            app.saved.insert(ep.uri.clone(), false);
            open(&mut app);
            click(
                &mut app,
                "Go to podcast",
                Role::Button,
                egui::PointerButton::Primary,
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(Page::Show(id))] if id == "sh1")
            );
            draw(&mut app, vec![]);
            open(&mut app);
            app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(track(0)));
            let tree = draw(&mut app, vec![]);
            assert!(!tree.nodes.iter().any(|(_, n)| n.role() == Role::MenuItem));
            app.backend.shutdown();
        }
    }

    fn lyrics_line_gestures(view: fn(&mut App, &mut egui::Ui)) {
        let (ctx, mut app) = accessible_app("lyrics-gesture");
        app.backend.set_offline(true);
        app.remote.as_mut().unwrap().state.is_playing = false;
        app.lyrics_following = false;
        app.lyrics_uri = Some(app.now_playing().unwrap().uri);
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        let draw = |app: &mut App, events| {
            app.actions.clear();
            view_frame_sized(&ctx, app, events, view, egui::vec2(1280.0, 800.0))
        };
        let text = "Every window holding someone's evening";
        let click_line = |app: &mut App| {
            draw(app, vec![]);
            let pos = sidebar_text(&draw(app, vec![]), text).center();
            assert!(pos.y < 800.0);
            pointer_click(pos, egui::PointerButton::Primary)
        };
        for change in [
            "timestamp",
            "destination",
            "song",
            "stale",
            "past-end",
            "untimed",
        ] {
            let mut press = click_line(&mut app);
            let release = press.pop().unwrap();
            draw(&mut app, press);
            let lyrics = app.lyrics.get_mut().unwrap().as_mut().unwrap();
            match change {
                "timestamp" => lyrics.lines[1].at_ms = Some(47_000),
                "destination" => app.selected_device = Some("new-output".into()),
                "song" => {
                    let before = app.lyrics_uri.take();
                    app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(track(3)));
                    app.lyrics_uri = Some(app.now_playing().unwrap().uri);
                    assert_ne!(before, app.lyrics_uri);
                }
                "stale" => app.lyrics_uri = Some("spotify:track:previous".into()),
                "past-end" => lyrics.lines[1].at_ms = Some(u32::MAX),
                "untimed" => lyrics.synced = false,
                _ => unreachable!(),
            }
            let check = |app: &mut App, events| {
                draw(app, events);
                assert!(
                    !app.lyrics_following
                        && !app.actions.iter().any(|a| matches!(
                            a,
                            Action::Seek(_) | Action::SeekTrack { .. } | Action::FollowLyrics
                        )),
                    "{change}: {:?}",
                    app.actions
                );
            };
            check(&mut app, vec![release]);
            if matches!(change, "stale" | "past-end" | "untimed") {
                let click = click_line(&mut app);
                check(&mut app, click);
            }
            app.lyrics_uri = Some(app.now_playing().unwrap().uri);
            app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        }
        let click = click_line(&mut app);
        draw(&mut app, click);
        let now = app.now_playing().unwrap();
        let sought = app.actions.iter().any(|action| {
            matches!(action, Action::SeekTrack { uri, at: 46_500, target }
                if uri == &now.uri && target == &app.target())
        });
        assert!(sought, "{:?}", app.actions);
        app.backend.shutdown();
    }

    #[test]
    fn lyrics_line_gestures_in_the_side_panel() {
        lyrics_line_gestures(crate::ui::lyrics::side_panel);
    }

    #[test]
    fn lyrics_line_gestures_in_fullscreen() {
        lyrics_line_gestures(crate::ui::lyrics::fullscreen);
    }

    #[test]
    fn short_panel_lyrics_keep_the_sung_line_visible_and_clickable() {
        for locale in [crate::i18n::Locale::English, crate::i18n::Locale::Russian] {
            let (ctx, mut app) = accessible_app("short-lyrics");
            app.backend.set_offline(true);
            app.locale = locale;
            app.remote.as_mut().unwrap().state.is_playing = false;
            let now = app.now_playing().unwrap();
            app.lyrics_uri = Some(now.uri);
            let lyrics = sample_lyrics();
            let line = &lyrics.lines[lyrics.active_line(now.position_ms).unwrap()];
            let text = line.text.clone();
            let time = line.at_ms.unwrap();
            app.lyrics = Loadable::Loaded(Some(lyrics));
            app.lyrics_following = true;
            let frame = |app: &mut App, events| {
                view_frame_sized(
                    &ctx,
                    app,
                    events,
                    crate::ui::lyrics::side_panel,
                    egui::vec2(304.0, 76.0),
                )
            };
            for _ in 0..40 {
                frame(&mut app, vec![]);
            }
            let rows = frame(&mut app, vec![]);
            let rect = sidebar_text(&rows, &text);
            assert!(
                rect.top() >= 30.0 && rect.bottom() <= 76.0,
                "{text} {rect:?}"
            );
            app.actions.clear();
            frame(
                &mut app,
                pointer_click(rect.center(), egui::PointerButton::Primary),
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::SeekTrack { at, .. }] if *at == time)
            );
            for size in [
                egui::vec2(440.0, 620.0),
                egui::vec2(304.0, 210.0),
                egui::vec2(304.0, 76.0),
            ] {
                for _ in 0..36 {
                    view_frame_sized(&ctx, &mut app, vec![], crate::ui::lyrics::side_panel, size);
                }
                let rows =
                    view_frame_sized(&ctx, &mut app, vec![], crate::ui::lyrics::side_panel, size);
                let rect = sidebar_text(&rows, &text);
                assert!(
                    rect.top() >= 30.0 && rect.bottom() <= size.y,
                    "resize: {size:?} {rect:?}"
                );
            }
            let rows = frame(&mut app, vec![]);
            let rect = sidebar_text(&rows, &text);
            assert!(
                rect.top() >= 30.0 && rect.bottom() <= 76.0,
                "resize: {text} {rect:?}"
            );
            frame(
                &mut app,
                vec![
                    egui::Event::PointerMoved(rect.center()),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -12.0),
                        modifiers: egui::Modifiers::NONE,
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                    },
                ],
            );
            assert!(!app.lyrics_following);
            for _ in 0..20 {
                frame(&mut app, vec![]);
            }
            let rows = frame(&mut app, vec![]);
            let button = crate::i18n::pgettext(locale, "lyrics", "Follow");
            let pos = sidebar_text(&rows, &button);
            assert!(pos.left() >= 0.0 && pos.right() < 304.0, "{pos:?}");
            frame(
                &mut app,
                pointer_click(pos.center(), egui::PointerButton::Primary),
            );
            assert!(app.lyrics_following);
            app.backend.shutdown();
        }
    }

    #[test]
    fn short_panel_now_playing_keeps_the_title_and_cover_action_visible() {
        let (ctx, mut app) = accessible_app("short-now");
        app.backend.set_offline(true);
        app.remote.as_mut().unwrap().state.is_playing = false;
        let now = app.now_playing().unwrap();
        let frame = |app: &mut App, events| {
            view_frame_sized(
                &ctx,
                app,
                events,
                crate::ui::now_playing::side_panel,
                egui::vec2(304.0, 76.0),
            )
        };
        for _ in 0..20 {
            frame(&mut app, vec![]);
        }
        let rows = frame(&mut app, vec![]);
        let title = sidebar_text(&rows, &now.title);
        assert!(title.top() >= 30.0 && title.bottom() <= 76.0, "{title:?}");
        app.actions.clear();
        frame(
            &mut app,
            pointer_click(egui::pos2(32.0, 52.0), egui::PointerButton::Primary),
        );
        assert!(matches!(
            app.actions.as_slice(),
            [Action::Open(Page::Album(_))]
        ));
        app.backend.shutdown();
    }

    #[test]
    fn now_playing_buttons_and_artist_links_dispatch_only_their_own_action() {
        use crate::model::Action;
        use crate::ui::now_playing::side_panel;
        use egui::accesskit::Role;
        for width in [crate::theme::SIDE_PANEL_MIN_WIDTH, 420.0] {
            let (ctx, mut app) = accessible_app("preview-controls");
            app.settings.queue_width = width;
            app.locale = crate::i18n::Locale::English;
            let state = &mut app.remote.as_mut().unwrap().state;
            state.is_playing = false;
            let mut song = track(0);
            song.name = "A deliberately very long title ".repeat(6);
            song.artists = (0..5).map(artist_ref).collect();
            state.item = Some(PlayableItem::from(song.clone()));
            app.saved.insert(artist(0).uri, false);
            app.saved.insert(artist(1).uri, true);
            let draw = |app: &mut App, events| {
                app.actions.clear();
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 2200.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| side_panel(app, ui),
                );
                out.textures_delta.clear();
                out.platform_output.accesskit_update.unwrap()
            };
            let click = |app: &mut App, name: &str, role| {
                let tree = draw(app, vec![]);
                let id = accessible_node(&tree, name, role);
                let b = tree
                    .nodes
                    .iter()
                    .find(|(node_id, _)| node_id == &id)
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap();
                assert!(
                    b.x0 >= 1280.0 - width as f64 - 1.0 && b.x1 <= 1280.0,
                    "{name} {b:?}"
                );
                let pos = egui::pos2(((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32);
                draw(app, pointer_click(pos, egui::PointerButton::Primary))
            };
            draw(&mut app, vec![]);
            let context = app.playing_from().unwrap();
            click(&mut app, &context.name, Role::Link);
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(page)] if Some(page) == context.page.as_ref())
            );
            click(&mut app, &song.album.as_ref().unwrap().name, Role::Link);
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(Page::Album(id))] if id == "alb0")
            );
            click(&mut app, "Close · Now playing", Role::Button);
            assert!(matches!(
                app.actions.as_slice(),
                [Action::ToggleNowPlayingPanel]
            ));
            click(&mut app, "Enlarge cover · Now playing", Role::Button);
            assert!(matches!(app.actions.as_slice(),
                [Action::ShowDialog(Dialog::CoverArt { url, title, .. })]
                if Some(url.as_str()) == song.image(640) && title == &song.name));
            click(&mut app, "Copy link", Role::Button);
            assert!(matches!(app.actions.as_slice(), [Action::CopyLink(uri)] if uri == &song.uri));
            click(&mut app, "Remove from Liked Songs", Role::Button);
            assert!(
                matches!(app.actions.as_slice(), [Action::ToggleSaved(uri)] if uri == &song.uri)
            );
            click(&mut app, &artist(1).name, Role::Link);
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == "art1")
            );
            click(
                &mut app,
                &format!("Follow · {}", artist(0).name),
                Role::Button,
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::ToggleSaved(uri)] if uri == &artist(0).uri)
            );
            click(
                &mut app,
                &format!("Following · {}", artist(1).name),
                Role::Button,
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::ToggleSaved(uri)] if uri == &artist(1).uri)
            );
            click(&mut app, "More · Now playing", Role::Button);
            let menu = draw(&mut app, vec![]);
            let id = accessible_node(&menu, "Credits", Role::Button);
            let bounds = menu
                .nodes
                .iter()
                .find(|(n, _)| *n == id)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            let at = egui::pos2(
                (bounds.x0 + bounds.x1) as f32 * 0.5,
                (bounds.y0 + bounds.y1) as f32 * 0.5,
            );
            draw(&mut app, pointer_click(at, egui::PointerButton::Primary));
            let revealed = draw(&mut app, vec![]);
            accessible_node(&revealed, "Show less", Role::Link);
            assert!(
                revealed.nodes.iter().any(
                    |(_, n)| n.label() == Some("Ninja Tune") || n.value() == Some("Ninja Tune")
                )
            );
            click(&mut app, "Show less", Role::Link);
            click(&mut app, "Show all", Role::Link);
            assert!(app.actions.is_empty());
            click(&mut app, &artist(4).name, Role::Link);
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == "art4")
            );
            click(&mut app, "More · Now playing", Role::Button);
            let menu = draw(&mut app, vec![]);
            accessible_node(&menu, "Add to queue", Role::Button);
            accessible_node(&menu, "Show the lyrics", Role::Button);
            accessible_node(&menu, "Credits", Role::Button);
            assert!(app.actions.is_empty());
            app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(track(1)));
            let switched = draw(&mut app, vec![]);
            assert!(!egui::Popup::is_any_open(&ctx));
            assert!(
                !switched
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Add to queue"))
            );
            click(&mut app, "More · Now playing", Role::Button);
            let mut ep = episode(0, 0);
            ep.uri = "spotify:episode:demo".into();
            let title = ep.name.clone();
            app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(ep));
            let tree = draw(&mut app, vec![]);
            assert!(!egui::Popup::is_any_open(&ctx));
            accessible_node(&tree, "More · Now playing", Role::Button);
            assert!(!tree.nodes.iter().any(|(_, node)| matches!(
                node.label(),
                Some("Show the lyrics" | "Credits" | "Add to queue")
            )));
            click(&mut app, "Save episode", Role::Button);
            assert!(
                matches!(app.actions.as_slice(), [Action::ToggleSaved(uri)] if uri == "spotify:episode:demo")
            );
            click(&mut app, &title, Role::Link);
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(Page::Show(id))] if id == "sh0")
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn now_playing_artist_press_does_not_follow_a_replaced_credit() {
        use crate::ui::now_playing::side_panel;

        let (ctx, mut app) = accessible_app("preview-artist-refresh");
        app.settings.queue_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        let mut song = track(0);
        song.artists = vec![artist_ref(0)];
        // Keep all three hit targets in place by using uncached artists.
        song.artists[0].id = Some("oldcredit".into());
        song.artists[0].uri = Some("spotify:artist:oldcredit".into());
        song.artists[0].name = "Same artist label".into();
        let state = &mut app.remote.as_mut().unwrap().state;
        state.is_playing = false;
        state.item = Some(PlayableItem::from(song.clone()));
        let draw = |app: &mut App, events| {
            app.actions.clear();
            view_frame(&ctx, app, events, side_panel)
        };
        draw(&mut app, vec![]);
        let painted = draw(&mut app, vec![]);
        let positions = painted
            .iter()
            .filter(|(name, _)| name == "Same artist label")
            .map(|(_, rect)| rect.center())
            .collect::<Vec<_>>();
        assert_eq!(positions.len(), 3, "{positions:?}");
        for (index, pos) in positions.into_iter().enumerate() {
            let new_id = format!("newcredit{index}");
            let mut press = pointer_click(pos, egui::PointerButton::Primary);
            let release = press.pop().unwrap();
            draw(&mut app, press);
            song.artists[0].id = Some(new_id.clone());
            song.artists[0].uri = Some(format!("spotify:artist:{new_id}"));
            app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(song.clone()));
            draw(&mut app, vec![release]);
            assert!(
                app.actions.is_empty(),
                "opened a new destination at {pos:?}: {:?}",
                app.actions
            );
            draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == &new_id),
                "{pos:?}: {:?}",
                app.actions
            );
        }
    }

    #[test]
    fn now_playing_artist_count_opens_all_credits_and_disappears_when_names_fit() {
        use crate::ui::now_playing::side_panel;
        use egui::accesskit::{Action as Access, Role};

        for compact in [false, true] {
            let (ctx, mut app) = accessible_app("preview-artist-count");
            app.settings.queue_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
            app.locale = crate::i18n::Locale::English;
            let mut song = track(0);
            song.artists = (0..5).map(artist_ref).collect();
            song.artists[0].name = "طويل ".repeat(24);
            let state = &mut app.remote.as_mut().unwrap().state;
            state.is_playing = false;
            state.item = Some(PlayableItem::from(song.clone()));
            let draw = |app: &mut App, events| {
                app.actions.clear();
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, if compact { 132.0 } else { 1900.0 }),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| side_panel(app, ui),
                );
                out.textures_delta.clear();
                out.platform_output.accesskit_update.unwrap()
            };
            draw(&mut app, vec![]);
            let tree = draw(&mut app, vec![]);
            let button = accessible_node(&tree, "Show all · Artists (+4)", Role::Button);
            let bounds = |id| {
                tree.nodes
                    .iter()
                    .find(|(node, _)| *node == id)
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap()
            };
            let count = bounds(button);
            // The same artist is also linked from About and Credits.
            let first = tree
                .nodes
                .iter()
                .filter(|(_, node)| {
                    node.role() == Role::Link && node.label() == Some(song.artists[0].name.as_str())
                })
                .filter_map(|(_, node)| node.bounds())
                .find(|rect| rect.y0 < count.y1 && rect.y1 > count.y0)
                .expect("artist link beside the count");
            let share = bounds(accessible_node(&tree, "Copy link", Role::Button));
            assert!(
                first.x1 <= count.x0 && count.x1 <= share.x0,
                "{first:?} {count:?} {share:?}"
            );
            assert!(
                count.y0 >= 0.0 && count.y1 <= if compact { 132.0 } else { 1900.0 },
                "{count:?}"
            );
            let events = if compact {
                vec![accessible_action(button, Access::Click, None)]
            } else {
                pointer_click(
                    egui::pos2(count.x0 as f32 + 5.0, count.y0 as f32 + 5.0),
                    egui::PointerButton::Primary,
                )
            };
            draw(&mut app, events);
            assert!(app.actions.is_empty(), "{:?}", app.actions);
            for _ in 0..24 {
                draw(&mut app, vec![]);
            }
            let expanded = draw(&mut app, vec![]);
            let less = accessible_node(&expanded, "Show less", Role::Link);
            if compact {
                let top = expanded
                    .nodes
                    .iter()
                    .find(|(id, _)| *id == less)
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap();
                assert!(
                    top.y0 >= 0.0 && top.y1 <= 132.0,
                    "credits stayed off screen: {top:?}"
                );
            }
            let last = accessible_node(&expanded, &artist(4).name, Role::Link);
            draw(&mut app, vec![accessible_action(last, Access::Click, None)]);
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == "art4")
            );
            song.artists.truncate(2);
            song.artists[0].name = "One".into();
            song.artists[1].name = "Two".into();
            app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(song));
            let short = draw(&mut app, vec![]);
            accessible_node(&short, "One", Role::Link);
            accessible_node(&short, "Two", Role::Link);
            assert!(!short.nodes.iter().any(|(_, node)| {
                node.label()
                    .is_some_and(|s| s.starts_with("Show all · Artists"))
            }));
        }
    }

    #[test]
    fn now_playing_links_keep_their_destination_during_metadata_refreshes() {
        use crate::ui::now_playing::side_panel;

        let (ctx, mut app) = accessible_app("preview-source-refresh");
        app.settings.queue_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        app.locale = crate::i18n::Locale::English;
        let mut song = track(0);
        song.name = "Same song".into();
        let state = &mut app.remote.as_mut().unwrap().state;
        state.is_playing = false;
        state.item = Some(PlayableItem::from(song.clone()));
        state.context = Some(Context {
            uri: "spotify:playlist:sourceA".into(),
            kind: "playlist".into(),
        });
        let draw = |app: &mut App, events| {
            app.actions.clear();
            view_frame(&ctx, app, events, side_panel)
        };
        draw(&mut app, vec![]);
        let painted = draw(&mut app, vec![]);
        let title = sidebar_text(&painted, &song.name).center();
        let source = sidebar_text(&painted, "Playlist").center();
        let album = sidebar_text(&painted, &song.album.as_ref().unwrap().name).center();
        let cover = egui::pos2(title.x, title.y - 100.0);
        for (index, pos) in [source, title, album, cover].into_iter().enumerate() {
            let mut press = pointer_click(pos, egui::PointerButton::Primary);
            let release = press.pop().unwrap();
            draw(&mut app, press);
            let state = &mut app.remote.as_mut().unwrap().state;
            let expected = if index == 0 {
                state.context.as_mut().unwrap().uri = "spotify:playlist:sourceB".into();
                Page::Playlist("sourceB".into())
            } else {
                let id = format!("changed{index}");
                let album = song.album.as_mut().unwrap();
                album.id = id.clone();
                album.uri = format!("spotify:album:{id}");
                state.item = Some(PlayableItem::from(song.clone()));
                Page::Album(id)
            };
            draw(&mut app, vec![release]);
            assert!(
                app.actions.is_empty(),
                "replaced destination at {pos:?}: {:?}",
                app.actions
            );
            draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(page)] if *page == expected),
                "{pos:?}: {:?}",
                app.actions
            );
        }
    }

    #[test]
    fn now_playing_tour_dates_follow_the_primary_artist_only() {
        use crate::ui::now_playing::side_panel;
        let (ctx, mut app) = accessible_app("artist-banner");
        artist_overview_fixture(&mut app, false);
        let draw = |app: &mut App, events| {
            view_frame_sized(&ctx, app, events, side_panel, egui::vec2(1280.0, 2300.0))
        };
        for width in [crate::theme::SIDE_PANEL_MIN_WIDTH, 420.0] {
            app.settings.queue_width = width;
            app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(track(0)));
            draw(&mut app, vec![]);
            let data = draw(&mut app, vec![]);
            let first = sidebar_text(&data, "Tokyo");
            let second = sidebar_text(&data, "Osaka");
            assert!(first.bottom() < second.top() && first.left() >= 1280.0 - width);
            assert!(!data.iter().any(|(s, _)| s == "Kyoto"));
            app.actions.clear();
            draw(
                &mut app,
                pointer_click(second.center(), egui::PointerButton::Primary),
            );
            assert!(app.actions.iter().any(|a|matches!(a,Action::OpenUrl(url) if url=="https://open.spotify.com/concert/demo1")));
            app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(track(1)));
            let next = draw(&mut app, vec![]);
            assert!(!next.iter().any(|(s, _)| s == "Tokyo" || s == "Osaka"));
        }
    }

    #[test]
    fn now_playing_long_titles_use_one_row_and_keep_the_actions_clear() {
        use crate::model::Action;
        use crate::ui::now_playing::side_panel;
        use egui::accesskit::{Action as Access, Role};

        for width in [crate::theme::SIDE_PANEL_MIN_WIDTH, 420.0] {
            let (ctx, mut app) = accessible_app("preview-title");
            app.locale = crate::i18n::Locale::English;
            let mut song = track(0);
            let draw = |app: &mut App, events| {
                app.actions.clear();
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 900.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| side_panel(app, ui),
                );
                out.textures_delta.clear();
                out.platform_output.accesskit_update.unwrap()
            };
            app.settings.queue_width = width;
            for title in [
                "Очень длинное название песни ".repeat(9),
                "Unbroken".repeat(18),
                "أغنية طويلة ".repeat(12),
            ] {
                song.name.clone_from(&title);
                let state = &mut app.remote.as_mut().unwrap().state;
                state.is_playing = false;
                state.item = Some(PlayableItem::from(song.clone()));
                draw(&mut app, vec![]);
                let tree = draw(&mut app, vec![]);
                let bounds = |id| {
                    tree.nodes
                        .iter()
                        .find(|(n, _)| *n == id)
                        .unwrap()
                        .1
                        .bounds()
                        .unwrap()
                };
                let node = accessible_node(&tree, &title, Role::Link);
                let label = bounds(node);
                let share = bounds(accessible_node(&tree, "Copy link", Role::Button));
                assert!((17.0..=34.0).contains(&(label.y1 - label.y0)), "{label:?}");
                assert!(
                    label.x0 >= 1280.0 - f64::from(width) && label.x1 < share.x0,
                    "{label:?} {share:?}"
                );
                draw(&mut app, vec![accessible_action(node, Access::Click, None)]);
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Album(id))] if id == "alb0")
                );
            }
        }
    }

    #[test]
    fn now_playing_does_not_open_a_replacement_album_on_release() {
        use crate::model::Action;
        use crate::ui::now_playing::side_panel;

        let (ctx, mut app) = accessible_app("cover-skip");
        app.settings.queue_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        let state = &mut app.remote.as_mut().unwrap().state;
        state.is_playing = false;
        state.item = Some(PlayableItem::from(track(0)));
        let pos = egui::pos2(1140.0, 170.0);
        let mut press = pointer_click(pos, egui::PointerButton::Primary);
        let release = press.pop().unwrap();
        let draw = |app: &mut App, events| {
            app.actions.clear();
            view_frame_sized(&ctx, app, events, side_panel, egui::vec2(1280.0, 640.0));
            app.actions
                .retain(|a| !matches!(a, Action::PreviewTrack(_)));
        };
        draw(&mut app, vec![]);
        draw(&mut app, press);
        app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(track(1)));
        draw(&mut app, vec![release]);
        assert!(
            app.actions.is_empty(),
            "opened a different album: {:?}",
            app.actions
        );
        draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
        assert!(matches!(app.actions.as_slice(), [Action::Open(Page::Album(id))] if id == "alb1"));
    }

    #[test]
    fn now_playing_does_not_play_a_replacement_queue_row_on_release() {
        use crate::model::Action;
        use crate::ui::now_playing::side_panel;
        let (ctx, mut app) = accessible_app("next-replaced");
        app.settings.queue_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        app.remote.as_mut().unwrap().state.is_playing = false;
        let next = |index| {
            let mut item = track(index);
            item.name = "Next track".into();
            Loadable::Loaded(Queue {
                queue: vec![PlayableItem::from(item)],
                ..Default::default()
            })
        };
        let draw = |app: &mut App, events| {
            app.actions.clear();
            view_frame_sized(&ctx, app, events, side_panel, egui::vec2(1280.0, 2200.0))
        };
        app.queue = next(1);
        draw(&mut app, vec![]);
        let pos = sidebar_text(&draw(&mut app, vec![]), "Next track").center();
        let mut press = pointer_click(pos, egui::PointerButton::Primary);
        let release = press.pop().unwrap();
        draw(&mut app, press);
        app.queue = next(2);
        draw(&mut app, vec![release]);
        assert!(
            app.actions.is_empty(),
            "played a different row: {:?}",
            app.actions
        );
        draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
        assert!(
            matches!(app.actions.as_slice(), [Action::PlayFromRow { uri, index: 0, .. }] if uri == &track(2).uri)
        );
    }

    #[test]
    fn now_playing_lyrics_do_not_seek_a_new_timestamp_under_the_pointer() {
        use crate::lyrics::{Line, Lyrics};
        use crate::model::Action;
        use crate::ui::now_playing::side_panel;

        let (ctx, mut app) = accessible_app("preview-timestamp");
        app.settings.queue_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        app.remote.as_mut().unwrap().state.is_playing = false;
        app.lyrics_uri = Some(app.playback_snapshot().unwrap().uri.clone());
        app.lyrics = Loadable::Loaded(Some(Lyrics {
            synced: true,
            lines: (0..4)
                .map(|i| Line {
                    text: format!("Line {i}"),
                    at_ms: Some(80_000 + i * 10_000),
                })
                .collect(),
            ..Default::default()
        }));
        let draw = |app: &mut App, events| {
            app.actions.clear();
            view_frame(&ctx, app, events, side_panel)
        };
        draw(&mut app, vec![]);
        let pos = sidebar_text(&draw(&mut app, vec![]), "Line 1").center();
        let mut press = pointer_click(pos, egui::PointerButton::Primary);
        let release = press.pop().unwrap();
        draw(&mut app, press);
        app.remote.as_mut().unwrap().state.progress_ms = Some(91_000);
        let moved = draw(&mut app, vec![release]);
        assert!(sidebar_text(&moved, "Line 2").contains(pos));
        assert!(
            app.actions.is_empty(),
            "sought the wrong line: {:?}",
            app.actions
        );
        let mut press = pointer_click(pos, egui::PointerButton::Primary);
        let release = press.pop().unwrap();
        draw(&mut app, press);
        app.selected_device = Some("different-output".into());
        draw(&mut app, vec![release]);
        assert!(
            app.actions.is_empty(),
            "sought on a different device: {:?}",
            app.actions
        );
        draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
        assert!(matches!(
            app.actions.as_slice(),
            [Action::SeekTrack { at: 100_000, .. }]
        ));
    }

    #[test]
    fn now_playing_slide_keeps_the_column_fixed_and_clicks_inside_the_moving_cover() {
        use crate::ui::now_playing::{begin_open, side_panel};
        let (ctx, mut app) = accessible_app("slide-cover");
        app.budget = crate::power::Budget::Normal;
        app.settings.queue_width = 420.0 + f32::from(crate::theme::SHELL_GAP);
        let mut draw = |time: f64, click: Option<f32>| {
            app.actions.clear();
            let mut passes = 0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    time: Some(time),
                    events: click
                        .map(|x| pointer_click(egui::pos2(x, 200.0), egui::PointerButton::Primary))
                        .unwrap_or_default(),
                    ..Default::default()
                },
                |ui| {
                    passes += 1;
                    if time == 0.0 && passes == 1 {
                        begin_open(&ctx);
                        ctx.request_discard("measure the opening panel twice");
                    }
                    side_panel(&mut app, ui);
                    assert_eq!(ui.available_width(), 852.0);
                },
            );
            output.textures_delta.clear();
            if time == 0.0 {
                assert_eq!(passes, 2);
            }
            app.actions
                .iter()
                .any(|a| matches!(a, Action::Open(Page::Album(_))))
        };
        // At 100 ms the cover starts around x937. Its resting left edge is x868.
        draw(0.0, None);
        draw(0.099, None);
        assert!(!draw(0.100, Some(890.0)));
        assert!(draw(0.101, Some(1050.0)));
        draw(0.25, None);
        assert!(draw(0.26, Some(890.0)));
        app.backend.shutdown();
    }

    #[test]
    fn now_playing_retries_the_profile_when_the_session_becomes_ready() {
        use crate::ui::now_playing::side_panel;
        let (ctx, mut app) = accessible_app("profile-session");
        let uri = artist(0).uri;
        app.offline = false;
        app.network_reachable = true;
        app.play_count_reads.remove(&uri);
        let requests = |app: &mut App, ready| {
            app.local_ready = ready;
            app.actions.clear();
            view_frame(&ctx, app, vec![], side_panel);
            app.actions
                .iter()
                .filter(|a| matches!(a, Action::RequestPlayCounts(id) if id == &uri))
                .count()
        };
        assert_eq!(requests(&mut app, false), 0);
        assert_eq!(requests(&mut app, true), 1);
        app.demo_artist_metadata(uri.clone(), Default::default());
        assert_eq!(requests(&mut app, true), 0);
        app.backend.shutdown();
    }

    #[test]
    fn now_playing_refreshes_the_same_track_once_on_reconnect() {
        use crate::ui::now_playing::side_panel;
        let (ctx, mut app) = accessible_app("preview-reconnect");
        app.locale = crate::i18n::Locale::English;
        app.remote.as_mut().unwrap().state.is_playing = false;
        // Keep the backend offline. Exercise the network events seen by the UI.
        app.offline = false;
        let mut frame = |online: bool| {
            app.network_reachable = online;
            app.actions.clear();
            view_frame(&ctx, &mut app, vec![], side_panel);
            std::mem::take(&mut app.actions)
        };
        assert!(frame(false).is_empty());
        assert!(
            matches!(frame(true).as_slice(), [Action::PreviewTrack(uri)] if uri == &track(0).uri)
        );
        assert!(frame(true).is_empty());
        assert!(frame(false).is_empty());
        assert!(matches!(frame(true).as_slice(), [Action::PreviewTrack(_)]));
        app.backend.shutdown();
    }

    #[test]
    fn now_playing_limits_wrapped_lyrics_and_keeps_the_next_seek_target() {
        use crate::lyrics::{Line, Lyrics};
        use crate::ui::now_playing::side_panel;

        let (ctx, mut app) = accessible_app("preview-long-lines");
        app.locale = crate::i18n::Locale::English;
        app.remote.as_mut().unwrap().state.is_playing = false;
        app.lyrics_uri = Some(app.now_playing().unwrap().uri);
        let lines = ["First", "Second", "Third"]
            .map(|prefix| format!("{prefix} {}", "an extremely long line ".repeat(12)));
        app.lyrics = Loadable::Loaded(Some(Lyrics {
            synced: true,
            lines: lines
                .iter()
                .enumerate()
                .map(|(i, text)| Line {
                    text: text.clone(),
                    at_ms: Some(80_000 + i as u32 * 10_000),
                })
                .collect(),
            ..Default::default()
        }));
        for width in [crate::theme::SIDE_PANEL_MIN_WIDTH, 428.0] {
            app.settings.queue_width = width;
            view_frame(&ctx, &mut app, vec![], side_panel);
            let painted = view_frame(&ctx, &mut app, vec![], side_panel);
            let first = sidebar_text(&painted, &lines[0]);
            let second = sidebar_text(&painted, &lines[1]);
            assert!(
                second.bottom() - first.top() < 130.0,
                "{width}: {first:?}, {second:?}"
            );
            assert!(!painted.iter().any(|(s, _)| s == &lines[2]));
            app.actions.clear();
            view_frame(
                &ctx,
                &mut app,
                pointer_click(second.center(), egui::PointerButton::Primary),
                side_panel,
            );
            assert!(matches!(
                app.actions.as_slice(),
                [Action::SeekTrack { at: 90_000, .. }]
            ));
        }
        app.backend.shutdown();
    }

    #[test]
    fn recording_credits_expand_and_follow_the_current_song() {
        use crate::ui::now_playing::side_panel;
        let (ctx, mut app) = accessible_app("recording-credits");
        app.locale = crate::i18n::Locale::Russian;
        app.settings.queue_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        app.remote.as_mut().unwrap().state.is_playing = false;
        let uri = app.now_playing().unwrap().uri;
        let Some(PlayableItem::Track(song)) = &mut app.remote.as_mut().unwrap().state.item else {
            panic!()
        };
        std::sync::Arc::make_mut(song).artists = (0..5).map(artist_ref).collect();
        recording_credits(&mut app, &uri);
        let draw = |app: &mut App, events| {
            app.actions.clear();
            view_frame_sized(&ctx, app, events, side_panel, egui::vec2(1280.0, 2300.0))
        };
        draw(&mut app, vec![]);
        let initial = draw(&mut app, vec![]);
        let contains = |s: &str| initial.iter().any(|(label, _)| label == s);
        assert!(contains("Композитор • Гитара"));
        assert!(contains("Автор текста"));
        assert!(!contains("Продюсер"));
        let expand = sidebar_text(&initial, "Показать все");
        draw(
            &mut app,
            pointer_click(expand.center(), egui::PointerButton::Primary),
        );
        let opened = draw(&mut app, vec![]);
        assert!(opened.iter().any(|(s, _)| s == "Продюсер"));
        // The same names can also occur in the song header and next-up row.
        let top = sidebar_text(&opened, "Сведения").bottom();
        let bottom = sidebar_text(&opened, "Альбом").top();
        let rows: Vec<_> = opened
            .iter()
            .filter(|(_, rect)| (top..bottom).contains(&rect.center().y))
            .cloned()
            .collect();
        for index in 0..5 {
            let name = artist(index).name;
            assert_eq!(rows.iter().filter(|(s, _)| *s == name).count(), 1, "{name}");
        }
        let credit = sidebar_text(&rows, &artist(3).name);
        draw(
            &mut app,
            pointer_click(credit.center(), egui::PointerButton::Primary),
        );
        assert!(
            app.actions
                .iter()
                .any(|a| matches!(a,Action::Open(Page::Artist(id)) if id=="art3"))
        );
        let mut next = track(5);
        next.uri = "spotify:track:changed".into();
        app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(next));
        let changed = draw(&mut app, vec![]);
        assert!(
            !changed
                .iter()
                .any(|(s, _)| s == "Lee Taylor" || s == "Продюсер")
        );
        app.backend.shutdown();
    }

    #[test]
    fn now_playing_credits_follow_the_active_playback_source() {
        use crate::ui::now_playing::side_panel;
        let (ctx, mut app) = accessible_app("local-credits");
        app.locale = crate::i18n::Locale::Russian;
        use librespot_metadata::artist::ArtistRole::*;
        app.remote.as_mut().unwrap().state.is_playing = false;
        app.local_ready = true;
        app.local.track = Some(crate::player::LocalTrack {
            uri: app.now_playing().unwrap().uri,
            artists: (0..3).map(artist_ref).collect(),
            artist_roles: vec![
                ARTIST_ROLE_MAIN_ARTIST,
                ARTIST_ROLE_MAIN_ARTIST,
                ARTIST_ROLE_COMPOSER,
            ],
            ..Default::default()
        });
        app.local.playback = crate::player::Playback::Paused;
        let draw = |app: &mut App| {
            let size = egui::vec2(1280.0, 2100.0);
            view_frame_sized(&ctx, app, vec![], side_panel, size);
            let painted = view_frame_sized(&ctx, app, vec![], side_panel, size);
            let count = |label: &str| painted.iter().filter(|(s, _)| s == label).count();
            (count("Основной исполнитель"), count("Композитор"))
        };
        assert_eq!(draw(&mut app), (2, 1));
        app.local.playback = crate::player::Playback::Stopped;
        assert_eq!(draw(&mut app), (1, 0));
        app.local.track.as_mut().unwrap().artist_roles.clear();
        app.local.playback = crate::player::Playback::Paused;
        assert_eq!(draw(&mut app), (1, 0));
        app.backend.shutdown();
    }

    #[test]
    fn now_playing_keeps_credits_and_expand_still_as_lines_wrap() {
        use crate::lyrics::{Line, Lyrics};
        use crate::ui::now_playing::side_panel;

        for width in [crate::theme::SIDE_PANEL_MIN_WIDTH, 428.0] {
            let (ctx, mut app) = accessible_app("preview-height");
            app.locale = crate::i18n::Locale::Russian;
            app.remote.as_mut().unwrap().state.is_playing = false;
            app.settings.queue_width = width;
            app.lyrics_uri = Some(app.now_playing().unwrap().uri);
            let mut baseline: Option<[f32; 2]> = None;
            let long = "A long line of text ".repeat(14);
            for labels in [
                vec!["One", "Two", "Three"],
                vec![long.as_str(), long.as_str()],
                vec!["End"],
            ] {
                app.lyrics = Loadable::Loaded(Some(Lyrics {
                    synced: true,
                    lines: labels
                        .into_iter()
                        .enumerate()
                        .map(|(i, s)| Line {
                            text: s.into(),
                            at_ms: Some(80_000 + i as u32 * 10_000),
                        })
                        .collect(),
                    ..Default::default()
                }));
                let size = egui::vec2(1280.0, 2000.0);
                view_frame_sized(&ctx, &mut app, vec![], side_panel, size);
                let painted = view_frame_sized(&ctx, &mut app, vec![], side_panel, size);
                let expand = sidebar_text(&painted, "Развернуть");
                let credits = sidebar_text(&painted, "Сведения");
                let role = sidebar_text(&painted, "Основной исполнитель");
                assert!(role.right() <= size.x && role.top() > credits.bottom());
                let positions = [expand.top(), credits.top()];
                let expected = *baseline.get_or_insert(positions);
                for (after, before) in positions.into_iter().zip(expected) {
                    assert!(
                        (after - before).abs() <= 1.0,
                        "{width}: {before} -> {after}"
                    );
                }
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn now_playing_preview_only_seeks_current_synced_lines() {
        use crate::lyrics::{Line, Lyrics};
        use crate::model::Action;
        use crate::ui::now_playing::side_panel;

        let (ctx, mut app) = accessible_app("preview-lyrics");
        app.backend.set_offline(true);
        app.remote.as_mut().unwrap().state.is_playing = false;
        app.settings.queue_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        app.locale = crate::i18n::Locale::Russian;
        app.palette = crate::theme::Palette::light();
        crate::theme::apply(&ctx, &app.palette);
        let now = app.playback_snapshot().unwrap();
        app.lyrics_uri = Some(now.uri.clone());
        app.lyrics = Loadable::Loaded(Some(Lyrics {
            synced: true,
            lines: vec![
                Line {
                    text: "Current line".into(),
                    at_ms: Some(80_000),
                },
                Line {
                    text: "Next line".into(),
                    at_ms: Some(90_000),
                },
                Line {
                    text: "Invalid time".into(),
                    at_ms: Some(now.duration_ms + 1),
                },
            ],
            ..Default::default()
        }));
        view_frame(&ctx, &mut app, vec![], side_panel);
        let painted = view_frame(&ctx, &mut app, vec![], side_panel);
        for label in [
            "Текст песни",
            "Развернуть",
            "Сведения",
            "Основной исполнитель",
            "Далее в очереди",
            "Открыть очередь",
        ] {
            assert!(painted.iter().any(|(s, _)| s == label), "missing {label}");
        }
        let click_line = |app: &mut App, label: &str| {
            let point = sidebar_text(&painted, label).center();
            app.actions.clear();
            view_frame(
                &ctx,
                app,
                pointer_click(point, egui::PointerButton::Primary),
                side_panel,
            );
        };
        click_line(&mut app, "Next line");
        assert!(
            matches!(app.actions.as_slice(),
                [Action::SeekTrack { uri, at: 90_000, target }] if uri == &now.uri && target == &app.target()
            ),
            "expected a single seek, got {:?}",
            app.actions
        );
        click_line(&mut app, "Развернуть");
        assert!(matches!(
            app.actions.as_slice(),
            [Action::ToggleLyricsPanel]
        ));
        click_line(&mut app, "Invalid time");
        assert!(matches!(
            app.actions.as_slice(),
            [Action::ToggleLyricsPanel]
        ));
        // A held click must not switch between opening the panel and seeking.
        let point = sidebar_text(&painted, "Next line").center();
        for synced in [false, true] {
            let mut events = pointer_click(point, egui::PointerButton::Primary);
            let release = events.pop().unwrap();
            app.actions.clear();
            view_frame(&ctx, &mut app, events, side_panel);
            app.lyrics.get_mut().unwrap().as_mut().unwrap().synced = synced;
            let updated = view_frame(&ctx, &mut app, vec![release], side_panel);
            assert!(sidebar_text(&updated, "Next line").contains(point));
            assert!(
                app.actions.is_empty(),
                "changed click action: {:?}",
                app.actions
            );
            click_line(&mut app, "Next line");
            if synced {
                assert!(matches!(
                    app.actions.as_slice(),
                    [Action::SeekTrack { at: 90_000, .. }]
                ));
            } else {
                assert!(matches!(
                    app.actions.as_slice(),
                    [Action::ToggleLyricsPanel]
                ));
            }
        }
        app.lyrics_uri = Some("spotify:track:previous".into());
        click_line(&mut app, "Next line");
        assert!(
            !app.actions
                .iter()
                .any(|a| matches!(a, Action::SeekTrack { .. }))
        );
        let hidden = view_frame(&ctx, &mut app, vec![], side_panel);
        assert!(!hidden.iter().any(|(s, _)| s == "Next line"));
        app.backend.shutdown();
    }

    #[test]
    fn translated_player_bar_keeps_control_identity_and_keyboard_actions() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-player-{locale:?}"));
            accessible_frame(&ctx, &mut app, vec![]);
            let english = accessible_frame(&ctx, &mut app, vec![]);
            let controls = [
                ("Shuffle", Role::CheckBox),
                ("Previous", Role::Button),
                ("Pause", Role::Button),
                ("Next", Role::Button),
                ("Repeat", Role::Button),
                ("Playback position (%)", Role::Slider),
                ("Volume (%)", Role::Slider),
                ("Mute", Role::Button),
                ("Connect to a device", Role::Button),
                ("Queue", Role::Button),
                ("Lyrics", Role::Button),
            ];
            let ids: Vec<_> = controls
                .iter()
                .map(|(source, role)| accessible_node(&english, source, *role))
                .collect();
            let pause = accessible_node(&english, "Pause", Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(pause, AccessibleAction::Focus, None)],
            );
            app.locale = locale;
            let translated = accessible_frame(&ctx, &mut app, vec![]);
            assert_eq!(translated.focus, pause, "translation must retain focus");
            // Ask the control itself for its new name: two controls can
            // share one, as German calls both Previous and Back "Zurück",
            // and the first node with a name is not always the one meant.
            for ((source, _), id) in controls.iter().zip(ids) {
                let node = translated
                    .nodes
                    .iter()
                    .find(|(node, _)| *node == id)
                    .map(|(_, node)| node)
                    .unwrap_or_else(|| panic!("translation must retain the {source} control"));
                assert_eq!(
                    node.label(),
                    Some(&*gettext(locale, source)),
                    "translation must rename the {source} control"
                );
                let english_role = english
                    .nodes
                    .iter()
                    .find(|(node, _)| *node == id)
                    .map(|(_, node)| node.role());
                assert_eq!(
                    Some(node.role()),
                    english_role,
                    "translation must keep the {source} control's role"
                );
            }

            // A reported pause uses the same control with its new label.
            // Offline demo requests have no backend acknowledgment, so a
            // requested remote pause would keep the pending spinner visible.
            app.remote.as_mut().unwrap().state.is_playing = false;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert_eq!(
                accessible_node(&tree, &gettext(locale, "Play"), Role::Button),
                pause
            );
            app.remote.as_mut().unwrap().state.is_playing = true;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let volume = accessible_node(&tree, &gettext(locale, "Volume (%)"), Role::Slider);
            let before = app.now_playing().unwrap().volume_percent;
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(volume, AccessibleAction::Focus, None)],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::ArrowRight, egui::Modifiers::NONE)],
            );
            assert_eq!(app.now_playing().unwrap().volume_percent, before + 5);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(pause, AccessibleAction::Focus, None)],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![keyboard(egui::Key::Space, egui::Modifiers::NONE)],
            );
            assert!(!app.believed_playing());
            app.backend.shutdown();
        }
    }

    #[test]
    fn translated_player_bar_labels_follow_control_state_and_empty_playback() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-player-state-{locale:?}"));
            app.locale = locale;
            accessible_frame(&ctx, &mut app, vec![]);
            for (source, next) in [
                ("Repeat", "Repeat one"),
                ("Repeat one", "Repeat off"),
                ("Repeat off", "Repeat"),
                ("Mute", "Unmute"),
                ("Unmute", "Mute"),
            ] {
                let tree = accessible_frame(&ctx, &mut app, vec![]);
                let button = accessible_node(&tree, &gettext(locale, source), Role::Button);
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![accessible_action(button, AccessibleAction::Click, None)],
                );
                let tree = accessible_frame(&ctx, &mut app, vec![]);
                accessible_node(&tree, &gettext(locale, next), Role::Button);
            }
            // A liked song's heart opens a checklist where unchecking Liked
            // Songs and choosing Done unlikes it; the heart then likes it at
            // once (#792).
            let click = |ctx: &egui::Context, app: &mut App, label: &'static str| {
                let tree = accessible_frame(ctx, app, vec![]);
                let button = accessible_node(&tree, &gettext(locale, label), Role::Button);
                accessible_frame(
                    ctx,
                    app,
                    vec![accessible_action(button, AccessibleAction::Click, None)],
                );
                // A menu's first frame only measures it.
                accessible_frame(ctx, app, vec![]);
            };
            let now = app.now_playing().unwrap().uri;
            assert_eq!(app.is_saved(&now), Some(true));
            click(&ctx, &mut app, "Add to playlist");
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(&tree, &gettext(locale, "Filter playlists"), Role::TextInput);
            assert_eq!(app.is_saved(&now), Some(true), "opening it keeps the like");
            let liked = accessible_node(&tree, &gettext(locale, "Liked Songs"), Role::CheckBox);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(liked, AccessibleAction::Click, None)],
            );
            assert_eq!(app.is_saved(&now), Some(true), "a check waits for Done");
            click(&ctx, &mut app, "Done");
            assert_eq!(app.is_saved(&now), Some(false));
            click(&ctx, &mut app, "Save to Liked Songs");
            assert_eq!(app.is_saved(&now), Some(true));
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(
                !tree.nodes.iter().any(|(_, node)| {
                    node.label() == Some(gettext(locale, "Filter playlists").as_ref())
                }),
                "liking a song does not open the menu"
            );

            app.remote = None;
            assert!(app.now_playing().is_none());
            let render = |app: &mut App, ui: &mut egui::Ui| crate::ui::player_bar::show(app, ui);
            view_frame(&ctx, &mut app, vec![], render);
            let painted = view_frame(&ctx, &mut app, vec![], render);
            for source in ["Nothing playing", "Pick a song, album, or playlist"] {
                assert!(
                    painted
                        .iter()
                        .any(|(text, _)| text == &gettext(locale, source)),
                    "missing translated empty playback label: {source}"
                );
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn translated_queue_controls_preserve_manual_and_context_rows() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-queue-{locale:?}"));
            app.locale = locale;
            app.show_queue_panel = true;
            app.local_ready = true;
            app.local.track = Some(crate::player::LocalTrack {
                uri: app.now_playing().unwrap().uri,
                ..Default::default()
            });
            app.local.playback = crate::player::Playback::Paused;
            let rows = app.queue.get().unwrap().queue.clone();
            app.manual_queue = rows[..2]
                .iter()
                .map(|item| item.uri().to_string())
                .collect();
            let saved_uris = app.queue_playlist_uris();
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let save = accessible_node(&tree, &gettext(locale, "Save as a playlist"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(save, AccessibleAction::Click, None)],
            );
            let Some(Dialog::CreatePlaylist {
                name,
                public,
                add_uris,
            }) = &app.dialog
            else {
                panic!("saving the translated queue must open the existing playlist dialog");
            };
            assert_eq!(name, &app.queue_playlist_name());
            assert!(!public);
            assert_eq!(add_uris.as_ref(), &saved_uris);
            app.dialog = None;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let clear = accessible_node(&tree, &gettext(locale, "Clear queue"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(clear, AccessibleAction::Click, None)],
            );
            assert!(app.manual_queue.is_empty());
            assert_eq!(app.queue.get().unwrap().queue, rows[2..]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            // The queue panel's tab, on the right: in Chinese the library's
            // Recently played sort shares its label.
            let recent = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some(&*gettext(locale, "Recent"))
                        && node.role() == Role::Button
                        && node.bounds().is_some_and(|bounds| bounds.x0 > 640.0)
                })
                .unwrap_or_else(|| panic!("missing the queue's Recent tab in {locale:?}"))
                .0;
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(recent, AccessibleAction::Click, None)],
            );
            assert_eq!(app.queue_tab, QueueTab::Recents);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let close = accessible_node(&tree, &gettext(locale, "Close"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(close, AccessibleAction::Click, None)],
            );
            assert!(!app.show_queue_panel);
            app.backend.shutdown();
        }
    }

    #[test]
    fn translated_lyrics_controls_keep_follow_retry_and_fullscreen_actions() {
        use crate::i18n::{Locale, gettext, pgettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as AccessibleAction, Role};

        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-lyrics-{locale:?}"));
            app.locale = locale;
            app.show_lyrics_panel = true;
            app.lyrics_uri = app.now_playing().map(|now| now.uri);
            app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
            app.lyrics_following = false;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let follow =
                accessible_node(&tree, &pgettext(locale, "lyrics", "Follow"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(follow, AccessibleAction::Click, None)],
            );
            assert!(app.lyrics_following);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let expand =
                accessible_node(&tree, &gettext(locale, "Full screen lyrics"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(expand, AccessibleAction::Click, None)],
            );
            assert!(app.lyrics_fullscreen.is_some());
            app.lyrics_following = false;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let follow =
                accessible_node(&tree, &pgettext(locale, "lyrics", "Follow"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(follow, AccessibleAction::Click, None)],
            );
            assert!(app.lyrics_following);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let leave = accessible_node(
                &tree,
                &gettext(locale, "Leave full screen (Esc)"),
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(leave, AccessibleAction::Click, None)],
            );
            assert!(app.lyrics_fullscreen.is_none());
            for fullscreen in [false, true] {
                app.lyrics_fullscreen = fullscreen.then_some(false);
                app.lyrics = Loadable::Failed("fixture failure".into());
                let tree = accessible_frame(&ctx, &mut app, vec![]);
                let retry = accessible_node(&tree, &gettext(locale, "Try again"), Role::Button);
                accessible_frame(
                    &ctx,
                    &mut app,
                    vec![accessible_action(retry, AccessibleAction::Click, None)],
                );
                // Offline retries finish without contacting a lyrics provider.
                assert!(matches!(app.lyrics, Loadable::Loaded(None)));
            }
            app.lyrics_fullscreen = None;
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let close = accessible_node(&tree, &gettext(locale, "Close"), Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(close, AccessibleAction::Click, None)],
            );
            assert!(!app.show_lyrics_panel);
            app.backend.shutdown();
        }
    }

    #[test]
    fn translated_panel_states_keep_original_lyrics_and_failure_details() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        for &locale in Locale::value_variants() {
            let (ctx, mut app) = accessible_app(&format!("translated-panel-states-{locale:?}"));
            app.locale = locale;
            app.show_lyrics_panel = true;
            app.lyrics_uri = app.now_playing().map(|now| now.uri);
            for fullscreen in [false, true] {
                app.lyrics_fullscreen = fullscreen.then_some(false);
                let view = |app: &mut App, ui: &mut egui::Ui| app.frame_ui(ui);
                let mut instrumental = sample_lyrics();
                instrumental.instrumental = true;
                for (state, messages) in [
                    (
                        Loadable::Loading,
                        vec![gettext(locale, "Loading…").into_owned()],
                    ),
                    (
                        Loadable::Failed("fixture {count} 42".into()),
                        vec![
                            gettext(locale, "Couldn't fetch the lyrics: {error}")
                                .replace("{error}", "fixture {count} 42"),
                        ],
                    ),
                    (
                        Loadable::Loaded(None),
                        vec![
                            gettext(locale, "No lyrics").into_owned(),
                            gettext(locale, "No lyrics found for this track.").into_owned(),
                        ],
                    ),
                    (
                        Loadable::Loaded(Some(instrumental)),
                        vec![
                            gettext(locale, "Instrumental").into_owned(),
                            gettext(locale, "No timed lyrics for this track.").into_owned(),
                        ],
                    ),
                    (
                        Loadable::Loaded(Some(sample_lyrics())),
                        vec![sample_lyrics().lines[0].text.clone()],
                    ),
                ] {
                    app.lyrics = state;
                    app.lyrics_following = false;
                    view_frame(&ctx, &mut app, vec![], view);
                    let painted = view_frame(&ctx, &mut app, vec![], view);
                    for message in messages {
                        assert!(
                            painted.iter().any(|(text, _)| text == &message),
                            "{locale:?}: missing {message}"
                        );
                    }
                }
            }
            for (state, messages) in [
                (
                    Loadable::Loading,
                    vec![gettext(locale, "Loading…").into_owned()],
                ),
                (
                    Loadable::Failed("fixture {count} 42".into()),
                    vec![
                        "fixture {count} 42".into(),
                        gettext(locale, "Retry").into_owned(),
                    ],
                ),
                (
                    Loadable::Loaded(Queue::default()),
                    vec![
                        gettext(locale, "Nothing queued").into_owned(),
                        gettext(locale, "Queued songs appear here.").into_owned(),
                    ],
                ),
            ] {
                app.queue = state;
                view_frame(&ctx, &mut app, vec![], crate::ui::queue::page);
                let painted = view_frame(&ctx, &mut app, vec![], crate::ui::queue::page);
                for message in messages {
                    assert!(
                        painted.iter().any(|(text, _)| text == &message),
                        "{locale:?}: missing {message}"
                    );
                }
            }
            app.queue_tab = QueueTab::Recents;
            app.recents.items.clear();
            app.recents_view = std::sync::Arc::from([]);
            app.recents.loaded_once = true;
            app.recents.complete = true;
            for (loading, error, sources) in [
                (
                    false,
                    None,
                    vec!["No recent plays", "Played songs appear here."],
                ),
                (true, None, vec!["Loading…"]),
                (false, Some("fixture failure".into()), vec!["Retry"]),
            ] {
                app.recents.loading = loading;
                app.recents.error = error;
                view_frame(&ctx, &mut app, vec![], crate::ui::queue::side_panel);
                let painted = view_frame(&ctx, &mut app, vec![], crate::ui::queue::side_panel);
                for source in sources {
                    assert!(
                        painted
                            .iter()
                            .any(|(text, _)| text == &gettext(locale, source))
                    );
                }
                if app.recents.error.is_some() {
                    let retry = painted
                        .iter()
                        .find(|(text, _)| text == &gettext(locale, "Retry"))
                        .unwrap()
                        .1
                        .center();
                    app.actions.clear();
                    view_frame(
                        &ctx,
                        &mut app,
                        pointer_click(retry, egui::PointerButton::Primary),
                        crate::ui::queue::side_panel,
                    );
                    assert!(
                        app.actions
                            .iter()
                            .any(|action| matches!(action, crate::model::Action::ReloadRecents))
                    );
                }
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn library_sort_menu_preserves_saved_order_and_keyboard_activation() {
        use crate::settings::{LibraryShelf, LibrarySort};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-sort");
        app.settings.sidebar_order =
            vec!["spotify:playlist:pl4".into(), "spotify:playlist:pl1".into()];
        let saved = app.settings.sidebar_order.clone();
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let sort = accessible_node(&tree, "Local custom order", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(sort, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Recently added"))
        );
        let name = accessible_node(&tree, "Name", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(name, AccessibleAction::Focus, None)],
        );
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert_eq!(
            app.settings.library_sort.get(&LibraryShelf::Playlists),
            Some(&LibrarySort::Name)
        );
        assert_eq!(app.settings.sidebar_order, saved);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let sort = accessible_node(&tree, "Name", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(sort, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let local = accessible_node(&tree, "Local custom order", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(local, AccessibleAction::Click, None)],
        );
        assert_eq!(
            app.settings.library_sort.get(&LibraryShelf::Playlists),
            Some(&LibrarySort::Local)
        );
        assert_eq!(app.settings.sidebar_order, saved);
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&app.settings).unwrap()).unwrap();
        assert_eq!(restored.library_sort, app.settings.library_sort);
        assert_eq!(restored.sidebar_order, saved);
        app.backend.shutdown();
    }

    /// Home's podcast shelf uses the ordinary cards, leaves out audiobooks
    /// and shows no longer saved, and is not drawn at all when empty.
    #[test]
    fn the_home_podcast_shelf_shows_saved_podcasts_only() {
        let (ctx, mut app) = accessible_app("home-podcasts");
        let view = crate::ui::home::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let has = |painted: &[(String, egui::Rect)], wanted: &str| {
            painted.iter().any(|(text, _)| text == wanted)
        };
        assert!(has(&painted, "Your podcasts"));
        assert!(has(&painted, "20 min left • Rework"));
        assert!(has(&painted, "New • Song Exploder"));

        let rework = app.home.podcasts[0].0.uri.clone();
        app.audiobook_shows.insert(rework);
        let exploder = app.home.podcasts[1].0.uri.clone();
        app.saved.insert(exploder, false);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!has(&painted, "20 min left • Rework"));
        assert!(!has(&painted, "New • Song Exploder"));
        assert!(has(&painted, "43 min left • Darknet Diaries"));

        app.home.podcasts.clear();
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!has(&painted, "Your podcasts"));
        assert!(has(&painted, "Your top artists"));
        app.backend.shutdown();
    }

    #[test]
    fn home_podcasts_work_without_recent_episodes_or_subscriptions() {
        let (ctx, mut app) = accessible_app("podcast-tab");
        app.home.podcasts.clear();
        let draw = |app: &mut App, events| view_frame(&ctx, app, events, crate::ui::home::show);
        let click = |app: &mut App, label: &str| {
            let frame = draw(app, vec![]);
            let pos = frame
                .iter()
                .find(|(text, _)| text == label)
                .unwrap_or_else(|| panic!("missing {label}"))
                .1
                .center();
            draw(app, pointer_click(pos, egui::PointerButton::Primary));
        };
        draw(&mut app, vec![]);
        click(&mut app, "Podcasts");
        let shows = draw(&mut app, vec![]);
        assert!(shows.iter().any(|(text, _)| text == "Rework"));
        click(&mut app, "Rework");
        assert!(
            app.actions
                .iter()
                .any(|a| matches!(a, Action::Open(Page::Show(id)) if id == "sh0"))
        );
        app.actions.clear();
        app.library.shows.items.clear();
        let empty = draw(&mut app, vec![]);
        assert!(empty.iter().any(|(text, _)| text == "No podcasts yet"));
        click(&mut app, "Episodes");
        assert!(
            app.actions
                .iter()
                .any(|a| matches!(a, Action::Open(Page::Episodes)))
        );
        app.actions.clear();
        click(&mut app, "Search");
        assert!(matches!(
            app.actions.as_slice(),
            [
                Action::SetSearchFilter(crate::model::SearchFilter::Podcasts),
                Action::FocusSearch
            ]
        ));
        app.backend.shutdown();
    }

    /// The Home card's Play continues from the place that card shows, even
    /// when another loaded copy of the episode, here in saved episodes,
    /// still holds an older place.
    #[test]
    fn a_home_podcast_card_resumes_from_the_place_it_shows() {
        let (ctx, mut app) = accessible_app("home-podcast-resume");
        let card = app.home.podcasts[0].1[0].clone();
        assert_eq!(card.resume_ms(), Some(1_200_000));
        let mut stale = card.clone();
        stale.resume_point = Some(ResumePoint {
            fully_played: false,
            resume_position_ms: 600_000,
        });
        app.library.episodes.items.push(SavedEpisode {
            episode: stale,
            ..SavedEpisode::default()
        });
        let frame = |ctx: &egui::Context, app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::home::show(app, ui),
            );
            output.textures_delta.clear();
            output
        };
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::home::show);
        let left = painted
            .iter()
            .find(|(text, _)| text == "20 min left • Rework")
            .map(|(_, rect)| rect.center())
            .expect("the started episode's card");
        frame(&ctx, &mut app, vec![egui::Event::PointerMoved(left)]);
        let tree = frame(&ctx, &mut app, vec![egui::Event::PointerMoved(left)])
            .platform_output
            .accesskit_update
            .unwrap();
        let play = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("Play"))
            .filter_map(|(_, node)| node.bounds())
            .map(|bounds| {
                egui::pos2(
                    ((bounds.x0 + bounds.x1) / 2.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                )
            })
            // The hovered card's button sits on its cover, just above the text.
            .filter(|center| center.y < left.y && left.distance(*center) < 250.0)
            .min_by(|a, b| left.distance(*a).total_cmp(&left.distance(*b)))
            .expect("the card's Play button on hover");
        app.actions.clear();
        frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(play),
                egui::Event::PointerButton {
                    pos: play,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: play,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        assert!(
            app.actions.iter().any(|action| matches!(
                action,
                Action::PlayEpisode { uri, resume_ms: Some(1_200_000) } if *uri == card.uri
            )),
            "{:?}",
            app.actions
        );
        app.backend.shutdown();
    }

    /// Spotify lists audiobooks among saved shows, but librespot can't play
    /// them, so the Podcasts shelf leaves out any show marked as one.
    #[test]
    fn the_podcasts_shelf_leaves_out_audiobooks() {
        let (ctx, mut app) = accessible_app("library-podcasts-audiobooks");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let chip = painted
            .iter()
            .find(|(text, _)| text == "Podcasts")
            .unwrap()
            .1
            .center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(chip, egui::PointerButton::Primary),
            view,
        );
        let shows: Vec<(String, String)> = app
            .library
            .shows
            .items
            .iter()
            .map(|saved| (saved.show.uri.clone(), saved.show.name.clone()))
            .collect();
        assert!(shows.len() >= 2, "the demo library saves several shows");
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(painted.iter().any(|(text, _)| *text == shows[0].1));

        app.audiobook_shows.insert(shows[0].0.clone());
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!painted.iter().any(|(text, _)| *text == shows[0].1));
        assert!(painted.iter().any(|(text, _)| *text == shows[1].1));

        let grid =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::library::show(app, ui, Page::Podcasts);
        let painted = view_frame(&ctx, &mut app, vec![], grid);
        assert!(!painted.iter().any(|(text, _)| *text == shows[0].1));
        assert!(painted.iter().any(|(text, _)| *text == shows[1].1));
        app.audiobook_shows
            .extend(shows.iter().map(|(uri, _)| uri.clone()));
        app.library.shows.next_offset = Some(shows.len() as u32);
        app.actions.clear();
        let painted = view_frame(&ctx, &mut app, vec![], grid);
        assert!(!painted.iter().any(|(text, _)| text == "No podcasts yet"));
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::LoadMore(Page::Podcasts)))
        );
        app.library.shows.next_offset = None;
        let painted = view_frame(&ctx, &mut app, vec![], grid);
        assert!(painted.iter().any(|(text, _)| text == "No podcasts yet"));
        app.backend.shutdown();
    }

    #[test]
    fn short_library_scroll_reaches_playlists_and_queue_tracks_at_maximum_zoom() {
        for locale in [crate::i18n::Locale::Russian, crate::i18n::Locale::English] {
            for queue in [true, false] {
                let (ctx, mut app) = accessible_app(if queue {
                    "short-queue"
                } else {
                    "short-library"
                });
                app.backend.set_offline(true);
                app.locale = locale;
                app.show_queue_panel = queue;
                app.compact_library = !queue;
                if !queue {
                    app.settings.sidebar_grid = false;
                    let mut item = playlist(1);
                    item.name = "Reachable playlist".into();
                    app.settings.pinned_contexts = vec![item.uri.clone()];
                    app.library.playlists = Loadable::Loaded(vec![item]);
                }
                let mut reached = false;
                for step in 0..55 {
                    let mut out = ctx.run_ui(
                        egui::RawInput {
                            time: Some(step as f64 / 60.0),
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(304.0, 208.0),
                            )),
                            events: vec![
                                egui::Event::PointerMoved(egui::pos2(150.0, 82.0)),
                                egui::Event::MouseWheel {
                                    unit: egui::MouseWheelUnit::Point,
                                    delta: egui::vec2(0.0, -10.0),
                                    modifiers: egui::Modifiers::NONE,
                                    phase: egui::TouchPhase::Move,
                                    source: egui::MouseWheelSource::Unknown,
                                },
                            ],
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    out.textures_delta.clear();
                    let tree = out.platform_output.accesskit_update.unwrap();
                    if tree.nodes.iter().any(|(_, n)| {
                        n.label().is_some_and(|label| {
                            if queue {
                                label.contains("Otomo")
                            } else {
                                label == "Reachable playlist"
                            }
                        }) && n.bounds().is_some_and(|b| (b.y0..b.y1).contains(&82.0))
                    }) {
                        reached = true;
                        break;
                    }
                }
                assert!(
                    reached,
                    "cannot reach a row at 304x208 (queue={queue}) in {}",
                    locale.tag()
                );
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn library_rail_keeps_focus_and_restores_its_width_on_keyboard_toggle() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-rail-toggle");
        app.settings.sidebar_width = 360.0;
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let toggle = accessible_node(&tree, "Collapse Your Library", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(toggle, AccessibleAction::Focus, None)],
        );
        assert!(
            ctx.read_response(egui::Id::unique("library-rail-toggle"))
                .unwrap()
                .has_focus()
        );
        let press = |key| keyboard(key, egui::Modifiers::NONE);
        let release = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        use egui::Key::{Enter, Space};
        accessible_frame(&ctx, &mut app, vec![press(Enter)]);
        assert!(app.library_rail);
        accessible_frame(&ctx, &mut app, vec![press(Enter)]);
        assert!(app.library_rail, "held Enter reopened the library");
        let tree = accessible_frame(&ctx, &mut app, vec![release(Enter)]);
        assert_eq!(
            accessible_node(&tree, "Expand Your Library", Role::Button),
            toggle
        );
        assert!(
            ctx.read_response(egui::Id::unique("library-rail-toggle"))
                .unwrap()
                .has_focus()
        );
        accessible_frame(&ctx, &mut app, vec![press(Enter)]);
        assert!(!app.library_rail);
        accessible_frame(&ctx, &mut app, vec![release(Enter)]);
        assert_eq!(app.settings.sidebar_width, 360.0);
        assert!(app.believed_playing());
        for _ in 0..2 {
            accessible_frame(&ctx, &mut app, vec![press(Space)]);
            assert!(!app.library_rail, "Space belongs to the player");
            assert!(!app.believed_playing(), "held Space must pause only once");
        }
        accessible_frame(
            &ctx,
            &mut app,
            vec![
                release(Space),
                accessible_action(toggle, AccessibleAction::Click, None),
            ],
        );
        assert!(app.library_rail);
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_toggle_is_accessible_and_persistent() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-grid-toggle");
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let grid = accessible_node(&tree, "Show as grid", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(grid, AccessibleAction::Click, None)],
        );
        assert!(app.settings.sidebar_grid);

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let list = accessible_node(&tree, "Show as list", Role::Button);
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.role() == Role::Button && node.label() == Some("Discover Weekly")
        }));
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(list, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.sidebar_grid);
        app.backend.shutdown();
    }

    #[test]
    fn library_folder_accessibility_labels_follow_the_locale() {
        use crate::i18n::Locale;
        use crate::player::RootlistEntry::{FolderEnd, FolderStart};
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("library-folder-labels");
        app.locale = Locale::German;
        app.settings.sidebar_grid = true;
        app.rootlist = vec![
            FolderStart {
                id: "focus".into(),
                name: "Focus".into(),
            },
            FolderEnd,
            FolderStart {
                id: "weekend".into(),
                name: "Weekend".into(),
            },
            FolderEnd,
        ];
        app.collapsed_folders = vec!["weekend".into()];

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Focus, Ordner, ausgeklappt", Role::Button);
        accessible_node(&tree, "Weekend, Ordner, eingeklappt", Role::Button);
        app.backend.shutdown();
    }

    #[test]
    fn library_context_menu_labels_follow_the_locale() {
        use crate::i18n::{Locale, gettext};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-menu-locale");
        app.locale = Locale::German;
        app.settings.liked_songs_pinned = false;
        let row = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node.label() == Some(label)
                        && node.bounds().is_some_and(|bounds| bounds.x0 < 250.0)
                })
                .unwrap_or_else(|| panic!("missing sidebar row {label}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let liked = row(&tree, &gettext(Locale::German, "Liked Songs")).center();
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(liked, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, &gettext(Locale::German, "Play"), Role::Button);
        let pin = accessible_node(&tree, &gettext(Locale::German, "Pin to top"), Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(pin, AccessibleAction::Click, None)],
        );

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let liked = row(&tree, &gettext(Locale::German, "Liked Songs")).center();
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(liked, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, &gettext(Locale::German, "Unpin"), Role::Button);
        app.backend.shutdown();
    }

    #[test]
    fn the_liked_songs_menu_is_as_narrow_as_the_other_menus() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("liked-menu-width");
        let button = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let bounds = tree
                .nodes
                .iter()
                // The sidebar's row is a button; the menu's rows are
                // fastframe-ui menu items.
                .find(|(_, node)| {
                    matches!(node.role(), Role::Button | Role::MenuItem)
                        && node.label() == Some(label)
                })
                .unwrap_or_else(|| panic!("missing button {label}"))
                .1
                .bounds()
                .unwrap();
            (
                bounds.x0 as f32,
                bounds.x1 as f32,
                bounds.y0 as f32,
                bounds.y1 as f32,
            )
        };

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let (x0, x1, y0, y1) = button(&tree, "Liked Songs");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(
                egui::pos2((x0 + x1) / 2.0, (y0 + y1) / 2.0),
                egui::PointerButton::Secondary,
            ),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // A menu item spans its menu, so its width is the menu's.
        let (x0, x1, _, _) = button(&tree, "Play");
        assert!(x1 - x0 <= 300.0, "the menu is {} points wide", x1 - x0);
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_ignores_song_and_card_drops_behind_expanded_art() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("library-grid-art-drops");
        app.settings.sidebar_grid = true;
        app.settings.art_expanded = true;
        assert!(app.now_playing().unwrap().art_url.is_some());
        let frame = |ctx: &egui::Context, app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::sidebar::show(app, ui),
            );
            output.textures_delta.clear();
            output
                .platform_output
                .accesskit_update
                .expect("sidebar tree")
        };
        let tree = frame(&ctx, &mut app, vec![]);
        let art = ctx
            .read_response(egui::Id::unique("sidebar-art"))
            .expect("expanded artwork")
            .rect;
        let playlists = app.library.playlists.get().expect("demo playlists");
        // Pick an editable card actually covered by the artwork, regardless
        // of platform font metrics and title-bar height.
        let pos = tree
            .nodes
            .iter()
            .find_map(|(_, node)| {
                let label = node.label()?;
                if node.role() != Role::Button
                    || !playlists
                        .iter()
                        .any(|playlist| playlist.name == label && app.can_edit_playlist(playlist))
                {
                    return None;
                }
                let bounds = node.bounds()?;
                let card = egui::Rect::from_min_max(
                    egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                    egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                );
                let overlap = card.intersect(art);
                (overlap.width() > 16.0 && overlap.height() > 16.0).then(|| overlap.center())
            })
            .expect("an editable card behind the artwork");
        // A visible card, for the control drop that must still land.
        let visible = tree
            .nodes
            .iter()
            .find_map(|(_, node)| {
                let bounds = (node.role() == Role::Button && node.label() == Some("Liked Songs"))
                    .then(|| node.bounds())
                    .flatten()?;
                Some(egui::pos2(bounds.x0 as f32 + 24.0, bounds.y0 as f32 + 24.0))
            })
            .expect("Liked Songs card");
        assert!(!art.contains(visible));
        let release = |app: &mut App, pos| {
            frame(&ctx, app, vec![egui::Event::PointerMoved(pos)]);
            frame(
                &ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        };
        app.actions.clear();
        let song = PlayableItem::from(Track {
            uri: "spotify:track:art-drop".into(),
            name: "Art drop".into(),
            ..Default::default()
        });
        egui::DragAndDrop::set_payload(
            &ctx,
            DragTrack {
                title: "Art drop".into(),
                image: None,
                items: vec![song],
                from: None,
                source_playlist: None,
            },
        );
        release(&mut app, pos);
        assert!(!app.actions.iter().any(|action| matches!(
            action,
            Action::AddToPlaylist { .. } | Action::SetSavedMany { .. }
        )));
        egui::DragAndDrop::clear_payload(&ctx);

        let drag_card = || {
            egui::DragAndDrop::set_payload(
                &ctx,
                DragEntry {
                    uri: "spotify:playlist:pl1".into(),
                    title: "Late night focus".into(),
                    image: None,
                },
            );
        };
        let rearranged = |app: &App| {
            app.actions
                .iter()
                .any(|action| matches!(action, Action::ArrangeLibrary { .. }))
        };
        drag_card();
        release(&mut app, pos);
        assert!(!rearranged(&app), "a card dropped on the artwork moved");
        egui::DragAndDrop::clear_payload(&ctx);

        drag_card();
        release(&mut app, visible);
        assert!(rearranged(&app), "a card dropped on a visible card stayed");
        egui::DragAndDrop::clear_payload(&ctx);
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_highlights_a_song_drop_target_during_drag() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("library-grid-drop-highlight");
        app.settings.sidebar_grid = true;
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // Home also has a Liked Songs button. AccessKit node order is
        // unrelated to layout, so target the card in the leftmost column.
        let liked = tree
            .nodes
            .iter()
            .filter_map(|(_, node)| {
                (node.role() == Role::Button && node.label() == Some("Liked Songs"))
                    .then(|| node.bounds())
                    .flatten()
            })
            .min_by(|a, b| a.x0.total_cmp(&b.x0))
            .expect("Liked Songs in the library");
        let pos = egui::pos2(liked.x0 as f32 + 24.0, liked.y0 as f32 + 24.0);
        egui::DragAndDrop::set_payload(
            &ctx,
            DragTrack {
                title: "Art drop".into(),
                image: None,
                items: vec![PlayableItem::from(Track {
                    uri: "spotify:track:highlight".into(),
                    ..Default::default()
                })],
                from: None,
                source_playlist: None,
            },
        );
        let run = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            output
        };
        // Hold the button down away from the card, as a real drag does:
        // egui then stops reporting other widgets as hovered, so the
        // outline has to follow the pointer instead.
        let start = egui::pos2(900.0, 400.0);
        run(
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        run(&mut app, vec![egui::Event::PointerMoved(pos)]);
        let output = run(&mut app, vec![egui::Event::PointerMoved(pos)]);
        assert!(ctx.input(|input| input.pointer.primary_down()));
        assert!(
            output.shapes.iter().any(|clipped| matches!(&clipped.shape,
                egui::epaint::Shape::Rect(rect)
                    if rect.stroke.width == 2.0
                        && rect.stroke.color == app.palette.accent
                        && rect.rect.contains(pos)
            )),
            "no accent outline on the drop target"
        );
        egui::DragAndDrop::clear_payload(&ctx);
        app.backend.shutdown();
    }

    #[test]
    fn library_grid_cards_navigate_and_their_corner_buttons_play() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("library-grid-card-actions");
        app.settings.sidebar_grid = true;
        app.open(Page::Search);

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let card = accessible_node(&tree, "Sunday morning", Role::Button);
        let previous_context = app.playing_context_uri();
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(card, AccessibleAction::Click, None)],
        );
        assert_eq!(app.page(), &Page::Playlist("pl2".into()));
        assert_eq!(app.playing_context_uri(), previous_context);

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let play = accessible_node(&tree, "Play Sunday morning", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(play, AccessibleAction::Click, None)],
        );
        assert_eq!(
            app.playing_context_uri().as_deref(),
            Some("spotify:playlist:pl2")
        );
        assert_eq!(app.page(), &Page::Playlist("pl2".into()));
        app.backend.shutdown();
    }

    #[test]
    fn double_clicking_a_library_grid_card_only_navigates() {
        let (ctx, mut app) = accessible_app("library-grid-double-click");
        app.settings.sidebar_grid = true;
        app.open(Page::Search);
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let card = sidebar_text(&painted, "Sunday morning").center();
        app.actions.clear();

        let [first, second] = double_click(card);
        view_frame(&ctx, &mut app, first, view);
        view_frame(&ctx, &mut app, second, view);

        assert!(played_contexts(&app).is_empty());
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::Open(Page::Playlist(id)) if id == "pl2"))
        );
        app.backend.shutdown();
    }

    #[test]
    fn library_sorts_finish_paging_without_retrying_failed_pages() {
        use crate::settings::{LibraryShelf, LibrarySort};
        for (shelf, label, page) in [
            (LibraryShelf::Albums, "Albums", Page::Albums),
            (LibraryShelf::Artists, "Artists", Page::Artists),
            (LibraryShelf::Podcasts, "Podcasts", Page::Podcasts),
        ] {
            let (ctx, mut app) = accessible_app(&format!("library-sort-paging-{shelf:?}"));
            let view = crate::ui::sidebar::show;
            app.settings.library_sort.insert(shelf, LibrarySort::Name);
            app.library.albums.next_offset = Some(50);
            app.library.artists.complete = false;
            app.library.artists.after = Some("next".into());
            app.library.shows.next_offset = Some(50);
            view_frame(&ctx, &mut app, vec![], view);
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let position = painted
                .iter()
                .find(|(text, _)| text == label)
                .unwrap()
                .1
                .center();
            view_frame(
                &ctx,
                &mut app,
                pointer_click(position, egui::PointerButton::Primary),
                view,
            );
            app.actions.clear();
            view_frame(&ctx, &mut app, vec![], view);
            assert!(
                app.actions
                    .iter()
                    .any(|action| matches!(action, Action::LoadMore(found) if *found == page))
            );
            app.actions.clear();
            app.library.albums.error = Some("Try again later".into());
            app.library.artists.error = Some("Try again later".into());
            app.library.shows.error = Some("Try again later".into());
            for _ in 0..3 {
                view_frame(&ctx, &mut app, vec![], view);
                assert!(
                    !app.actions
                        .iter()
                        .any(|action| matches!(action, Action::LoadMore(found) if *found == page)),
                    "failed pages must not retry every frame"
                );
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn slow_banner_closes_or_opens_personal_app_setup() {
        use egui::accesskit::{Action as AccessibleAction, Role};

        for setup in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("slow-banner-{setup}"));
            app.slow_banner = true;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let button = accessible_node(
                &tree,
                if setup {
                    "Register Spotirust"
                } else {
                    "Close banner"
                },
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(button, AccessibleAction::Click, None)],
            );
            assert!(!app.slow_banner);
            assert!(app.dialog.is_none());
            if setup {
                assert_eq!(app.page(), &Page::Settings);
                assert_eq!(app.settings.slow_app_banner.dismissals, 0);
            } else {
                assert_eq!(app.settings.slow_app_banner.dismissals, 1);
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn audio_key_banner_opens_the_device_picker_or_closes() {
        use egui::accesskit::{Action as AccessibleAction, Role};

        for other_device in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("audio-key-banner-{other_device}"));
            app.audio_key_banner = true;
            app.slow_banner = true;
            app.show_devices = false;
            let title = "Spotify won't let this computer play this song right now.";
            let shows = |tree: &egui::accesskit::TreeUpdate, text: &str| {
                tree.nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some(text) || node.value() == Some(text))
            };
            app.dialog = Some(Dialog::Shortcuts);
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(!shows(&tree, title), "not over a dialog");
            app.dialog = None;
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert!(shows(&tree, title));
            assert!(
                !shows(&tree, "Spotify is being slow on the shared sign-in."),
                "one banner at a time, the audio key's first"
            );
            let button = accessible_node(
                &tree,
                if other_device {
                    "Play on another device"
                } else {
                    "Close banner"
                },
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(button, AccessibleAction::Click, None)],
            );
            if other_device {
                assert!(app.show_devices, "the device picker opens");
                assert!(app.audio_key_banner, "until a device is chosen");
            } else {
                assert!(!app.audio_key_banner);
                assert!(app.slow_banner, "the slow banner's turn comes next");
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn personal_app_intro_can_be_dismissed_or_open_setup_with_keyboard_focus() {
        use egui::accesskit::{Action as AccessibleAction, Role};

        for setup in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("personal-app-intro-{setup}"));
            app.dialog = Some(Dialog::PersonalAppIntro);
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let button = accessible_node(
                &tree,
                if setup {
                    "Register Spotirust"
                } else {
                    "Not now"
                },
                Role::Button,
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(button, AccessibleAction::Click, None)],
            );
            assert!(app.dialog.is_none());
            assert!(app.settings.personal_app_intro_seen);
            if setup {
                assert_eq!(app.page(), &Page::Settings);
                accessible_frame(&ctx, &mut app, vec![]);
                assert!(
                    ctx.memory(
                        |memory| memory.has_focus(egui::Id::unique("personal-web-client-id"))
                    )
                );
            }
            app.backend.shutdown();
        }
        let (ctx, mut app) = accessible_app("personal-app-intro-escape");
        app.dialog = Some(Dialog::PersonalAppIntro);
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(app.dialog.is_none());
        assert!(app.settings.personal_app_intro_seen);
        app.backend.shutdown();
    }

    fn settings_filter(ctx: &egui::Context) -> String {
        ctx.data_mut(|data| {
            data.get_temp::<String>(egui::Id::unique("settings-filter"))
                .unwrap_or_default()
        })
    }

    #[test]
    fn update_window_keeps_downloads_running_and_waits_for_restart() {
        use crate::updates::{DownloadState, Installation, Kind, Prepared};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("update-window");
        app.update = Some(crate::updates::Release {
            version: "9.9.9".into(),
            url: "https://example.invalid/release".into(),
            published_at: None,
        });
        let installation = Installation {
            executable: std::path::PathBuf::from("/test/spotifast"),
            kind: Kind::Portable,
        };
        app.update_support = Some(Ok(installation.clone()));
        assert!(!app.show_update);
        app.actions.push(Action::ShowUpdate);
        accessible_frame(&ctx, &mut app, vec![]);
        // The window's first frame only measures it, and egui keeps
        // widgets it has not shown out of the screen-reader tree.
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let download = accessible_node(&tree, "Download update", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(download, AccessibleAction::Click, None)],
        );
        assert!(matches!(
            app.update_download,
            DownloadState::Downloading { .. }
        ));
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let close = accessible_node(&tree, "Close update", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(close, AccessibleAction::Click, None)],
        );
        assert!(!app.show_update);
        assert!(matches!(
            app.update_download,
            DownloadState::Downloading { .. }
        ));
        app.update_download =
            DownloadState::Ready(Box::new(Prepared::sample(installation, "9.9.9")));
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(!app.show_update);
        assert!(matches!(app.update_download, DownloadState::Ready(_)));
        app.actions.push(Action::ShowUpdate);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let restart = accessible_node(&tree, "Restart to update", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(restart, AccessibleAction::Click, None)],
        );
        assert!(matches!(app.update_download, DownloadState::Installing));
        app.backend.shutdown();
    }

    /// Cmd+F selects what is already in the search field, so typing
    /// replaces the query rather than adding to it.
    #[test]
    fn cmd_f_selects_the_search_query() {
        let (ctx, mut app) = accessible_app("search-select-on-focus");
        app.open(Page::Home);
        let id = egui::Id::unique("global-search");
        let press_cmd_f = || {
            vec![egui::Event::Key {
                key: egui::Key::F,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }]
        };

        // The shortcut becomes an action in this frame; the top bar focuses
        // the field and sets the selection on the next.
        accessible_frame(&ctx, &mut app, press_cmd_f());
        accessible_frame(&ctx, &mut app, vec![]);
        accessible_frame(&ctx, &mut app, vec![]);

        let range = egui::TextEdit::load_state(&ctx, id)
            .and_then(|state| state.cursor.char_range())
            .expect("the search field's cursor");
        assert_eq!(
            (range.secondary.index.0, range.primary.index.0),
            (0, 6),
            "the whole query is selected"
        );
        assert!(
            ctx.memory(|memory| memory.has_focus(id)),
            "the field keeps focus"
        );

        // A character in the frame after Cmd+F must replace the query. The
        // old order processed it before the selection, so it appended to
        // the old query and only then selected the updated one. Cover a
        // multibyte query too: the selection counts characters, not bytes.
        for query in ["Bonobo", "Björk"] {
            app.search.query = query.into();
            let end = query.chars().count();
            let mut state = egui::TextEdit::load_state(&ctx, id).expect("the field's state");
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(
                    egui::text::CCursor::new(end),
                )));
            state.store(&ctx, id);
            accessible_frame(&ctx, &mut app, press_cmd_f());
            accessible_frame(&ctx, &mut app, vec![egui::Event::Text("a".into())]);
            assert_eq!(
                app.search.query, "a",
                "the first typed character replaces {query}"
            );
        }

        app.backend.shutdown();
    }

    #[test]
    fn the_cross_on_a_recent_search_forgets_only_that_query() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("search-history");
        app.open(Page::Search);
        // Recent searches stand in for results only while nothing is searched
        app.search.query.clear();
        app.search.committed.clear();
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let forget = accessible_node(&tree, "Remove ambient", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(forget, AccessibleAction::Click, None)],
        );
        assert_eq!(app.settings.search_history, ["Khruangbin", "Rework"]);
        assert!(
            app.search.committed.is_empty(),
            "the cross must forget a query without running it"
        );
        app.backend.shutdown();
    }

    #[test]
    fn topbar_controls_fit_at_high_zoom_and_during_resize() {
        use crate::i18n::{Locale, gettext};
        use egui::accesskit::Role;

        let (ctx, mut app, _) = blank_app("topbar-zoom");
        app.backend.set_offline(true);
        app.settings.sidebar_visible = false;
        app.network_reachable = false;
        app.update = Some(crate::updates::Release {
            version: "9.9.9".into(),
            url: "https://example.invalid/".into(),
            published_at: None,
        });
        for locale in [Locale::Russian, Locale::English] {
            app.locale = locale;
            for palette in [
                crate::theme::Palette::dark(),
                crate::theme::Palette::light(),
            ] {
                app.palette = palette;
                crate::theme::apply(&ctx, &palette);
                for width in [
                    304.0, 360.0, 419.0, 420.0, 603.0, 604.0, 716.0, 717.0, 760.0, 1280.0, 3840.0,
                ] {
                    for (height, query) in [208.0, 320.0].into_iter().flat_map(|height| {
                        ["", "A very long search • Длинный поисковый запрос"]
                            .map(|query| (height, query))
                    }) {
                        app.search.query = query.into();
                        let screen =
                            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
                        let mut out = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                ..Default::default()
                            },
                            |ui| {
                                crate::ui::topbar::panel(&mut app, ui);
                            },
                        );
                        out.textures_delta.clear();
                        let tree = out.platform_output.accesskit_update.unwrap();
                        // Context::read_response can refer to the previous frame during a resize.
                        let to_rect = |b: egui::accesskit::Rect| {
                            egui::Rect::from_min_max(
                                egui::pos2(b.x0 as f32, b.y0 as f32),
                                egui::pos2(b.x1 as f32, b.y1 as f32),
                            )
                        };
                        let field = tree
                            .nodes
                            .iter()
                            .find(|(_, node)| node.role() == Role::TextInput)
                            .and_then(|(_, node)| node.bounds())
                            .map(to_rect)
                            .expect("search field");
                        let caption = fastframe_titlebar::footprint(
                            &ctx,
                            crate::theme::CUSTOM_TOP_BAR_HEIGHT,
                        );
                        let caption_rect = egui::Rect::from_min_size(
                            egui::pos2(screen.right() - caption.right, 0.0),
                            egui::vec2(caption.right, caption.height),
                        );
                        let target = if query.is_empty() {
                            gettext(locale, "Browse all")
                        } else {
                            gettext(locale, "Clear")
                        };
                        let mut found = false;
                        for (_, node) in &tree.nodes {
                            if node.role() != Role::Button {
                                continue;
                            }
                            let Some(b) = node.bounds() else {
                                continue;
                            };
                            let rect = to_rect(b);
                            assert!(
                                screen.contains_rect(rect),
                                "{width}: {:?} {rect:?}",
                                node.label()
                            );
                            assert!(
                                !rect.intersect(field).is_positive(),
                                "{width}: {:?} overlaps search",
                                node.label()
                            );
                            assert!(
                                !rect.intersect(caption_rect).is_positive(),
                                "{width}: {:?} under window controls",
                                node.label()
                            );
                            if node.label() == Some(target.as_ref()) {
                                assert!(rect.left() >= field.right());
                                found = true;
                            }
                        }
                        assert!(found, "missing {target} at {width}");
                        assert!(field.width() >= 24.0, "{width}: {field:?}");
                        assert!(screen.contains_rect(field));
                        assert!(!field.intersect(caption_rect).is_positive());
                    }
                }
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn short_window_keeps_the_standalone_panel_header_visible() {
        let (ctx, mut app) = accessible_app("short-panel-controls");
        app.backend.set_offline(true);
        app.remote.as_mut().unwrap().state.is_playing = false;
        app.show_queue_panel = true;
        for width in [304.0, 400.0, 512.0] {
            for height in [208.0, 224.0, 263.0, 264.0, 320.0, 368.0] {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, height),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        crate::ui::topbar::panel(&mut app, ui);
                        crate::ui::player_bar::show(&mut app, ui);
                        let room = ui.available_height();
                        // The panel has up to 28 points of vertical padding.
                        assert!(room >= 76.0, "{width} × {height}: {room}");
                    },
                );
                out.textures_delta.clear();
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn short_window_keeps_content_between_the_header_and_remote_player() {
        let (ctx, mut app) = accessible_app("short-window-chrome");
        app.backend.set_offline(true);
        app.remote.as_mut().unwrap().state.is_playing = false;
        app.settings.sidebar_visible = false;
        for width in [304.0, 373.0, 413.0, 520.0, 710.0, 717.0] {
            for height in [208.0, 263.0, 264.0, 320.0] {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, height),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        crate::ui::topbar::panel(&mut app, ui);
                        crate::ui::player_bar::show(&mut app, ui);
                        let room = ui.available_height();
                        assert!(
                            room >= 40.0,
                            "{width} × {height}: {room} points left for content"
                        );
                    },
                );
                out.textures_delta.clear();
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn global_search_magnifier_focuses_the_editor_without_changing_the_query() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let id = egui::Id::unique("global-search");
        let palette = crate::theme::Palette::dark();
        let mut query = String::from("Radiohead");
        let mut frame = |events| {
            let mut center = egui::Pos2::ZERO;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.horizontal(|ui| {
                        let start = ui.cursor().min;
                        let (response, browse) = crate::ui::widgets::global_search_bar(
                            ui,
                            &palette,
                            crate::i18n::Locale::English,
                            id,
                            &mut query,
                            "Search",
                            380.0,
                            false,
                        );
                        center = egui::pos2(start.x + 22.0, response.rect.center().y);
                        assert!(!browse);
                        assert!(!response.changed());
                    });
                },
            );
            output.textures_delta.clear();
            center
        };
        let icon = frame(vec![]);
        frame(pointer_click(icon, egui::PointerButton::Primary));
        assert!(ctx.memory(|m| m.has_focus(id)));
        assert_eq!(query, "Radiohead");
    }

    #[test]
    fn compact_search_switches_between_browse_and_clear_without_losing_focus() {
        use crate::i18n::Locale;
        use egui::accesskit::{Action as AccessibleAction, Role};

        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let palette = crate::theme::Palette::dark();
        crate::theme::apply(&ctx, &palette);
        let id = egui::Id::unique("global-search");
        let frame = |query: &mut String, events| {
            let mut browsed = false;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.horizontal(|ui| {
                        let (_, clicked) = crate::ui::widgets::global_search_bar(
                            ui,
                            &palette,
                            Locale::Russian,
                            id,
                            query,
                            "Что хочешь послушать?",
                            80.0,
                            false,
                        );
                        browsed |= clicked;
                    });
                },
            );
            output.textures_delta.clear();
            (output.platform_output.accesskit_update.unwrap(), browsed)
        };
        let mut query = String::new();
        let (tree, _) = frame(&mut query, vec![]);
        let _ = accessible_node(&tree, "Обзор", Role::Button);
        ctx.memory_mut(|m| m.request_focus(id));
        frame(&mut query, vec![egui::Event::Text("Музыка".into())]);
        assert_eq!(query, "Музыка");
        let (tree, _) = frame(&mut query, vec![]);
        assert!(!tree.nodes.iter().any(|(_, n)| n.label() == Some("Обзор")));
        let clear = accessible_node(&tree, "Очистить", Role::Button);
        let click = |target| vec![accessible_action(target, AccessibleAction::Click, None)];
        let (_, browsed) = frame(&mut query, click(clear));
        assert!(query.is_empty() && !browsed);
        assert!(ctx.memory(|m| m.has_focus(id)));
        let (tree, _) = frame(&mut query, vec![]);
        let browse = accessible_node(&tree, "Обзор", Role::Button);
        assert!(frame(&mut query, click(browse)).1);
    }

    /// #596: clearing the global search from another page empties the field
    /// without leaving that page.
    #[test]
    fn clearing_the_global_search_stays_on_the_current_page() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("global-search-clear");
        app.open(Page::Home);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(!app.search.query.is_empty());
        let clear = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.label() == Some("Clear")
                    && node.role() == Role::Button
                    && node.bounds().is_some_and(|bounds| bounds.y1 < 80.0)
            })
            .expect("Clear beside the global search")
            .0;
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(clear, AccessibleAction::Click, None)],
        );
        for _ in 0..3 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        assert!(app.search.query.is_empty());
        assert!(
            matches!(app.page(), Page::Home),
            "clearing must not open the search page"
        );
        assert!(
            ctx.memory(|memory| memory.has_focus(egui::Id::unique("global-search"))),
            "the field stays ready for the next query"
        );
        // Typing a new query still goes to the search page.
        accessible_frame(&ctx, &mut app, vec![egui::Event::Text("Rework".into())]);
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.search.query, "Rework");
        assert!(matches!(app.page(), Page::Search));
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_filters_rows_clearing_and_empty_state() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("settings-search");
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        // Typing narrows the page to matching rows.
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(field, AccessibleAction::Focus, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![egui::Event::Text("volume".into())]);
        assert_eq!(settings_filter(&ctx), "volume");
        accessible_node(&tree, "Normalize volume", Role::CheckBox);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Compact track list")),
            "non-matching rows stay hidden while filtering"
        );
        // Clearing the field brings every row back.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // The populated demo also has a global search, with its own Clear
        // button. Accessibility tree order does not identify which field a
        // button belongs to. Click the one beside the Settings input.
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        let field_bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == field)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        let field_y = (field_bounds.y0 + field_bounds.y1) / 2.0;
        let clear_buttons: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some("Clear") && node.role() == Role::Button)
            .collect();
        assert_eq!(clear_buttons.len(), 2, "both searches have a Clear button");
        let clear = clear_buttons
            .iter()
            .find(|(_, node)| {
                node.bounds()
                    .is_some_and(|bounds| bounds.y0 <= field_y && field_y <= bounds.y1)
            })
            .expect("Clear beside Search settings")
            .0;
        let global_search = app.search.query.clone();
        let tree = accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(clear, AccessibleAction::Click, None)],
        );
        assert!(settings_filter(&ctx).is_empty());
        assert_eq!(
            app.search.query, global_search,
            "global search stays intact"
        );
        accessible_node(&tree, "Compact track list", Role::CheckBox);
        // Gibberish matches nothing: every section's controls disappear
        // and the empty state takes the page. (Plain labels expose no
        // accesskit name, so the empty state itself is covered through
        // the absence of each section's controls.)
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(field, AccessibleAction::Focus, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![egui::Event::Text("zzznope".into())]);
        assert_eq!(settings_filter(&ctx), "zzznope");
        for (label, role) in [
            ("Sign out", Role::Button),
            ("Normalize volume", Role::CheckBox),
            ("Dark", Role::Button),
            ("Switch to it", Role::Button),
            ("MilkDrop window", Role::CheckBox),
            ("Equalizer", Role::CheckBox),
            ("Clear artwork", Role::Button),
            ("Release notes", Role::Button),
        ] {
            assert!(
                tree.nodes
                    .iter()
                    .all(|(_, node)| !(node.label() == Some(label) && node.role() == role)),
                "{label} is hidden when nothing matches"
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn personal_app_setup_clears_a_saved_settings_search() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("settings-search-setup");
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let field = accessible_node(&tree, "Search settings", Role::TextInput);
        // Search for something that hides the Account section...
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(field, AccessibleAction::Focus, None)],
        );
        accessible_frame(&ctx, &mut app, vec![egui::Event::Text("theme".into())]);
        assert_eq!(settings_filter(&ctx), "theme");
        // ...leave Settings...
        app.open(Page::Home);
        accessible_frame(&ctx, &mut app, vec![]);
        // ...and enter Personal App setup, which must reveal and focus
        // the Client ID field instead of landing on a filtered-out row.
        app.dialog = Some(Dialog::PersonalAppIntro);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let setup = accessible_node(&tree, "Register Spotirust", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(setup, AccessibleAction::Click, None)],
        );
        assert_eq!(app.page(), &Page::Settings);
        assert!(
            settings_filter(&ctx).is_empty(),
            "setup must drop the saved search so its row is visible"
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            ctx.memory(|memory| memory.has_focus(egui::Id::unique("personal-web-client-id"))),
            "the Client ID field takes focus once its row is visible"
        );
        app.backend.shutdown();
    }

    fn settings_text(ctx: &egui::Context, app: &mut App, query: &str) -> Vec<String> {
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), query.to_owned());
        });
        view_frame(ctx, app, vec![], crate::ui::settings::show);
        view_frame(ctx, app, vec![], crate::ui::settings::show)
            .into_iter()
            .map(|(text, _)| text)
            .collect()
    }

    #[test]
    fn storage_shows_measured_sizes_and_refreshes_after_clearing() {
        use crate::storage::Size;
        let (ctx, mut app) = accessible_app("storage-sizes");
        std::fs::create_dir_all(&app.dirs.state).unwrap();
        std::fs::create_dir_all(app.dirs.art_cache_dir()).unwrap();
        std::fs::create_dir_all(app.dirs.audio_cache_dir().join("nested")).unwrap();
        std::fs::write(app.dirs.art_cache_dir().join("sample"), [0; 13]).unwrap();
        std::fs::write(app.dirs.audio_cache_dir().join("nested/sample"), [0; 27]).unwrap();
        app.plays.record(track(0), jiff::Timestamp::now());
        let history = serde_json::to_vec(app.plays.plays()).unwrap();
        let history_size = history.len() as u64;
        let path = app.dirs.history_file(app.user_id().unwrap());
        std::fs::write(&path, history).unwrap();
        app.history_path = Some(path);
        // `art: false` leaves the artwork cache out of the comparison: a demo
        // cover fetched while the audio cache clears can land in it.
        let wait = |app: &mut App, expected: [Size; 3], art: bool| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            loop {
                let text = settings_text(&ctx, app, "Storage");
                let sizes = &app.storage_usage.sizes;
                if (!art || sizes[0] == expected[0]) && sizes[1..] == expected[1..] {
                    break text;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "storage scan timed out: expected {expected:?}, got {:?}",
                    app.storage_usage.sizes
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let text = wait(
            &mut app,
            [Size::Bytes(13), Size::Bytes(27), Size::Bytes(history_size)],
            true,
        );
        for label in [
            "Artwork cache · 13 B".to_owned(),
            "Audio cache · 27 B".to_owned(),
            format!(
                "Play history · {}",
                crate::storage::format_bytes(history_size)
            ),
        ] {
            assert!(text.iter().any(|text| text == &label), "{text:?}");
        }
        // Run the real action handler without drawing the rest of the app,
        // whose demo covers would download and refill the cache under test.
        app.apply(Action::ClearArtCache, &ctx);
        crate::app::tests::wait_for_artwork_clear(&mut app);
        wait(
            &mut app,
            [Size::Bytes(0), Size::Bytes(27), Size::Bytes(history_size)],
            true,
        );
        app.apply(Action::ClearPlayHistory, &ctx);
        wait(
            &mut app,
            [Size::Bytes(0), Size::Bytes(27), Size::Bytes(2)],
            true,
        );
        assert!(app.plays.is_empty());
        app.apply(Action::ClearAudioCache, &ctx);
        assert!(app.clearing_audio_cache);
        let text = settings_text(&ctx, &mut app, "Storage");
        assert!(text.iter().any(|text| text == "Clearing…"));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app.clearing_audio_cache {
            app.background_frame(&ctx);
            assert!(
                std::time::Instant::now() < deadline,
                "audio clear timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        wait(
            &mut app,
            [Size::Bytes(0), Size::Bytes(0), Size::Bytes(2)],
            false,
        );
        app.backend.shutdown();
    }

    /// `wmp-skin=` pointed at the real skins folder must leave it whole: it
    /// once truncated a skin by copying it through a link onto itself.
    #[cfg(unix)]
    #[test]
    fn placing_a_demo_skin_never_writes_through_a_link_or_onto_its_source() {
        use std::os::unix::fs::symlink;
        let root = std::env::temp_dir().join(format!("spotifast-demo-skin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let real = root.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let skin = real.join("skin.wmz");
        std::fs::write(&skin, b"the skin").unwrap();
        let read = |path: &std::path::Path| std::fs::read(path).unwrap();

        // A plain copy, and the source stays put.
        let plain = root.join("plain/skins");
        assert_eq!(place_skin(&skin, &plain).unwrap(), "skin.wmz");
        assert_eq!(read(&plain.join("skin.wmz")), b"the skin");

        // The folder the skin is already in: nothing to write.
        assert_eq!(place_skin(&skin, &real).unwrap(), "skin.wmz");
        assert_eq!(read(&skin), b"the skin");

        // A linked skins folder is refused, even though the source is there.
        let linked = root.join("linked");
        std::fs::create_dir_all(&linked).unwrap();
        symlink(&real, linked.join("skins")).unwrap();
        assert!(place_skin(&skin, &linked.join("skins")).is_err());
        assert_eq!(read(&skin), b"the skin");

        // So is a linked config folder above it.
        symlink(&root, root.join("config")).unwrap();
        assert!(place_skin(&skin, &root.join("config/real")).is_err());
        assert_eq!(read(&skin), b"the skin");

        // A link where the copy goes is replaced; what it points at is not
        // touched, however that file is reached.
        let other = root.join("other.wmz");
        std::fs::write(&other, b"another skin").unwrap();
        let folder = root.join("links");
        std::fs::create_dir_all(&folder).unwrap();
        symlink(&other, folder.join("skin.wmz")).unwrap();
        assert_eq!(place_skin(&skin, &folder).unwrap(), "skin.wmz");
        assert_eq!(read(&other), b"another skin");
        assert!(
            !std::fs::symlink_metadata(folder.join("skin.wmz"))
                .unwrap()
                .file_type()
                .is_symlink()
        );

        // A link back to the source itself: nothing to write.
        let looped = root.join("looped");
        std::fs::create_dir_all(&looped).unwrap();
        symlink(&skin, looped.join("skin.wmz")).unwrap();
        assert_eq!(place_skin(&skin, &looped).unwrap(), "skin.wmz");
        assert_eq!(read(&skin), b"the skin");

        // A hard link shares the source's contents; it is replaced too.
        let hard = root.join("hard");
        std::fs::create_dir_all(&hard).unwrap();
        std::fs::hard_link(&skin, hard.join("skin.wmz")).unwrap();
        assert_eq!(place_skin(&skin, &hard).unwrap(), "skin.wmz");
        assert_eq!(read(&skin), b"the skin");
        assert_eq!(read(&hard.join("skin.wmz")), b"the skin");

        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(not(feature = "demo"))]
    #[test]
    fn floating_player_settings_offer_one_switch_without_skin_pickers() {
        let (ctx, mut app) = accessible_app("floating-settings");
        let text = settings_text(&ctx, &mut app, "Mini player");
        assert!(text.iter().any(|s| s == "Show the mini player"));
        for obsolete in [
            "Winamp",
            "Windows Media Player",
            "Skin Museum",
            "Skins folder",
            "Random skin",
            "Always on top",
            "Show in taskbar",
        ] {
            assert!(!text.iter().any(|s| s == obsolete), "{obsolete}");
        }
        app.backend.shutdown();
    }

    #[cfg(not(feature = "demo"))]
    #[test]
    fn floating_player_switch_leaves_library_window_open() {
        let (ctx, mut app) = accessible_app("floating-switch");
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        for visible in [true, false] {
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let control = accessible_node(&tree, "Mini player", egui::accesskit::Role::Switch);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(
                    control,
                    egui::accesskit::Action::Click,
                    None,
                )],
            );
            assert_eq!(app.mini_open, visible);
            assert!(!app.settings.winamp_window && !app.switch_intent);
            assert!(matches!(app.page(), Page::Settings));
        }
        app.backend.shutdown();
    }

    /// A Windows Media Player skin is listed under its own title, even from
    /// a `.zip`, and choosing one says what it lacks before it has loaded.
    #[cfg(feature = "demo")]
    #[test]
    fn the_mini_player_settings_give_each_kind_of_skin_its_own_source() {
        let (ctx, mut app) = accessible_app("settings-media-player-skin");
        let folder = app.dirs.skins_dir();
        std::fs::create_dir_all(&folder).unwrap();
        let archive = crate::skin::zip::write(&[(
            "chrome.wms",
            br#"<VIEW width="30" height="20"/>"#.as_slice(),
            false,
        )]);
        std::fs::write(folder.join("chrome.zip"), archive).unwrap();
        // The folder is listed on another thread.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut text = settings_text(&ctx, &mut app, "Mini player");
        while !text.iter().any(|text| text == "chrome") {
            assert!(
                std::time::Instant::now() < deadline,
                "the skins were not listed: {text:?}"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
            text = settings_text(&ctx, &mut app, "Mini player");
        }
        let count = |wanted: &str| text.iter().filter(|text| *text == wanted).count();
        assert_eq!(count("Winamp"), 1);
        assert_eq!(count("Windows Media Player"), 1);
        assert_eq!(count("chrome"), 1);
        assert_eq!(count("Skin Museum"), 1);
        assert_eq!(count("Windows Media Player Skins Collection"), 1);
        // One folder holds both kinds, so one button opens it, on its own row.
        assert_eq!(count("Skins folder"), 1);
        assert_eq!(count("Open folder"), 1);
        let _ = std::fs::remove_dir_all(folder.parent().unwrap().parent().unwrap());
    }

    /// The About card ends with the maintainer's credit, and the name opens
    /// the maintainer's profile.
    #[test]
    fn the_about_card_links_to_the_spotirust_maintainer() {
        let (ctx, mut app) = accessible_app("about-credit");
        settings_text(&ctx, &mut app, "Rust");
        let texts = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        assert!(
            texts.iter().any(|(text, _)| text.contains("Maintained by")),
            "{texts:?}"
        );
        let name = texts
            .iter()
            .find(|(text, _)| text == "rstarway")
            .map(|(_, rect)| rect.center())
            .expect("the maintainer's name");
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(name),
                egui::Event::PointerButton {
                    pos: name,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: name,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            crate::ui::settings::show,
        );
        assert!(
            app.actions.iter().any(|action| matches!(
                action,
                Action::OpenUrl(url) if url == crate::ui::widgets::MAINTAINER_URL
            )),
            "{:?}",
            app.actions
        );
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_finds_complete_descriptions_and_current_status() {
        let (ctx, mut app) = accessible_app("settings-search-text");
        for (query, row) in [
            ("without a cover", "Compact track list"),
            ("Ctrl+0", "Interface zoom"),
            ("Rust", "About"),
            ("Release notes", "About"),
        ] {
            let query = if cfg!(target_os = "macos") && query == "Ctrl+0" {
                "Cmd+0"
            } else {
                query
            };
            let text = settings_text(&ctx, &mut app, query);
            assert!(text.iter().any(|text| text == row), "{query}: {text:?}");
        }
        // fastframe-audio is the only output: Settings has no backend row.
        for query in ["Rodio", "ALSA", "PulseAudio"] {
            let text = settings_text(&ctx, &mut app, query);
            assert!(!text.iter().any(|text| text == "Audio output"), "{query}");
        }
        app.local_playback =
            crate::backend::LocalPlayback::Failed("Test connection failure".into());
        let text = settings_text(&ctx, &mut app, "connection failure");
        assert!(text.iter().any(|text| text == "Status: Unavailable"));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn demo_settings_filter_uses_the_language_selected_after_the_page() {
        let (ctx, mut app) = accessible_app("settings-demo-language");
        super::apply_flags(&mut app, Some("settings"), Some("settings-updates"));
        app.locale = crate::i18n::Locale::Russian;
        view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        assert_eq!(
            settings_filter(&ctx),
            crate::i18n::gettext(app.locale, "Release notes")
        );
        app.backend.shutdown();
    }

    #[test]
    fn settings_help_and_licenses_expand_without_opening_a_browser() {
        let (ctx, mut app) = accessible_app("settings-offline-help");
        app.settings.web_client_id = None;
        app.web_app = None;
        for (query, label, expected) in [
            (
                "Register Spotirust",
                "Setup guide",
                "Open Spotify dashboard",
            ),
            ("MIT", "Licenses", "Third-party notices"),
        ] {
            let text = settings_text(&ctx, &mut app, query);
            assert!(!text.iter().any(|t| t == expected));
            let frame = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
            let button = frame.iter().find(|(t, _)| t == label).unwrap().1;
            app.actions.clear();
            view_frame(
                &ctx,
                &mut app,
                pointer_click(button.center(), egui::PointerButton::Primary),
                crate::ui::settings::show,
            );
            let text = settings_text(&ctx, &mut app, query);
            assert!(text.iter().any(|t| t == expected), "{text:?}");
            assert!(!app.actions.iter().any(|a| matches!(a, Action::OpenUrl(_))));
        }
        app.backend.shutdown();
    }

    #[test]
    fn settings_offer_only_updates_supported_by_the_active_feed() {
        let (ctx, mut app) = accessible_app("settings-update-source");
        app.settings.check_for_updates = true;
        for local in [false, true] {
            if local {
                app.update_source = crate::updates::Source::local("http://127.0.0.1:8080").unwrap();
            }
            assert!(
                settings_text(&ctx, &mut app, "Release notes")
                    .iter()
                    .any(|text| text == "About")
            );
            for (query, title) in [
                ("Automatic update checks", "Updates"),
                ("installs them the next time", "Updates"),
                ("Check for updates", "About"),
            ] {
                let text = settings_text(&ctx, &mut app, query);
                assert_eq!(
                    text.iter().any(|label| label == title),
                    local,
                    "{query}: {text:?}"
                );
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_never_shows_a_section_for_an_unavailable_row() {
        let (ctx, mut app) = accessible_app("settings-search-availability");
        if cfg!(feature = "demo") {
            let text = settings_text(&ctx, &mut app, "Show in taskbar");
            assert_eq!(text.iter().any(|text| text == "Mini player"), cfg!(windows));
            if !cfg!(windows) {
                assert!(text.iter().any(|text| text.starts_with("No settings for")));
            }
            app.demo_windows_controls = true;
            let text = settings_text(&ctx, &mut app, "Show in taskbar");
            assert!(text.iter().any(|text| text == "Mini player"));
            assert!(text.iter().any(|text| text == "Show in taskbar"));
        } else {
            for query in ["Show in taskbar", "Random skin", "Skins folder"] {
                let text = settings_text(&ctx, &mut app, query);
                assert!(!text.iter().any(|text| text == "Mini player"), "{query}");
            }
        }

        app.settings.web_client_id = None;
        app.web_app = None;
        let text = settings_text(&ctx, &mut app, "Spotirust registered");
        assert!(!text.iter().any(|text| text == "Account"));
        assert!(text.iter().any(|text| text.starts_with("No settings for")));
        app.settings.web_client_id = Some("test-client".into());
        app.web_app = Some("test-client".into());
        let text = settings_text(&ctx, &mut app, "Spotirust registered");
        assert!(text.iter().any(|text| text == "Spotirust registered"));
        app.backend.shutdown();
    }

    #[test]
    fn create_an_app_row_hides_once_the_personal_app_is_ready() {
        let (ctx, mut app) = accessible_app("settings-create-app");
        app.settings.web_client_id = None;
        app.web_app = None;
        let text = settings_text(&ctx, &mut app, "Account");
        assert!(text.iter().any(|text| text == "Register Spotirust"));

        app.settings.web_client_id = Some("test-client".into());
        let text = settings_text(&ctx, &mut app, "Account");
        assert!(text.iter().any(|text| text == "Register Spotirust"));
        assert!(text.iter().any(|text| text == "Authorize your Client ID"));

        app.web_app = Some("test-client".into());
        let text = settings_text(&ctx, &mut app, "Account");
        assert!(text.iter().any(|text| text == "Spotirust registered"));
        assert!(!text.iter().any(|text| text == "Register Spotirust"));
        assert!(!text.iter().any(|text| text == "Setup guide"));
        app.backend.shutdown();
    }

    #[test]
    fn settings_search_keeps_apply_available_after_a_playback_edit() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("settings-search-apply");
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), "normalize".to_string())
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let toggle = accessible_node(&tree, "Normalize volume", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(toggle, AccessibleAction::Click, None)],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Apply and restart playback", Role::Button);
        app.backend.shutdown();
    }

    #[test]
    fn equalizer_focus_follows_the_frequency_when_settings_wrap() {
        use crate::model::Action;
        use egui::accesskit::{Action as Access, ActionData, Role};
        let (ctx, mut app) = accessible_app("equalizer-focus");
        app.settings.soloist_enabled = false;
        app.settings.eq_on = true;
        app.settings.eq_bands_db = [0.0; 10];
        app.settings.eq_preamp_db = 0.0;
        app.locale = crate::i18n::Locale::English;
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), "Equalizer".to_owned())
        });
        let draw = |app: &mut App, width, events| {
            app.actions.clear();
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 1800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::settings::show(app, ui),
            );
            out.textures_delta.clear();
            out.platform_output.accesskit_update.unwrap()
        };
        let wide = draw(&mut app, 720.0, vec![]);
        let slider_ids = |tree: &egui::accesskit::TreeUpdate| {
            // Tree updates need not arrive in visual order.
            let mut rows: Vec<_> = tree
                .nodes
                .iter()
                .filter(|(_, n)| n.role() == Role::Slider)
                .collect();
            rows.sort_by_key(|(_, node)| {
                let b = node.bounds().unwrap();
                (b.y0.round() as i32, b.x0.round() as i32)
            });
            assert_eq!(rows.len(), 11, "preamp and ten bands");
            rows.iter().map(|(id, _)| *id).collect::<Vec<_>>()
        };
        let ids = slider_ids(&wide);
        let top = |id| {
            wide.nodes
                .iter()
                .find(|(n, _)| *n == id)
                .unwrap()
                .1
                .bounds()
                .unwrap()
                .y0
        };
        assert!(
            ids.iter().all(|id| (top(*id) - top(ids[0])).abs() < 1.0),
            "the preamp and bands must share a baseline"
        );
        let last = accessible_node(&wide, "16000 Hz", Role::Slider);
        let pre = accessible_node(&wide, "Preamp", Role::Slider);
        assert_eq!(last, ids[10]);
        assert_eq!(pre, ids[0]);
        draw(
            &mut app,
            720.0,
            vec![accessible_action(last, Access::Focus, None)],
        );
        let narrow = draw(&mut app, 270.0, vec![]);
        assert_eq!(slider_ids(&narrow), ids);
        assert_eq!(narrow.focus, last);
        let bounds = |id| {
            narrow
                .nodes
                .iter()
                .find(|(n, _)| *n == id)
                .unwrap()
                .1
                .bounds()
                .unwrap()
        };
        assert!(bounds(last).y0 > bounds(pre).y0, "last band must wrap");
        for id in ids {
            let rect = bounds(id);
            assert!(rect.x0 >= 0.0 && rect.x1 <= 270.0, "{rect:?}");
        }
        let tree = draw(
            &mut app,
            270.0,
            vec![keyboard(egui::Key::ArrowUp, egui::Modifiers::NONE)],
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::SetEqBand(9, 0.1)]),
            "{:?}",
            app.actions
        );
        let node = &tree.nodes.iter().find(|(id, _)| *id == last).unwrap().1;
        assert_eq!(node.min_numeric_value(), Some(-12.0));
        assert_eq!(node.max_numeric_value(), Some(12.0));
        assert_eq!(node.numeric_value_step(), Some(0.1));
        assert!((node.numeric_value().unwrap() - 0.1).abs() < 0.0001);
        draw(
            &mut app,
            720.0,
            vec![keyboard(egui::Key::ArrowDown, egui::Modifiers::COMMAND)],
        );
        assert!(app.actions.is_empty());
        draw(
            &mut app,
            720.0,
            vec![accessible_action(
                pre,
                Access::SetValue,
                Some(ActionData::NumericValue(-55.0)),
            )],
        );
        assert!(matches!(
            app.actions.as_slice(),
            [Action::SetEqPreamp(-12.0)]
        ));
        draw(
            &mut app,
            720.0,
            vec![accessible_action(
                pre,
                Access::SetValue,
                Some(ActionData::NumericValue(f64::NAN)),
            )],
        );
        assert!(app.actions.is_empty());
        draw(
            &mut app,
            270.0,
            vec![accessible_action(last, Access::Decrement, None)],
        );
        assert!(matches!(
            app.actions.as_slice(),
            [Action::SetEqBand(9, -0.1)]
        ));
        app.settings.eq_bands_db[9] = 12.0;
        draw(
            &mut app,
            270.0,
            vec![accessible_action(last, Access::Increment, None)],
        );
        assert!(app.actions.is_empty());
        draw(
            &mut app,
            270.0,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert!(matches!(
            app.actions.as_slice(),
            [Action::SetEqBand(9, 0.0)]
        ));
        // Reflow while dragging should not turn a small change into a boost.
        app.settings.eq_bands_db[9] = 0.0;
        let rect = bounds(last);
        let point = egui::pos2((rect.x0 + 15.0) as f32, (rect.y0 + 59.0) as f32);
        let mut press = pointer_click(point, egui::PointerButton::Primary);
        press.pop();
        draw(&mut app, 270.0, press);
        let moved = point - egui::vec2(0.0, 12.0);
        draw(&mut app, 270.0, vec![egui::Event::PointerMoved(moved)]);
        assert!(
            matches!(app.actions.as_slice(),[Action::SetEqBand(9,value)] if *value > 0.0 && *value < 4.0),
            "{:?}",
            app.actions
        );
        draw(&mut app, 720.0, vec![egui::Event::PointerMoved(moved)]);
        assert!(
            app.actions.is_empty(),
            "drag jumped after reflow: {:?}",
            app.actions
        );
        let mut release = pointer_click(moved, egui::PointerButton::Primary);
        draw(&mut app, 720.0, vec![release.pop().unwrap()]);
        assert!(app.actions.is_empty());
        draw(&mut app, 270.0, vec![]);
        draw(
            &mut app,
            270.0,
            pointer_click(moved, egui::PointerButton::Primary),
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::SetEqBand(9,value)] if *value > 0.0 && *value < 4.0),
            "{:?}",
            app.actions
        );
        app.locale = crate::i18n::Locale::Russian;
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("settings-filter"),
                crate::i18n::gettext(app.locale, "Equalizer").into_owned(),
            )
        });
        let translated = draw(&mut app, 270.0, vec![]);
        assert_eq!(slider_ids(&translated), slider_ids(&wide));
        assert_eq!(
            pre,
            accessible_node(
                &translated,
                &crate::i18n::gettext(app.locale, "Preamp"),
                Role::Slider
            )
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_sliders_accept_keyboard_and_screen_reader_values() {
        use crate::ui::widgets::{SliderEvent, thin_slider};
        use egui::accesskit::{Action, ActionData, Role};
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let palette = crate::theme::Palette::dark();
        let mut value = 0.5;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    if let SliderEvent::Committed(next) = thin_slider(
                        ui,
                        &palette,
                        egui::Id::unique("test-volume"),
                        "Volume (%)",
                        value,
                        200.0,
                        Some(0.05),
                    ) {
                        value = next;
                    }
                },
            );
            output.textures_delta.clear();
            (value, output.platform_output.accesskit_update.unwrap())
        };
        let (_, tree) = render(vec![]);
        let slider = accessible_node(&tree, "Volume (%)", Role::Slider);
        render(vec![accessible_action(slider, Action::Focus, None)]);
        let (value, _) = render(vec![keyboard(egui::Key::ArrowRight, egui::Modifiers::NONE)]);
        assert!((value - 0.55).abs() < 0.001);
        let (value, tree) = render(vec![accessible_action(
            slider,
            Action::SetValue,
            Some(ActionData::NumericValue(35.0)),
        )]);
        assert!((value - 0.35).abs() < 0.001);
        let node = &tree.nodes.iter().find(|(id, _)| *id == slider).unwrap().1;
        assert!((node.numeric_value().unwrap() - 35.0).abs() < 0.001);
        assert_eq!(node.min_numeric_value(), Some(0.0));
        assert_eq!(node.max_numeric_value(), Some(100.0));
        let (value, _) = render(vec![accessible_action(
            slider,
            Action::SetValue,
            Some(ActionData::NumericValue(200.0)),
        )]);
        assert_eq!(value, 1.0);
        let (value, _) = render(vec![accessible_action(
            slider,
            Action::SetValue,
            Some(ActionData::NumericValue(f64::NAN)),
        )]);
        assert_eq!(value, 1.0);
    }

    #[test]
    fn accessible_switch_has_a_name_state_and_keyboard_activation() {
        use egui::accesskit::{Action, Role, Toggled};
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let palette = crate::theme::Palette::dark();
        let mut on = false;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::switch(ui, &palette, "Autoplay", &mut on);
                },
            );
            output.textures_delta.clear();
            (on, output.platform_output.accesskit_update.unwrap())
        };
        let (_, tree) = render(vec![]);
        let switch = accessible_node(&tree, "Autoplay", Role::CheckBox);
        let node = &tree.nodes.iter().find(|(id, _)| *id == switch).unwrap().1;
        assert_eq!(node.toggled(), Some(Toggled::False));
        render(vec![accessible_action(switch, Action::Focus, None)]);
        let (on, tree) = render(vec![keyboard(egui::Key::Space, egui::Modifiers::NONE)]);
        assert!(on);
        let node = &tree.nodes.iter().find(|(id, _)| *id == switch).unwrap().1;
        assert_eq!(node.toggled(), Some(Toggled::True));
    }

    #[test]
    fn accessible_song_focus_survives_visible_row_changes_and_keeps_duplicates_distinct() {
        use crate::ui::widgets::{TrackRow, track_row};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("rows");
        let item = app.queue.get().unwrap().queue[0].clone();
        let context = crate::model::RowContext::Uris(Arc::from(vec![item.uri().to_string(); 2]));
        let label = format!("Play {}, {}", item.name(), item.subtitle());
        let mut render = |first, events| {
            app.actions.clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    for index in first..2 {
                        track_row(
                            ui,
                            &mut app,
                            TrackRow {
                                index,
                                number: Some(index + 1),
                                item: &item,
                                context: &context,
                                show_cover: false,
                                show_album: false,
                                added_at: None,
                                added_by: None,
                                show_added_by: false,
                                show_plays: false,
                                compact: false,
                                thin: false,
                                shift: 0.0,
                                picked: false,
                                picked_songs: &[],
                                picked_positions: &[],
                                position: None,
                            },
                        );
                    }
                },
            );
            output.textures_delta.clear();
            (
                output.platform_output.accesskit_update.unwrap(),
                app.actions.clone(),
            )
        };
        let (tree, _) = render(0, vec![]);
        let mut positioned_rows: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label.as_str()) && node.role() == Role::Button)
            .map(|(id, node)| (*id, node.bounds().unwrap().y0))
            .collect();
        positioned_rows.sort_by(|a, b| a.1.total_cmp(&b.1));
        let rows: Vec<_> = positioned_rows.into_iter().map(|(id, _)| id).collect();
        assert_eq!(rows.len(), 2);
        assert_ne!(rows[0], rows[1]);
        render(
            0,
            vec![accessible_action(rows[1], AccessibleAction::Focus, None)],
        );
        let (tree, _) = render(1, vec![]);
        assert_eq!(
            accessible_node(&tree, &label, Role::Button),
            rows[1],
            "scrolling must not give a song another row's identity"
        );
        assert_eq!(tree.focus, rows[1]);
        let (_, actions) = render(1, vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert!(matches!(
            actions.as_slice(),
            [crate::model::Action::PlayFromRow { index: 1, .. }]
        ));
        let (tree, _) = render(1, vec![]);
        let more = accessible_node(&tree, "More", Role::Button);
        render(
            1,
            vec![accessible_action(more, AccessibleAction::Focus, None)],
        );
        let (tree, _) = render(1, vec![]);
        assert_eq!(
            tree.focus, more,
            "More must remain reachable after focus leaves the song row"
        );
        render(1, vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)]);
        // The menu's first frame only measures it, and egui keeps widgets it
        // has not shown out of the screen-reader tree.
        let (tree, _) = render(1, vec![]);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Add to queue")),
            "the keyboard opens the song menu"
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_tab_reaches_songs_beyond_the_visible_list() {
        use crate::ui::widgets::{TrackRow, track_row, virtual_rows};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("scroll");
        let item = app.queue.get().unwrap().queue[0].clone();
        let context = crate::model::RowContext::Uris(Arc::from(vec![item.uri().to_string(); 20]));
        let label = format!("Play {}, {}", item.name(), item.subtitle());
        let mut reached_last = false;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(700.0, 200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::ScrollArea::vertical().animated(false).show(ui, |ui| {
                        virtual_rows(ui, 20, crate::theme::ROW_HEIGHT, |ui, index| {
                            if index == 19 && ui.cursor().top() < ui.clip_rect().bottom() {
                                reached_last = true;
                            }
                            track_row(
                                ui,
                                &mut app,
                                TrackRow {
                                    index,
                                    number: Some(index + 1),
                                    item: &item,
                                    context: &context,
                                    show_cover: false,
                                    show_album: false,
                                    added_at: None,
                                    added_by: None,
                                    show_added_by: false,
                                    show_plays: false,
                                    compact: false,
                                    thin: false,
                                    shift: 0.0,
                                    picked: false,
                                    picked_songs: &[],
                                    picked_positions: &[],
                                    position: None,
                                },
                            );
                        });
                    });
                },
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = render(vec![]);
        let first = accessible_node(&tree, &label, Role::Button);
        render(vec![accessible_action(
            first,
            AccessibleAction::Focus,
            None,
        )]);
        for _ in 0..120 {
            render(vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)]);
        }
        assert!(
            reached_last,
            "Tab must scroll through the virtual list instead of trapping focus in its first visible rows"
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_tab_reaches_cards_beyond_the_visible_grid() {
        use crate::ui::widgets::{CardCover, card, card_row_height, virtual_wrapped_cards};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("card-grid");
        let mut reached_last = false;
        let mut render = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 280.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::ScrollArea::vertical().animated(false).show(ui, |ui| {
                        let height = card_row_height(ui);
                        virtual_wrapped_cards(ui, 24, height, |ui, index| {
                            if index == 23 && ui.cursor().top() < ui.clip_rect().bottom() {
                                reached_last = true;
                            }
                            card(
                                ui,
                                &app,
                                None,
                                &format!("Album {index}"),
                                "Artist",
                                CardCover::default(),
                            );
                        });
                    });
                },
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = render(vec![]);
        let first = accessible_node(&tree, "Album 0, Artist", Role::Button);
        render(vec![accessible_action(
            first,
            AccessibleAction::Focus,
            None,
        )]);
        for _ in 0..80 {
            render(vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)]);
        }
        assert!(
            reached_last,
            "Tab must scroll through the virtual card grid instead of trapping focus in its first visible row"
        );
        app.backend.shutdown();
    }

    #[test]
    fn accessible_playing_and_queued_copies_target_their_own_context() {
        use crate::model::RowContext;
        use crate::ui::widgets::{TrackRow, track_row};
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("queued-copy");
        let item = app.queue.get().unwrap().currently_playing.clone().unwrap();
        let contexts = [
            RowContext::Uris(Arc::from([item.uri().to_string()])),
            RowContext::Queue,
        ];
        let label = format!("Play {}, {}", item.name(), item.subtitle());
        let mut render = |events| {
            app.actions.clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    for context in &contexts {
                        track_row(
                            ui,
                            &mut app,
                            TrackRow {
                                index: 0,
                                number: Some(1),
                                item: &item,
                                context,
                                show_cover: false,
                                show_album: false,
                                added_at: None,
                                added_by: None,
                                show_added_by: false,
                                show_plays: false,
                                compact: false,
                                thin: false,
                                shift: 0.0,
                                picked: false,
                                picked_songs: &[],
                                picked_positions: &[],
                                position: None,
                            },
                        );
                    }
                },
            );
            output.textures_delta.clear();
            (
                output.platform_output.accesskit_update.unwrap(),
                app.actions.clone(),
            )
        };
        let (tree, _) = render(vec![]);
        let mut rows: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label.as_str()) && node.role() == Role::Button)
            .map(|(id, node)| (*id, node.bounds().unwrap().y0))
            .collect();
        rows.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(
            rows.len(),
            2,
            "the playing song and queued copy need separate controls"
        );
        let (_, actions) = render(vec![accessible_action(
            rows[1].0,
            AccessibleAction::Click,
            None,
        )]);
        assert!(matches!(
            actions.as_slice(),
            [crate::model::Action::PlayFromRow {
                context: RowContext::Queue,
                index: 0,
                ..
            }]
        ));
        let (_, actions) = render(vec![accessible_action(
            rows[0].0,
            AccessibleAction::Click,
            None,
        )]);
        assert!(matches!(
            actions.as_slice(),
            [crate::model::Action::PlayFromRow {
                context: RowContext::Uris(_),
                index: 0,
                ..
            }]
        ));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn the_windows_taskbar_setting_keeps_its_choice_without_closing_settings() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("winamp-taskbar-setting");
        // Skin cards load asynchronously above this switch. Finish the listing
        // before taking an AccessKit node ID so the click uses the same layout.
        app.winamp.refresh_choices(&app.dirs.skins_dir(), &ctx);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !app.winamp.choices_known() {
            app.winamp.poll_choices();
            assert!(
                std::time::Instant::now() < deadline,
                "skin listing timed out"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        if !cfg!(windows) {
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Show the mini player in taskbar"))
            );
        }
        app.demo_windows_controls = true;
        for _ in 0..4 {
            accessible_frame(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let control = accessible_node(&tree, "Show the mini player in taskbar", Role::CheckBox);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                control,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        assert!(!app.settings.winamp_show_taskbar);
        assert!(!app.settings.winamp_window && !app.switch_intent);
        let path = app.dirs.config.join("winamp-taskbar-choice.json");
        app.settings.save(&path);
        app.settings = Settings::load(&path);
        assert!(!app.settings.winamp_show_taskbar);
        app.backend.shutdown();
    }

    /// Linux offers middle-click autoscroll as a switch that starts off and
    /// is saved; Windows always autoscrolls and macOS never does, so neither
    /// shows the row.
    #[test]
    fn the_linux_autoscroll_switch_starts_off_and_is_saved() {
        use egui::accesskit::{Role, Toggled};
        let (ctx, mut app) = accessible_app("autoscroll-setting");
        let text = settings_text(&ctx, &mut app, "Middle-click autoscroll");
        assert_eq!(
            text.iter().any(|text| text == "Appearance"),
            cfg!(target_os = "linux")
        );
        if !cfg!(target_os = "linux") {
            app.backend.shutdown();
            return;
        }
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let control = accessible_node(&tree, "Middle-click autoscroll", Role::CheckBox);
        let toggled = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .find(|(id, _)| *id == control)
                .and_then(|(_, node)| node.toggled())
        };
        assert_eq!(toggled(&tree), Some(Toggled::False));
        assert!(!app.settings.middle_click_autoscroll);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                control,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        assert!(app.settings.middle_click_autoscroll);
        let path = app.dirs.config.join("autoscroll-choice.json");
        app.settings.save(&path);
        app.settings = Settings::load(&path);
        assert!(app.settings.middle_click_autoscroll);
        app.backend.shutdown();
    }

    /// X11 can hide the mini player's taskbar entry, so it gets the same row
    /// and menu item as Windows; Wayland and macOS never show them.
    #[cfg(feature = "demo")]
    #[test]
    fn the_taskbar_setting_follows_the_window_backend() {
        let (ctx, mut app) = accessible_app("x11-taskbar-setting");
        app.taskbar_hiding_supported = true;
        let text = settings_text(&ctx, &mut app, "Show in taskbar");
        assert!(text.iter().any(|text| text == "Mini player"));
        assert!(text.iter().any(|text| text == "Show in taskbar"));

        app.taskbar_hiding_supported = false;
        let text = settings_text(&ctx, &mut app, "Show in taskbar");
        assert_eq!(text.iter().any(|text| text == "Mini player"), cfg!(windows));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn wayland_on_top_setting_is_disabled_and_does_not_look_active() {
        use egui::accesskit::{Role, Toggled};
        let (ctx, mut app) = accessible_app("wayland-on-top");
        app.window_level_supported = false;
        app.settings.winamp_on_top = true;
        app.open(Page::Settings);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let id = accessible_node(&tree, "Always on top", Role::CheckBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert!(node.is_disabled());
        assert_eq!(node.toggled(), Some(Toggled::False));
        assert!(
            app.settings.winamp_on_top,
            "the saved preference is preserved"
        );
        app.backend.shutdown();
    }

    fn frame(ctx: &egui::Context, app: &mut App) {
        frame_events(ctx, app, Vec::new());
    }

    /// Where a line of lyrics was drawn, in a frame of full screen lyrics.
    #[cfg(feature = "milkdrop")]
    fn lyric_at(ctx: &egui::Context, app: &mut App, line: &str) -> egui::Pos2 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == line => {
                    Some(text.pos + text.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("the line is drawn")
    }

    /// A frame at this input time, with what egui hands back.
    #[cfg(feature = "milkdrop")]
    fn timed(
        ctx: &egui::Context,
        app: &mut App,
        time: f64,
        events: Vec<egui::Event>,
    ) -> Vec<String> {
        let (text, _) = timed_output(ctx, app, time, events);
        text
    }

    #[cfg(feature = "milkdrop")]
    fn timed_output(
        ctx: &egui::Context,
        app: &mut App,
        time: f64,
        events: Vec<egui::Event>,
    ) -> (Vec<String>, egui::CursorIcon) {
        let input = egui::RawInput {
            time: Some(time),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();
        let text = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        (text, output.platform_output.cursor_icon)
    }

    #[cfg(feature = "milkdrop")]
    fn immersive_app(name: &str) -> (egui::Context, App) {
        use crate::milkdrop::pane::Picture;
        let (ctx, mut app) = accessible_app(name);
        app.backend.set_offline(true);
        populate(&mut app);
        app.show_lyrics_panel = true;
        app.lyrics_fullscreen = Some(false);
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_following = false;
        app.answer_milkdrop(Picture::Frame(egui::TextureId::default()));
        // With a preset here, nothing is fetched.
        let presets = app.dirs.milkdrop_dir();
        std::fs::create_dir_all(&presets).unwrap();
        std::fs::write(presets.join("test.milk"), "").unwrap();
        (ctx, app)
    }

    /// The cover opens MilkDrop alone; any click brings back just what was
    /// there; the controls come with the mouse and go again.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn the_cover_opens_milkdrop_alone_and_any_click_comes_back() {
        use egui::PointerButton::Primary;
        const LINE: &str = "Streetlights blinking down the river road";
        const BAR: &str = "1:23";
        let (ctx, mut app) = immersive_app("immersive");
        let cover = egui::pos2(288.0, 300.0);
        let mut t = 10.0;
        let mut step = |ctx: &egui::Context, app: &mut App, events| {
            t += 0.1;
            timed_output(ctx, app, t, events)
        };
        let (text, _) = step(&ctx, &mut app, vec![egui::Event::PointerMoved(cover)]);
        assert!(text.iter().any(|text| text == LINE), "lyrics to begin with");
        step(&ctx, &mut app, Vec::new());
        step(&ctx, &mut app, pointer_click(cover, Primary));
        assert!(
            !app.settings.lyrics_milkdrop,
            "the backdrop's memory is safe"
        );
        assert!(app.milkdrop_behind_lyrics(), "MilkDrop comes on");
        step(&ctx, &mut app, Vec::new());
        let (text, cursor) = step(&ctx, &mut app, Vec::new());
        assert!(app.immersive());
        assert!(text.is_empty(), "nothing but the picture: {text:?}");
        assert_eq!(cursor, egui::CursorIcon::None, "and no cursor while idle");

        // The mouse brings the controls over the picture, and they leave.
        let (text, cursor) = step(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(cover + egui::vec2(9.0, 0.0))],
        );
        assert!(text.iter().any(|text| text.contains(BAR)), "{text:?}");
        assert_ne!(cursor, egui::CursorIcon::None);
        let (text, _) = timed_output(&ctx, &mut app, 40.0, Vec::new());
        assert!(text.is_empty(), "gone again: {text:?}");

        // Any click: lyrics again, and the backdrop off as it was.
        let far = egui::pos2(1000.0, 100.0);
        timed(&ctx, &mut app, 41.0, vec![egui::Event::PointerMoved(far)]);
        timed(&ctx, &mut app, 41.1, pointer_click(far, Primary));
        assert!(!app.immersive());
        assert!(!app.milkdrop_behind_lyrics(), "off as it was, not toggled");
        let text = timed(&ctx, &mut app, 41.2, Vec::new());
        assert!(text.iter().any(|text| text == LINE));

        // With the backdrop on, it stays on.
        app.actions.push(Action::ToggleLyricsMilkdrop);
        timed(&ctx, &mut app, 45.0, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 45.1, Vec::new());
        timed(&ctx, &mut app, 45.2, pointer_click(cover, Primary));
        timed(&ctx, &mut app, 45.3, Vec::new());
        timed(&ctx, &mut app, 45.4, Vec::new());
        assert!(app.immersive());
        timed(&ctx, &mut app, 45.5, pointer_click(far, Primary));
        assert!(app.milkdrop_behind_lyrics(), "on as it was");
        assert!(app.settings.lyrics_milkdrop);
        app.actions.push(Action::ToggleLyricsMilkdrop);
        timed(&ctx, &mut app, 45.6, Vec::new());

        // Esc leaves full screen as ever, and the backdrop as it was.
        timed(&ctx, &mut app, 49.8, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 49.9, Vec::new());
        timed(&ctx, &mut app, 50.0, pointer_click(cover, Primary));
        timed(&ctx, &mut app, 50.1, Vec::new());
        timed(&ctx, &mut app, 50.2, Vec::new());
        assert!(app.immersive());
        let esc = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        timed(&ctx, &mut app, 50.3, vec![esc]);
        assert!(app.lyrics_fullscreen.is_none());
        assert!(!app.immersive());
        app.actions.push(Action::SetLyricsFullscreen(true));
        timed(&ctx, &mut app, 50.4, Vec::new());
        assert!(!app.milkdrop_behind_lyrics());
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));

        // V stays a choice of its own: MilkDrop off, and remembered.
        timed(&ctx, &mut app, 54.8, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 54.9, Vec::new());
        timed(&ctx, &mut app, 55.0, pointer_click(cover, Primary));
        timed(&ctx, &mut app, 55.1, Vec::new());
        timed(&ctx, &mut app, 55.2, Vec::new());
        assert!(app.immersive());
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        timed(&ctx, &mut app, 55.3, vec![key(egui::Key::N)]);
        assert!(app.immersive(), "N changes the preset and nothing else");
        timed(&ctx, &mut app, 55.4, vec![key(egui::Key::V)]);
        assert!(!app.immersive());
        assert!(!app.milkdrop_behind_lyrics(), "V is the backdrop's own key");
        app.backend.shutdown();
    }

    /// With no MilkDrop, or no art to click, nothing changes.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn the_cover_changes_nothing_without_milkdrop_or_art() {
        use crate::milkdrop::pane::Picture;
        use egui::PointerButton::Primary;
        let (ctx, mut app) = immersive_app("immersive-none");
        app.answer_milkdrop(Picture::None);
        let cover = egui::pos2(288.0, 300.0);
        timed(&ctx, &mut app, 10.0, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 10.1, Vec::new());
        timed(&ctx, &mut app, 10.2, pointer_click(cover, Primary));
        for frame in 0..4 {
            timed(&ctx, &mut app, 10.3 + f64::from(frame) / 10.0, Vec::new());
        }
        assert!(!app.immersive());
        assert!(!app.milkdrop_behind_lyrics(), "and the backdrop as it was");

        let (ctx, mut app) = immersive_app("immersive-no-art");
        if let Some(remote) = &mut app.remote
            && let Some(PlayableItem::Track(track)) = &mut remote.state.item
        {
            track.album = None;
        }
        timed(&ctx, &mut app, 10.0, vec![egui::Event::PointerMoved(cover)]);
        timed(&ctx, &mut app, 10.1, Vec::new());
        timed(&ctx, &mut app, 10.2, pointer_click(cover, Primary));
        timed(&ctx, &mut app, 10.3, Vec::new());
        timed(&ctx, &mut app, 10.4, Vec::new());
        assert!(!app.immersive());
        app.backend.shutdown();
    }

    /// A click on nothing in full screen lyrics is the backdrop's switch, and
    /// nothing else that happens there touches it.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn only_a_click_on_nothing_switches_the_lyrics_backdrop() {
        use egui::PointerButton::Primary;
        let (ctx, mut app) = accessible_app("lyrics-backdrop-click");
        app.backend.set_offline(true);
        populate(&mut app);
        app.show_lyrics_panel = true;
        app.lyrics_fullscreen = Some(false);
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_following = false;
        let empty = egui::pos2(20.0, 400.0);
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        assert!(!app.milkdrop_behind_lyrics(), "the art by default");

        // Far enough apart in time that no two make a double click.
        let run = |ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>| {
            let time = ctx.input(|input| input.time) + 2.0;
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
            output.textures_delta.clear();
        };
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(empty)]);
        run(&ctx, &mut app, pointer_click(empty, Primary));
        assert!(app.milkdrop_behind_lyrics(), "a click turns it on");
        assert!(app.settings.lyrics_milkdrop, "remembered as V is");
        run(&ctx, &mut app, Vec::new());
        run(&ctx, &mut app, pointer_click(empty, Primary));
        assert!(!app.milkdrop_behind_lyrics(), "and off");
        run(&ctx, &mut app, Vec::new());

        // A drag is no click.
        let press = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let far = egui::pos2(160.0, 400.0);
        run(&ctx, &mut app, vec![press(empty, true)]);
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(far)]);
        run(&ctx, &mut app, vec![press(far, false)]);
        assert!(!app.milkdrop_behind_lyrics(), "dragged, not clicked");

        // A synced line still seeks and a plain one does nothing; neither
        // reaches the backdrop.
        let line = lyric_at(&ctx, &mut app, "Streetlights blinking down the river road");
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(line)]);
        run(&ctx, &mut app, pointer_click(line, Primary));
        assert!(!app.milkdrop_behind_lyrics(), "a timed line");
        if let Loadable::Loaded(Some(lyrics)) = &mut app.lyrics {
            lyrics.synced = false;
        }
        app.lyrics_following = false;
        run(&ctx, &mut app, Vec::new());
        let line = lyric_at(&ctx, &mut app, "Streetlights blinking down the river road");
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(line)]);
        run(&ctx, &mut app, pointer_click(line, Primary));
        assert!(!app.milkdrop_behind_lyrics(), "an untimed line");

        // A double click is two clicks, back where it started, and leaves
        // nothing: full screen has no double click of its own.
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(empty)]);
        frame_clicks_close_together(&ctx, &mut app, empty);
        assert!(app.lyrics_fullscreen.is_some());
        assert!(!app.milkdrop_behind_lyrics(), "off, on, off");

        // The bar's button is a control: it leaves and comes back, and the
        // backdrop stays out of it.
        let button = egui::pos2(1280.0 - 16.0 - 15.0, 800.0 - 45.0);
        run(&ctx, &mut app, vec![egui::Event::PointerMoved(button)]);
        run(&ctx, &mut app, pointer_click(button, Primary));
        assert!(app.lyrics_fullscreen.is_none(), "the button leaves");
        assert!(!app.settings.lyrics_milkdrop);
        run(&ctx, &mut app, Vec::new());
        run(&ctx, &mut app, Vec::new());
        run(&ctx, &mut app, pointer_click(button, Primary));
        assert!(app.lyrics_fullscreen.is_some(), "and enters");
        assert!(!app.settings.lyrics_milkdrop);
    }

    #[cfg(feature = "milkdrop")]
    fn frame_clicks_close_together(ctx: &egui::Context, app: &mut App, at: egui::Pos2) {
        let start = ctx.input(|input| input.time) + 2.0;
        for step in 0..4 {
            let input = egui::RawInput {
                time: Some(start + f64::from(step) * 0.1),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events: if step % 2 == 0 {
                    pointer_click(at, egui::PointerButton::Primary)
                } else {
                    Vec::new()
                },
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
            output.textures_delta.clear();
        }
    }

    #[test]
    fn an_idle_sonos_in_the_picker_transfers_instead_of_authorizing() {
        for palette in [
            crate::theme::Palette::dark(),
            crate::theme::Palette::light(),
        ] {
            let (ctx, mut app) = accessible_app("sonos-device-picker");
            app.backend.set_offline(true);
            app.palette = palette;
            app.local_ready = true;
            sonos_devices(&mut app, false);
            app.devices.clear();
            let draw = |app: &mut App, events: Vec<egui::Event>| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 620.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |_| crate::ui::devices::popup(app, &ctx),
                );
                output.textures_delta.clear();
                output
            };
            draw(&mut app, Vec::new());
            let output = draw(&mut app, Vec::new());
            let labels = menu_text(&output);
            assert_eq!(
                labels.iter().filter(|(text, _)| text == "Office").count(),
                1
            );
            let office = labels.iter().find(|(text, _)| text == "Office").unwrap().1;
            app.actions.clear();
            draw(
                &mut app,
                pointer_click(office.center(), egui::PointerButton::Primary),
            );
            assert!(app.actions.iter().any(
                |action| matches!(action, crate::model::Action::Transfer(id) if id == "office")
            ));
            assert!(
                !app.actions
                    .iter()
                    .any(|action| matches!(action, crate::model::Action::ActivateReceiver(_)))
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn a_long_device_list_stays_in_the_window_and_scrolls_to_the_last_speaker() {
        let (ctx, mut app) = accessible_app("long-device-list");
        app.backend.set_offline(true);
        app.show_devices = true;
        app.local_ready = true;
        app.receivers.clear();
        app.devices = (0..40)
            .map(|index| Device {
                id: Some(format!("speaker-{index}")),
                name: format!("Speaker {index:02}"),
                kind: "speaker".into(),
                ..Default::default()
            })
            .collect();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(760.0, 620.0));
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique(crate::ui::devices::BUTTON_RECT_ID),
                egui::Rect::from_min_size(egui::pos2(680.0, 580.0), egui::vec2(32.0, 32.0)),
            )
        });
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |_| crate::ui::devices::popup(app, &ctx),
            );
            output.textures_delta.clear();
            output
        };
        // Open with only this computer, then let device discovery fill the list.
        let discovered = std::mem::take(&mut app.devices);
        draw(&mut app, vec![]);
        draw(&mut app, vec![]);
        app.devices = discovered;
        draw(&mut app, vec![]);
        let output = draw(&mut app, vec![]);
        let visible_speakers = output
            .shapes
            .iter()
            .filter(|shape| {
                matches!(&shape.shape, egui::epaint::Shape::Text(text)
                    if text.galley.job.text.starts_with("Speaker ")
                        && shape.clip_rect.contains_rect(text.visual_bounding_rect()))
            })
            .count();
        assert!(
            visible_speakers >= 5,
            "show several devices before scrolling, found {visible_speakers}"
        );
        let popup = egui::AreaState::load(&ctx, egui::Id::unique("devices-popup"))
            .unwrap()
            .rect();
        assert!(screen.contains_rect(popup), "the popup must fit: {popup:?}");
        let cursor = popup.center();
        draw(
            &mut app,
            vec![
                egui::Event::PointerMoved(cursor),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -10_000.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                },
            ],
        );
        let mut found = None;
        for _ in 0..30 {
            let output = draw(&mut app, vec![]);
            for shape in output.shapes {
                if let egui::epaint::Shape::Text(text) = shape.shape
                    && text.galley.job.text == "Speaker 39"
                    && shape.clip_rect.contains_rect(text.visual_bounding_rect())
                {
                    found = Some(text.visual_bounding_rect().center());
                }
            }
        }
        let last = found.expect("scrolling reaches the last speaker");
        app.actions.clear();
        draw(&mut app, pointer_click(last, egui::PointerButton::Primary));
        assert!(app.actions.iter().any(
            |action| matches!(action, crate::model::Action::Transfer(id) if id == "speaker-39")
        ));
        app.devices.clear();
        draw(&mut app, vec![]);
        draw(&mut app, vec![]);
        let popup = egui::AreaState::load(&ctx, egui::Id::unique("devices-popup"))
            .unwrap()
            .rect();
        assert!(
            popup.height() < 160.0,
            "a list with only this computer should shrink to fit: {popup:?}"
        );
        app.backend.shutdown();
    }

    #[test]
    fn playlist_filter_preserves_edit_permissions_and_keyboard_selection() {
        use egui::accesskit::Role;
        for count in [1, 2] {
            let (ctx, mut app) = accessible_app(&format!("playlist-filter-{count}"));
            app.backend.set_offline(true);
            let owner = app.user_id().unwrap().to_string();
            let make = |id: &str, name: &str, owned: bool, collaborative| Playlist {
                id: id.into(),
                uri: format!("spotify:playlist:{id}"),
                name: name.into(),
                owner: crate::api::models::Owner {
                    id: Some(if owned {
                        owner.clone()
                    } else {
                        "another-user".into()
                    }),
                    ..Default::default()
                },
                collaborative,
                ..Default::default()
            };
            app.library.playlists = Loadable::Loaded(vec![
                make("readonly", "Night locked", false, false),
                make("owned", "Night drive", true, false),
                make("shared", "Night together", false, true),
                make("day", "Daylight", true, false),
            ]);
            let items: Vec<_> = (0..count).map(|i| PlayableItem::from(track(i))).collect();
            let mut query = String::new();
            let draw = |app: &mut App, query: &mut String, focus: bool, events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 620.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let field =
                            crate::ui::widgets::playlist_picker(ui, app, &items, query, None);
                        if focus {
                            field.request_focus();
                        }
                    },
                );
                output.textures_delta.clear();
                output
            };
            draw(&mut app, &mut query, true, vec![]);
            let output = draw(
                &mut app,
                &mut query,
                false,
                vec![egui::Event::Text("  NiGhT  ".into())],
            );
            assert_eq!(query, "  NiGhT  ");
            let tree = output.platform_output.accesskit_update.unwrap();
            for name in ["Night locked", "Daylight"] {
                assert!(
                    !tree
                        .nodes
                        .iter()
                        .any(|(_, node)| node.label() == Some(name)),
                    "{name} must not be offered"
                );
            }
            let owned = accessible_node(&tree, "Night drive", Role::Button);
            accessible_node(&tree, "Night together", Role::Button);
            let mut reached = false;
            for _ in 0..6 {
                let output = draw(
                    &mut app,
                    &mut query,
                    false,
                    vec![keyboard(egui::Key::Tab, egui::Modifiers::NONE)],
                );
                if output.platform_output.accesskit_update.unwrap().focus == owned {
                    reached = true;
                    break;
                }
            }
            assert!(
                reached,
                "Tab must reach the filtered playlist from the search field"
            );
            app.actions.clear();
            draw(
                &mut app,
                &mut query,
                false,
                vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
            );
            assert!(
                matches!(app.actions.as_slice(), [crate::model::Action::AddToPlaylist { playlist_id, items: selected, .. }] if playlist_id == "owned" && selected == &items)
            );
            query = "no such playlist".into();
            let output = draw(&mut app, &mut query, false, vec![]);
            let tree = output.platform_output.accesskit_update.unwrap();
            accessible_node(&tree, "New playlist", Role::Button);
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::epaint::Shape::Text(text) if text.galley.job.text == "No matching playlists")));
            app.backend.shutdown();
        }
    }

    /// Typing in the playlist filter chooses the first match, so Enter adds
    /// to it at once; Up and Down move the choice first.
    #[test]
    fn typing_in_the_playlist_filter_chooses_the_first_match() {
        let (ctx, mut app) = accessible_app("playlist-filter-choice");
        app.backend.set_offline(true);
        let owner = app.user_id().unwrap().to_string();
        let make = |id: &str, name: &str| Playlist {
            id: id.into(),
            uri: format!("spotify:playlist:{id}"),
            name: name.into(),
            owner: crate::api::models::Owner {
                id: Some(owner.clone()),
                ..Default::default()
            },
            ..Default::default()
        };
        app.library.playlists = Loadable::Loaded(vec![
            make("drive", "Night drive"),
            make("day", "Daylight"),
            make("walk", "Night walk"),
            make("owls", "Night owls"),
        ]);
        let items = vec![PlayableItem::from(track(0))];
        let draw = |app: &mut App, query: &mut String, focus: bool, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let field = crate::ui::widgets::playlist_picker(ui, app, &items, query, None);
                    if focus {
                        field.request_focus();
                    }
                },
            );
            output.textures_delta.clear();
        };
        let added = |app: &App| match app.actions.as_slice() {
            [crate::model::Action::AddToPlaylist { playlist_id, .. }] => Some(playlist_id.clone()),
            [] => None,
            other => panic!("expected one addition, got {other:?}"),
        };
        let key = |key| vec![keyboard(key, egui::Modifiers::NONE)];

        // #given the filter has focus
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);

        // #when a filter is typed and Enter pressed
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text("night".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then the first match is added
        assert_eq!(added(&app).as_deref(), Some("drive"));

        // #when Down moves the choice twice and Up once, past both ends
        app.actions.clear();
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text("night".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::ArrowUp));
        for _ in 0..3 {
            draw(&mut app, &mut query, false, key(egui::Key::ArrowDown));
        }
        draw(&mut app, &mut query, false, key(egui::Key::ArrowUp));
        assert_eq!(query, "night", "the arrows do not edit the filter");
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then the choice it reached is added
        assert_eq!(added(&app).as_deref(), Some("walk"));

        // #when the filter changes after a choice was moved
        app.actions.clear();
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text("night".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::ArrowDown));
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text(" o".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then the choice starts again at the first match
        assert_eq!(added(&app).as_deref(), Some("owls"));

        // A refresh can change the order between a keystroke and Enter.
        app.actions.clear();
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text("night".into())],
        );
        draw(&mut app, &mut query, false, key(egui::Key::ArrowDown));
        app.library.playlists.get_mut().unwrap().swap(0, 2);
        draw(&mut app, &mut query, false, key(egui::Key::Enter));
        assert_eq!(
            added(&app).as_deref(),
            Some("walk"),
            "keep the chosen playlist after a reorder"
        );

        // A different playlist taking the same position is not a substitute.
        app.actions.clear();
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);
        draw(
            &mut app,
            &mut query,
            false,
            vec![egui::Event::Text("night".into())],
        );
        app.library.playlists.get_mut().unwrap().remove(0);
        draw(&mut app, &mut query, false, key(egui::Key::Enter));
        assert_eq!(added(&app), None, "a removed playlist cancels the choice");
        draw(&mut app, &mut query, true, key(egui::Key::ArrowDown));
        draw(&mut app, &mut query, false, key(egui::Key::Enter));
        assert_eq!(added(&app).as_deref(), Some("drive"));

        // #when Enter is pressed with nothing typed
        app.actions.clear();
        let mut query = String::new();
        draw(&mut app, &mut query, true, vec![]);
        draw(&mut app, &mut query, false, key(egui::Key::Enter));

        // #then nothing is chosen for the listener
        assert_eq!(added(&app), None);
        app.backend.shutdown();
    }

    /// In the heart's checklist a click checks a playlist instead of adding
    /// to it, a playlist holding the song starts checked, one not read in
    /// full is marked as unknown rather than lacking it, and Done adds to
    /// the newly checked and takes the song out of the unchecked.
    #[test]
    fn the_heart_checklist_adds_and_removes_only_on_done() {
        use crate::ui::widgets::Mark;
        use egui::accesskit::{Action as AccessibleAction, Role};

        let (ctx, mut app) = accessible_app("playlist-checklist");
        app.backend.set_offline(true);
        let owner = app.user_id().unwrap().to_string();
        let make = |id: &str, name: &str| Playlist {
            id: id.into(),
            uri: format!("spotify:playlist:{id}"),
            name: name.into(),
            owner: crate::api::models::Owner {
                id: Some(owner.clone()),
                ..Default::default()
            },
            ..Default::default()
        };
        app.library.playlists =
            Loadable::Loaded(vec![make("drive", "Night drive"), make("day", "Daylight")]);
        let item = PlayableItem::from(track(0));
        app.playlist_pages.insert(
            "day".into(),
            PlaylistPage {
                local_additions: [item.uri().to_string()].into(),
                ..PlaylistPage::default()
            },
        );
        let items = vec![item.clone()];
        let mut checks = crate::ui::widgets::PlaylistChecks::new(&app, &item);
        assert_eq!(checks.mark("drive"), Mark::Unknown, "never read");
        let mut query = String::new();
        let mut draw = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::playlist_picker(
                        ui,
                        app,
                        &items,
                        &mut query,
                        Some(&mut checks),
                    );
                },
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let tree = draw(&mut app, vec![]);
        let checked = |tree: &egui::accesskit::TreeUpdate, name: &str| {
            let id = accessible_node(tree, name, Role::CheckBox);
            let node = &tree.nodes.iter().find(|(node, _)| *node == id).unwrap().1;
            node.toggled() == Some(egui::accesskit::Toggled::True)
        };
        assert!(checked(&tree, "Liked Songs"));
        assert!(checked(&tree, "Daylight"), "it holds the song");
        assert!(!checked(&tree, "Night drive"));

        for name in ["Night drive", "Daylight"] {
            let row = accessible_node(&tree, name, Role::CheckBox);
            draw(
                &mut app,
                vec![accessible_action(row, AccessibleAction::Click, None)],
            );
        }
        let tree = draw(&mut app, vec![]);
        assert!(checked(&tree, "Night drive"));
        assert!(!checked(&tree, "Daylight"));
        assert!(app.actions.is_empty(), "nothing changes before Done");

        let changes = checks.changes(&app, &item);
        assert!(matches!(
            changes,
            Some(crate::model::Action::UpdatePlaylists { item: changed, add, remove })
                if changed.uri() == item.uri()
                    && add == [("drive".to_string(), "Night drive".to_string())]
                    && remove == ["day"]
        ));

        app.playlist_pages.insert(
            "drive".into(),
            PlaylistPage {
                items: PagedList {
                    loaded_once: true,
                    next_offset: None,
                    ..Default::default()
                },
                ..PlaylistPage::default()
            },
        );
        let checks = crate::ui::widgets::PlaylistChecks::new(&app, &item);
        assert_eq!(checks.mark("drive"), Mark::Unchecked, "all rows read");
        app.backend.shutdown();
    }

    /// The player bar's heart applies its checks on Done, asking about each
    /// playlist it adds to, and a click outside drops them unapplied.
    #[test]
    fn the_hearts_done_applies_its_checks_and_a_click_outside_drops_them() {
        use crate::backend::ApiRequest;
        use egui::accesskit::{Action as AccessibleAction, Role};

        let (ctx, mut app) = accessible_app("heart-checklist-done");
        app.backend.set_offline(true);
        let owner = app.user_id().unwrap().to_string();
        let make = |id: &str, name: &str| Playlist {
            id: id.into(),
            uri: format!("spotify:playlist:{id}"),
            name: name.into(),
            owner: crate::api::models::Owner {
                id: Some(owner.clone()),
                ..Default::default()
            },
            ..Default::default()
        };
        app.library.playlists =
            Loadable::Loaded(vec![make("drive", "Night drive"), make("day", "Daylight")]);
        let click = |app: &mut App, label: &str, role: Role| {
            let tree = accessible_frame(&ctx, app, vec![]);
            let node = accessible_node(&tree, label, role);
            accessible_frame(
                &ctx,
                app,
                vec![accessible_action(node, AccessibleAction::Click, None)],
            );
            // A menu's first frame only measures it.
            accessible_frame(&ctx, app, vec![]);
        };
        // Neither playlist was read in full, so both are checks to make.
        let check_both = |app: &mut App| {
            click(app, "Add to playlist", Role::Button);
            click(app, "Night drive", Role::CheckBox);
            click(app, "Daylight", Role::CheckBox);
        };
        let asked = |app: &App| -> Vec<String> {
            app.backend
                .take_playlist_add_requests()
                .into_iter()
                .filter_map(|request| match request {
                    ApiRequest::CheckPlaylistDuplicates { playlist_id, .. } => Some(playlist_id),
                    _ => None,
                })
                .collect()
        };
        accessible_frame(&ctx, &mut app, vec![]);
        let now = app.now_playing().unwrap().uri;
        assert_eq!(app.is_saved(&now), Some(true));

        check_both(&mut app);
        // The margin at the bar's left edge, beside the cover.
        let outside = egui::pos2(6.0, 796.0);
        // Pressed and released in one frame, as a quick click arrives.
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(outside, egui::PointerButton::Primary),
        );
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(!egui::Popup::is_any_open(&ctx), "a click outside closes it");
        assert!(asked(&app).is_empty(), "a click outside changes nothing");

        // Kept checks would uncheck both here, and Done would ask nothing.
        check_both(&mut app);
        click(&mut app, "Done", Role::Button);
        assert_eq!(asked(&app), ["drive", "day"]);
        assert_eq!(app.is_saved(&now), Some(true), "it stays liked");
        app.backend.shutdown();
    }

    #[test]
    fn play_next_menus_queue_the_chosen_rows_only_for_local_playback() {
        for multiple in [false, true] {
            for local in [false, true] {
                let (ctx, mut app) = accessible_app(&format!("play-next-{multiple}-{local}"));
                let queued = seed_queued_songs(&mut app);
                if !local {
                    app.local.playback = crate::player::Playback::Stopped;
                    app.local_ready = false;
                }
                let songs: Vec<_> = if multiple { vec![2, 1, 2] } else { vec![2] }
                    .into_iter()
                    .map(|index| PlayableItem::from(track(index)))
                    .collect();
                let draw = |app: &mut App, events| {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(760.0, 620.0),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            if multiple {
                                crate::ui::widgets::open_menu(ui, |ui| {
                                    crate::ui::widgets::picked_menu(ui, app, &songs, &[], None)
                                });
                            } else {
                                crate::ui::widgets::open_menu(ui, |ui| {
                                    crate::ui::widgets::item_menu(ui, app, &songs[0], None, None)
                                });
                            }
                        },
                    );
                    output.textures_delta.clear();
                    output
                };
                draw(&mut app, vec![]);
                let output = draw(&mut app, vec![]);
                let node = output
                    .platform_output
                    .accesskit_update
                    .as_ref()
                    .unwrap()
                    .nodes
                    .iter()
                    .find(|(_, node)| node.label() == Some("Play next"))
                    .expect("Play next is present in both song menus")
                    .1
                    .clone();
                assert_eq!(node.is_disabled(), !local);
                let bounds = node.bounds().unwrap();
                let pos = egui::pos2(
                    (bounds.x0 + 20.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                );
                app.actions.clear();
                draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
                assert_eq!(app.manual_queue, queued, "drawing only emits an action");
                if local {
                    let actions = std::mem::take(&mut app.actions);
                    assert!(
                        matches!(actions.as_slice(), [Action::PlayNext { items }] if items == &songs)
                    );
                    for action in actions {
                        app.apply(action, &ctx);
                    }
                    let expected: Vec<_> = songs
                        .iter()
                        .map(|item| item.uri().to_string())
                        .chain(queued)
                        .collect();
                    assert_eq!(app.manual_queue, expected);
                } else {
                    assert!(
                        app.actions.is_empty(),
                        "a disabled entry must not append remotely"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn playlist_submenu_keeps_typing_and_resets_after_the_parent_closes() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("playlist-submenu");
        app.backend.set_offline(true);
        let songs = vec![PlayableItem::from(track(0))];
        let draw = |app: &mut App, show_parent: bool, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    if show_parent {
                        crate::ui::widgets::open_menu(ui, |ui| {
                            crate::ui::widgets::picked_menu(ui, app, &songs, &[], None)
                        });
                    }
                },
            );
            output.textures_delta.clear();
            output
        };
        // A menu's first frame only measures it.
        draw(&mut app, true, vec![]);
        let tree = draw(&mut app, true, vec![])
            .platform_output
            .accesskit_update
            .unwrap();
        let add = accessible_node(&tree, "Add to playlist", Role::Button);
        let open = || vec![accessible_action(add, Action::Click, None)];
        draw(&mut app, true, open());
        draw(&mut app, true, vec![]);
        let tree = draw(&mut app, true, vec![egui::Event::Text("night".into())])
            .platform_output
            .accesskit_update
            .unwrap();
        assert!(egui::Popup::is_any_open(&ctx));
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.value() == Some("night"))
        );
        accessible_node(&tree, "Late night focus", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Sunday morning"))
        );
        // Escape goes one step at a time, as fastframe-ui's menus do: out
        // of the filter field, then out of the submenu, then out of the
        // menu it opened from.
        for _ in 0..3 {
            assert!(egui::Popup::is_any_open(&ctx));
            draw(
                &mut app,
                true,
                vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
            );
        }
        assert!(!egui::Popup::is_any_open(&ctx));
        // A closed outer context menu no longer draws its submenu at all.
        draw(&mut app, false, vec![]);
        // Open the menu again (Escape closed it), measured first.
        egui::Popup::open_id(&ctx, egui::Id::unique("spotifast-test-menu"));
        draw(&mut app, true, vec![]);
        draw(&mut app, true, vec![]);
        draw(&mut app, true, open());
        draw(&mut app, true, vec![]);
        let tree = draw(&mut app, true, vec![])
            .platform_output
            .accesskit_update
            .unwrap();
        accessible_node(&tree, "Sunday morning", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.value() == Some("night"))
        );
        app.backend.shutdown();
    }

    #[test]
    fn playlist_submenu_stays_open_for_a_click_in_its_filter_and_grows_back_when_cleared() {
        use egui::accesskit::{Action, Role};
        let (ctx, mut app) = accessible_app("playlist-submenu-click");
        app.backend.set_offline(true);
        let songs = vec![PlayableItem::from(track(0))];
        let draw = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::open_menu(ui, |ui| {
                        crate::ui::widgets::picked_menu(ui, app, &songs, &[], None)
                    });
                },
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        // A menu's first frame only measures it.
        draw(&mut app, vec![]);
        let tree = draw(&mut app, vec![]);
        let add = accessible_node(&tree, "Add to playlist", Role::Button);
        draw(&mut app, vec![accessible_action(add, Action::Click, None)]);
        draw(&mut app, vec![]);
        let tree = draw(&mut app, vec![]);
        let field = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Filter playlists"))
            .and_then(|(_, node)| node.bounds())
            .expect("the playlist filter");
        let center = egui::pos2(
            ((field.x0 + field.x1) / 2.0) as f32,
            ((field.y0 + field.y1) / 2.0) as f32,
        );
        let height = || {
            let layer = ctx.layer_id_at(center).expect("the submenu's layer");
            ctx.memory(|memory| memory.area_rect(layer.id))
                .expect("the submenu's area")
                .height()
        };
        let full = height();

        // #when the filter field is clicked
        draw(
            &mut app,
            pointer_click(center, egui::PointerButton::Primary),
        );
        let tree = draw(&mut app, vec![]);

        // #then the submenu stays open with every playlist
        assert!(egui::Popup::is_any_open(&ctx));
        accessible_node(&tree, "Sunday morning", Role::Button);

        // #when a filter narrows the list and is then cleared
        draw(&mut app, vec![egui::Event::Text("night".into())]);
        draw(&mut app, vec![]);
        assert!(height() < full, "the filter shrinks the submenu");
        draw(
            &mut app,
            vec![keyboard(egui::Key::Backspace, egui::Modifiers::NONE); 5],
        );
        draw(&mut app, vec![]);
        draw(&mut app, vec![]);

        // #then the submenu grows back to its full height
        assert_eq!(height(), full);
        app.backend.shutdown();
    }

    #[test]
    fn an_empty_search_half_is_not_reported_as_no_results_while_the_other_waits_or_fails() {
        let (ctx, mut app) = accessible_app("partial-search-status");
        app.search.committed = "new query".into();
        app.search.results = Loadable::Loaded(Default::default());
        for pending in [true, false] {
            app.search.catalogue_pending = pending;
            app.search.error = (!pending).then(|| "Search: network error".into());
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            assert!(!text.iter().any(|(label, _)| label.contains("No results")));
            if !pending {
                assert!(
                    text.iter()
                        .any(|(label, _)| label.contains("network error"))
                );
            }
        }
        app.backend.shutdown();
    }

    /// Compare warm UI frames with the same visible rows and a different
    /// number of offscreen episodes. Timing is diagnostic, never a CI limit.
    #[test]
    fn episode_lists_keep_the_same_visible_rows_with_large_libraries() {
        let (ctx, mut app) = accessible_app("episode-rows");
        app.remote.as_mut().unwrap().state.is_playing = false;
        for show in [false, true] {
            let draw: fn(&mut App, &mut egui::Ui) = if show {
                |app, ui| crate::ui::show::show(app, ui, "sh0")
            } else {
                |app, ui| crate::ui::library::show(app, ui, Page::Episodes)
            };
            let mut reference = None;
            for count in [50, 5_000] {
                let episodes = (0..count).map(|i| {
                    let mut row = episode(i % 20, 0);
                    row.name = format!("Fixture episode {i}");
                    row.uri = format!("spotify:episode:test{i}");
                    row.id = format!("test{i}");
                    row
                });
                if show {
                    app.show_pages.get_mut("sh0").unwrap().episodes.items = episodes.collect();
                } else {
                    app.library.episodes.items = episodes
                        .map(|episode| SavedEpisode {
                            added_at: None,
                            episode,
                        })
                        .collect();
                }
                let mut times = Vec::new();
                for pass in 0..13 {
                    let start = std::time::Instant::now();
                    let painted =
                        view_frame_sized(&ctx, &mut app, vec![], draw, egui::vec2(820.0, 960.0));
                    if pass < 2 {
                        continue;
                    }
                    times.push(start.elapsed().as_micros());
                    let titles: Vec<_> = painted
                        .into_iter()
                        .filter(|(s, _)| s.starts_with("Fixture episode "))
                        .collect();
                    assert!((1..=8).contains(&titles.len()), "{show} {count} {titles:?}");
                    assert_eq!(reference.get_or_insert_with(|| titles.clone()), &titles);
                }
                times.sort_unstable();
                eprintln!(
                    "{} with {count} episodes, median {} us",
                    if show { "Show" } else { "Saved" },
                    times[5]
                );
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn episode_buttons_keep_their_own_actions_and_saved_state() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("episode-row-controls");
        app.locale = crate::i18n::Locale::English;
        let mut item = app.library.episodes.items[1].episode.clone();
        let draw = |app: &mut App, item: &Episode, width, events| {
            app.actions.clear();
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::show::episode_row(app, ui, item, None),
            );
            out.textures_delta.clear();
            out.platform_output.accesskit_update.unwrap()
        };
        let center = |tree: &egui::accesskit::TreeUpdate, name: &str| {
            let id = accessible_node(tree, name, Role::Button);
            let b = tree
                .nodes
                .iter()
                .find(|(node, _)| *node == id)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
        };
        for width in [200.0, 280.0, 304.0, 436.0, 820.0] {
            let tree = draw(&mut app, &item, width, vec![]);
            let play = center(&tree, &format!("Play {}", item.name));
            let more = center(&tree, &format!("More · {}", item.name));
            assert!(play.x >= 16.0 && more.x <= width - 16.0 && more.x - play.x > 32.0);
            draw(
                &mut app,
                &item,
                width,
                pointer_click(play, egui::PointerButton::Primary),
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::PlayEpisode { uri, resume_ms: Some(600_000) }] if uri == &item.uri)
            );
        }
        let menu = |app: &mut App, item: &Episode| {
            let tree = draw(app, item, 820.0, vec![]);
            let more = center(&tree, &format!("More · {}", item.name));
            draw(
                app,
                item,
                820.0,
                pointer_click(more, egui::PointerButton::Primary),
            );
            draw(app, item, 820.0, vec![])
        };
        let open = menu(&mut app, &item);
        assert!(
            !open
                .nodes
                .iter()
                .any(|(_, n)| n.label() == Some("Save episode"))
        );
        let remove = center(&open, "Remove from Your Library");
        draw(
            &mut app,
            &item,
            820.0,
            pointer_click(remove, egui::PointerButton::Primary),
        );
        assert!(matches!(app.actions.as_slice(), [Action::ToggleSaved(uri)] if uri == &item.uri));
        app.saved.insert(item.uri.clone(), false);
        let open = menu(&mut app, &item);
        accessible_node(&open, "Save episode", Role::Button);
        item.uri = "spotify:episode:other".into();
        let switched = draw(&mut app, &item, 820.0, vec![]);
        assert!(
            !switched
                .nodes
                .iter()
                .any(|(_, n)| n.label() == Some("Save episode"))
        );
        assert!(app.actions.is_empty());
        app.backend.shutdown();
    }

    #[test]
    fn browse_categories_replace_unrelated_search_filters() {
        let (ctx, mut app) = accessible_app("browse-category-filter");
        app.open(Page::Search);
        app.search.committed.clear();
        app.search.query.clear();
        app.locale = crate::i18n::Locale::English;
        app.search.filter = SearchFilter::Albums;
        for (category, query, filter) in [
            ("Podcasts", "podcast", SearchFilter::Podcasts),
            ("Rock", "rock", SearchFilter::All),
        ] {
            let draw = crate::ui::search::show;
            let painted = view_frame(&ctx, &mut app, vec![], draw);
            let point = sidebar_text(&painted, category).center();
            app.actions.clear();
            view_frame(
                &ctx,
                &mut app,
                pointer_click(point, egui::PointerButton::Primary),
                draw,
            );
            for action in std::mem::take(&mut app.actions) {
                app.apply(action, &ctx);
            }
            assert_eq!(app.search.committed, query);
            assert_eq!(app.search.filter, filter, "{category}");
            app.search.query.clear();
            app.search.committed.clear();
        }
        app.backend.shutdown();
    }

    #[test]
    fn narrow_search_browse_keeps_queries_and_category_buttons_accessible() {
        use crate::i18n::Locale;
        use egui::accesskit::Role;

        let (ctx, mut app) = accessible_app("search-browse-layout");
        app.backend.set_offline(true);
        app.search.committed.clear();
        app.search.query.clear();
        let long = "A long query • Длинный запрос ".repeat(9);
        app.settings.search_history = vec![long.clone(), "Rework".into()];
        for (locale, music, remove) in [
            (Locale::Russian, "Музыка", "Удалить"),
            (Locale::English, "Music", "Remove"),
        ] {
            app.locale = locale;
            for palette in [
                crate::theme::Palette::dark(),
                crate::theme::Palette::light(),
            ] {
                app.palette = palette;
                crate::theme::apply(&ctx, &palette);
                for width in [200.0, 240.0, 304.0, 346.0, 520.0, 760.0, 1280.0, 3840.0] {
                    let frame = |app: &mut App, events| {
                        let screen =
                            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 3200.0));
                        ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                events,
                                ..Default::default()
                            },
                            |ui| {
                                crate::ui::search::show(app, ui);
                                assert!(
                                    ui.min_rect().right() <= width + 0.5,
                                    "search at {width}: {:?}",
                                    ui.min_rect()
                                );
                            },
                        )
                    };
                    let mut out = frame(&mut app, vec![]);
                    out.textures_delta.clear();
                    let tree = out.platform_output.accesskit_update.unwrap();
                    accessible_node(&tree, &long, Role::Button);
                    accessible_node(&tree, &format!("{remove} {long}"), Role::Button);
                    let id = accessible_node(&tree, music, Role::Button);
                    let rect = tree
                        .nodes
                        .iter()
                        .find(|(node, _)| *node == id)
                        .unwrap()
                        .1
                        .bounds()
                        .unwrap();
                    let center = egui::pos2(
                        ((rect.x0 + rect.x1) * 0.5) as f32,
                        ((rect.y0 + rect.y1) * 0.5) as f32,
                    );
                    app.actions.clear();
                    frame(
                        &mut app,
                        pointer_click(center, egui::PointerButton::Primary),
                    )
                    .textures_delta
                    .clear();
                    assert!(matches!(app.actions.as_slice(), [Action::Search(q)] if q == "music"));
                    app.search.query.clear();
                }
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn search_top_result_cancels_a_click_when_its_destination_changes() {
        use egui::accesskit::Role;

        let (ctx, mut app) = accessible_app("search-top-refresh");
        app.backend.set_offline(true);
        app.locale = crate::i18n::Locale::English;
        let mut song = track(0);
        song.name = "Same song".into();
        song.artists = vec![artist_ref(0)];
        let draw = |app: &mut App, events| {
            app.actions.clear();
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(540.0, 720.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::search::show(app, ui),
            );
            out.textures_delta.clear();
            out.platform_output.accesskit_update.unwrap()
        };
        let update = |app: &mut App, song: &Track| {
            app.search.results = Loadable::Loaded(Arc::new(SearchResults {
                tracks: Some(page(vec![song.clone()])),
                ..Default::default()
            }));
        };
        update(&mut app, &song);
        draw(&mut app, vec![]);
        let tree = draw(&mut app, vec![]);
        let card = tree
            .nodes
            .iter()
            .find_map(|(_, node)| {
                (node.role() == Role::Button && node.label() == Some("Same song"))
                    .then(|| node.bounds())
                    .flatten()
            })
            .unwrap();
        let cover = egui::pos2(card.x0 as f32 + 40.0, card.y0 as f32 + 40.0);
        let tree = draw(&mut app, vec![egui::Event::PointerMoved(cover)]);
        let center = |label: &str, role| {
            let b = tree
                .nodes
                .iter()
                .filter(|(_, n)| n.role() == role && n.label() == Some(label))
                .filter_map(|(_, n)| n.bounds())
                .find(|b| b.y0 >= card.y0 && b.y1 <= card.y1 && b.x0 >= card.x0 && b.x1 <= card.x1)
                .expect("top result child");
            egui::pos2((b.x0 + b.x1) as f32 * 0.5, (b.y0 + b.y1) as f32 * 0.5)
        };
        let play = center("Play", Role::Button);
        let artist = center(&song.artists[0].name, Role::Link);
        for pos in [play, artist, cover] {
            draw(&mut app, vec![egui::Event::PointerMoved(pos)]);
            let mut press = pointer_click(pos, egui::PointerButton::Primary);
            let release = press.pop().unwrap();
            draw(&mut app, press);
            if pos == play {
                song.id = Some("newtrack".into());
                song.uri = "spotify:track:newtrack".into();
            } else if pos == artist {
                song.artists[0].id = Some("newartist".into());
                song.artists[0].uri = Some("spotify:artist:newartist".into());
            } else {
                let album = song.album.as_mut().unwrap();
                album.id = "newalbum".into();
                album.uri = "spotify:album:newalbum".into();
            }
            update(&mut app, &song);
            draw(&mut app, vec![release]);
            assert!(
                app.actions.is_empty(),
                "replacement at {pos:?}: {:?}",
                app.actions
            );
            draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
            if pos == play {
                assert!(
                    matches!(app.actions.as_slice(), [Action::PlayUris {uris,index:0}] if uris.as_slice() == [song.uri.as_str()])
                );
            } else if pos == artist {
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == "newartist")
                );
            } else {
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Album(id))] if id=="newalbum")
                );
            }
        }
    }

    #[test]
    fn narrow_search_top_result_keeps_artist_link_clear_of_play() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("search-top-hit");
        app.backend.set_offline(true);
        let mut item = track(0);
        let title = "A long song title ".repeat(10);
        let artist = "Очень длинное имя исполнителя ".repeat(5);
        item.name = title.clone();
        item.artists = vec![ArtistRef {
            id: Some("example".into()),
            name: artist.clone(),
            uri: Some("spotify:artist:example".into()),
        }];
        app.search.results = Loadable::Loaded(Arc::new(SearchResults {
            tracks: Some(page(vec![item])),
            ..Default::default()
        }));
        for width in [240.0, 380.0, 381.0, 446.0, 720.0, 721.0, 1280.0] {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 720.0));
            let mut draw = |events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        crate::ui::search::show(&mut app, ui);
                    },
                );
                out.textures_delta.clear();
                out
            };
            let bounds = |tree: &egui::accesskit::TreeUpdate,
                          label: &str,
                          role: Role,
                          area: egui::accesskit::Rect| {
                tree.nodes
                    .iter()
                    .filter(|(_, node)| node.role() == role && node.label() == Some(label))
                    .filter_map(|(_, node)| node.bounds())
                    .find(|b| {
                        b.x0 >= area.x0 && b.y0 >= area.y0 && b.x1 <= area.x1 && b.y1 <= area.y1
                    })
                    .unwrap_or_else(|| panic!("missing {label} at {width}"))
            };
            let out = draw(vec![]);
            let card = bounds(
                &out.platform_output.accesskit_update.unwrap(),
                &title,
                Role::Button,
                egui::accesskit::Rect {
                    x0: 0.0,
                    y0: 0.0,
                    x1: width as f64,
                    y1: 720.0,
                },
            );
            if (381.0..=720.0).contains(&width) {
                assert!(card.height() <= 140.0, "stacked results at {width}");
            }
            let hover = egui::pos2(card.x0 as f32 + 30.0, card.y0 as f32 + 30.0);
            let out = draw(vec![egui::Event::PointerMoved(hover)]);
            let heading = out
                .shapes
                .iter()
                .find_map(|s| painted_label(&s.shape, &title))
                .unwrap();
            assert!(heading.galley.elided);
            let tree = out.platform_output.accesskit_update.unwrap();
            let link = bounds(&tree, &artist, Role::Link, card);
            assert!(
                link.x1 <= card.x1 - 68.0 && link.x1 > link.x0,
                "{width} {link:?} {card:?}"
            );
            let pos = egui::pos2(
                ((link.x1 + link.x0) * 0.5) as f32,
                ((link.y1 + link.y0) * 0.5) as f32,
            );
            draw(pointer_click(pos, egui::PointerButton::Primary));
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == "example"),
                "{width}: {:?}",
                app.actions
            );
            app.actions.clear();
        }
        app.backend.shutdown();
    }

    #[test]
    fn narrow_search_distinguishes_empty_filters_from_pending_results() {
        let (ctx, mut app) = accessible_app("empty-filter");
        app.search.results = Loadable::Loaded(Arc::new(SearchResults {
            episodes: Some(page(vec![episode(0, 1)])),
            ..Default::default()
        }));
        let labels = |app: &mut App| {
            search_frame(&ctx, app, vec![])
                .into_iter()
                .map(|(s, _)| s)
                .collect::<Vec<_>>()
        };
        let all = labels(&mut app);
        assert!(!all.iter().any(|s| s == "Top result"));
        assert!(all.iter().any(|s| s == "Episodes"));
        for filter in [
            SearchFilter::Songs,
            SearchFilter::Artists,
            SearchFilter::Albums,
            SearchFilter::Playlists,
            SearchFilter::Podcasts,
        ] {
            app.search.filter = filter;
            for pending in [true, false] {
                app.search.playlists_pending = pending;
                assert_eq!(
                    labels(&mut app)
                        .iter()
                        .any(|s| s.contains("No results for")),
                    !pending,
                    "{filter:?}"
                );
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn narrow_settings_keep_controls_on_screen() {
        use crate::i18n::LOCALES;
        let (ctx, mut app) = accessible_app("settings-layout");
        app.backend.set_offline(true);
        // Exercise the long file path and enabled clear button for a verified listener.
        app.history_path = Some(app.dirs.history_file("0123456789abcdefghijklmnop"));
        for &locale in LOCALES {
            app.locale = locale;
            for palette in [
                crate::theme::Palette::dark(),
                crate::theme::Palette::light(),
            ] {
                app.palette = palette;
                crate::theme::apply(&ctx, &palette);
                for width in [240.0, 304.0, 380.0, 520.0, 760.0, 1280.0, 3840.0] {
                    let screen =
                        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 50000.0));
                    let mut page = egui::Rect::NOTHING;
                    let mut frame = || {
                        ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(screen),
                                ..Default::default()
                            },
                            |ui| {
                                crate::ui::settings::show(&mut app, ui);
                                page = ui.min_rect();
                            },
                        )
                    };
                    frame().textures_delta.clear();
                    let mut out = frame();
                    out.textures_delta.clear();
                    let tree = out.platform_output.accesskit_update.unwrap();
                    for (_, node) in &tree.nodes {
                        if let Some(b) = node.bounds() {
                            assert!(
                                b.x0 >= -0.5 && b.x1 <= width as f64 + 0.5,
                                "{} at {width}: {:?} {:?} {b:?}",
                                locale.tag(),
                                node.role(),
                                node.label().or(node.value())
                            );
                        }
                    }
                    assert!(
                        screen.expand(0.5).contains_rect(page),
                        "{} at {width}: {page:?}",
                        locale.tag()
                    );
                }
            }
        }
        app.backend.shutdown();
    }

    #[test]
    #[cfg(not(feature = "milkdrop"))]
    fn settings_exclude_unavailable_milkdrop_controls() {
        let (ctx, mut app) = accessible_app("no-milkdrop-settings");
        for locale in [crate::i18n::Locale::English, crate::i18n::Locale::Russian] {
            app.locale = locale;
            let labels = settings_text(&ctx, &mut app, "");
            assert!(!labels.iter().any(|label| label.contains("MilkDrop")));
        }
        app.backend.shutdown();
    }

    #[test]
    fn cancelling_a_share_in_search_restores_the_open_button() {
        let (ctx, mut app) = accessible_app("search-cancel-share");
        // Allow the UI to request a lookup while the demo backend stays offline.
        app.offline = false;
        app.locale = crate::i18n::Locale::English;
        app.open(Page::Search);
        let link = "https://spotify.link/AbC123";
        app.search.query = link.into();
        app.apply(Action::Search(link.into()), &ctx);
        assert!(app.pending_spotify_link().is_some());
        search_frame(&ctx, &mut app, vec![]);
        let text = search_frame(&ctx, &mut app, vec![]);
        assert!(text.iter().any(|(s, _)| s == "Opening Spotify link…"));
        let cancel = text.iter().find(|(s, _)| s == "Cancel").unwrap().1;
        search_frame(
            &ctx,
            &mut app,
            pointer_click(cancel.center(), egui::PointerButton::Primary),
        );
        assert!(app.pending_spotify_link().is_none());
        assert_eq!(app.search.query, link);
        let text = search_frame(&ctx, &mut app, vec![]);
        assert!(text.iter().any(|(s, _)| s == "Open Spotify link"));
        app.backend.shutdown();
    }

    #[test]
    fn pasted_chat_link_offers_navigation_without_starting_playback() {
        use crate::i18n::Locale;
        let (ctx, mut app) = accessible_app("search-link-button");
        for (locale, title) in [
            (Locale::English, "Open Spotify link"),
            (Locale::Russian, "Открыть ссылку Spotify"),
        ] {
            app.locale = locale;
            let query = "[Mix](https://open.spotify.com/playlist/AbC123?si=test)";
            app.search.query = query.into();
            app.search.committed = "earlier".into();
            app.actions.clear();
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            assert!(app.actions.is_empty());
            let button = text.iter().find(|(s, _)| s == title).unwrap().1;
            search_frame(
                &ctx,
                &mut app,
                pointer_click(button.center(), egui::PointerButton::Primary),
            );
            assert!(matches!(app.actions.as_slice(), [Action::Search(value)] if value == query));
            app.search.committed = query.into();
            let text = search_frame(&ctx, &mut app, vec![]);
            assert!(!text.iter().any(|(s, _)| s == title));
        }
        app.backend.shutdown();
    }

    fn search_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        view_frame(ctx, app, events, crate::ui::search::show)
    }

    /// Beside an artist line shorter than the title, the player bar's empty
    /// space is the visualizer's control (#979), and the words keep their
    /// links.
    #[test]
    fn a_click_beside_the_playing_artist_changes_the_visualizer() {
        use crate::player::{LocalState, LocalTrack, Playback};

        let (ctx, mut app) = accessible_app("player-bar-beside-artist");
        app.settings.player_bar_vis_click = true;
        app.local = LocalState {
            playback: Playback::Playing,
            track: Some(LocalTrack {
                uri: "spotify:track:long".into(),
                title: "A song with a rather long title".into(),
                artists: vec![ArtistRef {
                    id: Some("short".into()),
                    name: "Abba".into(),
                    uri: Some("spotify:artist:short".into()),
                }],
                duration_ms: 200_000,
                ..LocalTrack::default()
            }),
            ..LocalState::default()
        };
        let view = crate::ui::player_bar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let rect = |label: &str| text.iter().find(|(text, _)| text == label).unwrap().1;
        let title = rect("A song with a rather long title");
        let artist = rect("Abba");
        assert!(title.right() > artist.right() + 40.0);

        app.actions.clear();
        let beside = egui::pos2((artist.right() + title.right()) / 2.0, artist.center().y);
        view_frame(
            &ctx,
            &mut app,
            pointer_click(beside, egui::PointerButton::Primary),
            view,
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::CyclePlayerBarVis]),
            "{:?}",
            app.actions
        );

        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(artist.center(), egui::PointerButton::Primary),
            view,
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == "short"),
            "{:?}",
            app.actions
        );
        app.backend.shutdown();
    }

    #[test]
    fn playing_artist_links_work_before_web_metadata_and_after_focus_returns() {
        use crate::player::{LocalState, LocalTrack, Playback};

        let (ctx, mut app) = accessible_app("playing-artist-links");
        let artists = vec![
            ArtistRef {
                id: Some("first".into()),
                name: "Tyler, the Creator".into(),
                uri: Some("spotify:artist:first".into()),
            },
            ArtistRef {
                id: Some("guest".into()),
                name: "Guest".into(),
                uri: Some("spotify:artist:guest".into()),
            },
        ];
        app.local = LocalState {
            playback: Playback::Playing,
            track: Some(LocalTrack {
                uri: "spotify:track:uncached".into(),
                title: "Song".into(),
                artists: artists.clone(),
                duration_ms: 200_000,
                ..LocalTrack::default()
            }),
            ..LocalState::default()
        };
        app.track_cache.clear();
        let view = crate::ui::player_bar::show;
        for cached in [false, true] {
            if cached {
                // A partial response must not turn working links back into text.
                app.track_cache.insert("uncached".into(), Track::default());
            }
            view_frame(&ctx, &mut app, vec![], view);
            let text = view_frame(&ctx, &mut app, vec![], view);
            for artist in &artists {
                let pos = text
                    .iter()
                    .find(|(text, _)| text == &artist.name)
                    .unwrap()
                    .1
                    .center();
                app.actions.clear();
                view_frame(
                    &ctx,
                    &mut app,
                    pointer_click(pos, egui::PointerButton::Primary),
                    view,
                );
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if Some(id) == artist.id.as_ref())
                );
            }
            view_frame(
                &ctx,
                &mut app,
                vec![egui::Event::WindowFocused(false), egui::Event::PointerGone],
                view,
            );
            view_frame(&ctx, &mut app, vec![egui::Event::WindowFocused(true)], view);
        }
        app.backend.shutdown();
    }

    #[test]
    fn compact_track_rows_leave_a_gap_before_the_added_date_separator() {
        fn rows(app: &mut App, ui: &mut egui::Ui) {
            use crate::model::RowContext;
            use crate::ui::widgets::{TrackRow, track_row};
            ui.set_max_width(520.0);
            for count in 1..=2 {
                let mut song = track(count);
                song.artists = (0..count)
                    .map(|index| ArtistRef {
                        id: Some(format!("artist-{index}")),
                        name: format!("Artist {index}"),
                        uri: Some(format!("spotify:artist:artist-{index}")),
                    })
                    .collect();
                let item = PlayableItem::from(song);
                let context = RowContext::Uris(std::sync::Arc::from([item.uri().to_owned()]));
                track_row(
                    ui,
                    app,
                    TrackRow {
                        index: count,
                        number: Some(count),
                        item: &item,
                        context: &context,
                        show_cover: false,
                        show_album: false,
                        added_at: Some("2026-01-01T00:00:00Z"),
                        added_by: None,
                        show_added_by: false,
                        show_plays: false,
                        compact: false,
                        thin: true,
                        shift: 0.0,
                        picked: false,
                        picked_songs: &[],
                        picked_positions: &[],
                        position: None,
                    },
                );
            }
        }
        let (ctx, mut app) = accessible_app("compact-artist-date-gap");
        for palette in [
            crate::theme::Palette::dark(),
            crate::theme::Palette::light(),
        ] {
            app.palette = palette;
            crate::theme::apply(&ctx, &palette);
            view_frame(&ctx, &mut app, vec![], rows);
            let text = view_frame(&ctx, &mut app, vec![], rows);
            for (label, artist) in text
                .iter()
                .filter(|(label, _)| label.starts_with("Artist "))
            {
                let separator = text.iter().find(|(label, rect)| {
                    label == "•"
                        && (rect.center().y - artist.center().y).abs() < 3.0
                        && rect.left() >= artist.right() - 0.1
                });
                // Only the last artist in each row borders the date separator.
                if let Some((_, separator)) = separator {
                    let gap = separator.left() - artist.right();
                    assert!(
                        gap >= 5.9,
                        "{label} needs a gap before the date bullet, got {gap}"
                    );
                }
            }
            assert_eq!(text.iter().filter(|(label, _)| label == "•").count(), 4);
        }
        app.backend.shutdown();
    }

    fn view_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        view: fn(&mut App, &mut egui::Ui),
    ) -> Vec<(String, egui::Rect)> {
        view_frame_sized(ctx, app, events, view, egui::vec2(1280.0, 2200.0))
    }

    fn view_frame_sized(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
        view: fn(&mut App, &mut egui::Ui),
        size: egui::Vec2,
    ) -> Vec<(String, egui::Rect)> {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| view(app, ui),
        );
        output.textures_delta.clear();
        fn walk(shape: &egui::epaint::Shape, text: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::epaint::Shape::Text(shape) => text.push((
                    shape.galley.job.text.clone(),
                    shape.galley.rect.translate(shape.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| walk(shape, text));
                }
                _ => {}
            }
        }
        let mut text = Vec::new();
        for shape in &output.shapes {
            walk(&shape.shape, &mut text);
        }
        text
    }

    /// `--demo-show rtl` fills the playlist with right-to-left titles, which
    /// the page hands to layout in the order they were typed.
    /// A local file the folder holds plays; one it does not hold, or any
    /// local file without a folder, stays unavailable (#3).
    #[cfg(feature = "demo")]
    #[test]
    fn local_rows_play_only_from_the_folder() {
        let rows = |app: &App| -> Vec<bool> {
            app.playlist_pages["pl1"].items.items[..5]
                .iter()
                .map(|row| app.row_playable(row.playable().unwrap()))
                .collect()
        };
        let (_, mut app) = accessible_app("local-rows");
        apply_flags(&mut app, Some("playlist:pl1"), Some("local-rows"));
        assert_eq!(rows(&app), [true, true, false, true, false]);
        let (_, mut app) = accessible_app("local-files");
        apply_flags(&mut app, Some("playlist:pl1"), Some("local-files"));
        assert_eq!(rows(&app), [true, true, true, true, false]);
    }

    #[cfg(feature = "demo")]
    #[test]
    fn the_rtl_demo_shows_right_to_left_titles() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        let (ctx, mut app) = accessible_app("rtl-titles");
        apply_flags(&mut app, Some("playlist:pl1"), Some("rtl"));
        view_frame(&ctx, &mut app, vec![], playlist);
        let painted = view_frame(&ctx, &mut app, vec![], playlist);
        for (title, artist, _) in RTL_TRACKS {
            assert!(
                painted.iter().any(|(text, _)| text == title),
                "{title} is not drawn"
            );
            assert!(
                painted.iter().any(|(text, _)| text.contains(artist)),
                "{artist} is not drawn"
            );
        }
        app.backend.shutdown();
    }

    /// Emoji titles keep their own text: the colour pictures are painted
    /// over hidden glyphs, so layout, copying and screen readers see the
    /// title exactly as Spotify sent it.
    #[cfg(feature = "demo")]
    #[test]
    fn emoji_titles_are_drawn_whole() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        let (ctx, mut app) = accessible_app("emoji-titles");
        apply_flags(&mut app, Some("playlist:pl1"), Some("emoji"));
        view_frame(&ctx, &mut app, vec![], playlist);
        let painted = view_frame(&ctx, &mut app, vec![], playlist);
        for title in ["Road Trip 🚗💨", "Family 👨‍👩‍👧 Sunday", "🇮🇹 Estate"] {
            assert!(
                painted.iter().any(|(text, _)| text == title),
                "{title} is not drawn"
            );
        }
        app.backend.shutdown();
    }

    /// Spotify's own mixes carry only the epoch it stamps on dates it never
    /// recorded: their table has no Date added column, and the album names
    /// sit under their heading rather than a column's width to its right.
    #[cfg(feature = "demo")]
    #[test]
    fn an_undated_mix_has_no_date_added_column() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl0");
        }
        let left_of = |painted: &[(String, egui::Rect)], label: &str| {
            painted
                .iter()
                .find(|(text, _)| text == label)
                .map(|(_, rect)| rect.left())
        };
        let render = |name: &str, show: Option<&str>| {
            let (ctx, mut app) = accessible_app(name);
            apply_flags(&mut app, Some("playlist:pl0"), show);
            view_frame(&ctx, &mut app, vec![], playlist);
            let painted = view_frame(&ctx, &mut app, vec![], playlist);
            let first_album = match &app.playlist_pages["pl0"].items.items[0].item {
                Some(PlayableItem::Track(track)) => track.album.clone().expect("an album").name,
                _ => panic!("the demo playlist starts with a song"),
            };
            app.backend.shutdown();
            (painted, first_album)
        };

        // #given the dated demo playlist
        let (painted, _) = render("dated-mix", None);
        assert!(
            left_of(&painted, "Date added").is_some(),
            "a dated playlist has the column"
        );

        // #when every song carries the epoch
        let (painted, first_album) = render("undated-mix", Some("undated-mix"));

        // #then there is no column, and the album names line up with their heading
        assert_eq!(left_of(&painted, "Date added"), None);
        let heading = left_of(&painted, "Album").expect("the album heading");
        let album = left_of(&painted, &first_album).expect("the first song's album");
        assert!(
            (heading - album).abs() < 1.0,
            "album heading at {heading}, album names at {album}"
        );
    }

    /// The player bar's visualizer draws only when chosen and while the
    /// song plays on this computer, and asks for frames only then.
    #[cfg(feature = "demo")]
    #[test]
    fn the_player_bar_visualizer_moves_only_when_chosen_and_playing() {
        use crate::settings::PlayerBarVis;
        let (ctx, mut app) = accessible_app("player-bar-vis");
        let draw = |app: &mut App| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::player_bar::show(app, ui),
            );
            output.textures_delta.clear();
            output
        };
        // Both draw an untextured mesh; the waveform also strokes its line
        // in many short runs.
        let lines = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .filter(|shape| matches!(&shape.shape, egui::Shape::Path(_)))
                .count()
        };
        let drawn = |output: &egui::FullOutput| {
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Mesh(mesh)
                    if mesh.texture_id == egui::TextureId::default() && !mesh.vertices.is_empty())
            })
        };
        let spectrum = |output: &egui::FullOutput| drawn(output) && lines(output) < 20;
        let waveform = |output: &egui::FullOutput| drawn(output) && lines(output) >= 20;
        let wants_frames = |output: &egui::FullOutput| {
            output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .is_some_and(|viewport| {
                    viewport.repaint_delay < std::time::Duration::from_millis(100)
                })
        };

        // #given a song playing here with the spectrum chosen
        apply_flags(&mut app, None, Some("player-bar-spectrum"));
        draw(&mut app);
        let output = draw(&mut app);
        assert!(spectrum(&output), "the spectrum is drawn");
        assert!(wants_frames(&output));

        // #when the waveform is chosen
        app.settings.player_bar_vis = PlayerBarVis::Waveform;
        let output = draw(&mut app);
        assert!(waveform(&output), "the waveform is drawn");
        assert!(!spectrum(&output));

        // #when it is turned off
        app.settings.player_bar_vis = PlayerBarVis::Off;
        let output = draw(&mut app);
        assert!(!drawn(&output));
        assert!(!wants_frames(&output), "nothing to animate");

        // #when the song is paused
        app.settings.player_bar_vis = PlayerBarVis::Waveform;
        app.local.playback = crate::player::Playback::Paused;
        let output = draw(&mut app);
        assert!(!waveform(&output), "a paused song is still");
        app.backend.shutdown();
    }

    // The demo fixture is playing remotely and draws the Connect footer.
    #[cfg(feature = "demo")]
    const REMOTE_BAR_BOTTOM: f32 = 800.0 - crate::ui::player_bar::CONNECT_FOOTER_HEIGHT;

    /// A click on the player bar's empty space moves the visualizer to its
    /// next mode, and a click on a control does not.
    #[cfg(feature = "demo")]
    #[test]
    fn clicking_the_player_bars_empty_space_cycles_the_visualizer() {
        let (ctx, mut app) = accessible_app("player-bar-cycle");
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::player_bar::show(app, ui),
            );
            output.textures_delta.clear();
        };
        draw(&mut app, vec![]);
        // The margin at the bar's left edge, beside the cover.
        let empty = egui::pos2(6.0, REMOTE_BAR_BOTTOM - 4.0);
        draw(&mut app, pointer_click(empty, egui::PointerButton::Primary));
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::CyclePlayerBarVis))
        );

        // The separate Connect strip must only open the devices popup.
        app.actions.clear();
        draw(
            &mut app,
            pointer_click(egui::pos2(100.0, 790.0), egui::PointerButton::Primary),
        );
        assert!(matches!(
            app.actions.as_slice(),
            [Action::ToggleDevicesPopup]
        ));

        app.actions.clear();
        app.settings.player_bar_vis_click = false;
        draw(&mut app, pointer_click(empty, egui::PointerButton::Primary));
        assert!(
            !app.actions
                .iter()
                .any(|action| matches!(action, Action::CyclePlayerBarVis))
        );
        app.settings.player_bar_vis_click = true;

        // The play button, in the middle of the bar, is still the play button.
        app.actions.clear();
        let play = egui::pos2(
            640.0,
            REMOTE_BAR_BOTTOM - crate::theme::PLAYER_BAR_HEIGHT / 2.0 - 8.0,
        );
        draw(&mut app, pointer_click(play, egui::PointerButton::Primary));
        assert!(
            !app.actions
                .iter()
                .any(|action| matches!(action, Action::CyclePlayerBarVis)),
            "{:?}",
            app.actions
        );
        app.backend.shutdown();
    }

    /// The empty space's tooltip belongs to the empty space: once shown, it
    /// closes when the pointer moves onto a control drawn over the bar.
    #[cfg(feature = "demo")]
    #[test]
    fn the_visualizer_tooltip_stays_off_the_player_bar_controls() {
        let (ctx, mut app) = accessible_app("player-bar-tooltip");
        ctx.global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        let mut time = 0.0;
        let mut draw = |app: &mut App, pos: egui::Pos2| {
            time += 1.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    time: Some(time),
                    events: vec![egui::Event::PointerMoved(pos)],
                    ..Default::default()
                },
                |ui| crate::ui::player_bar::show(app, ui),
            );
            output.textures_delta.clear();
            fn texts(shape: &egui::epaint::Shape, found: &mut Vec<String>) {
                match shape {
                    egui::epaint::Shape::Text(text) => found.push(text.galley.job.text.clone()),
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| texts(shape, found));
                    }
                    _ => {}
                }
            }
            let mut found = Vec::new();
            output
                .shapes
                .iter()
                .for_each(|clipped| texts(&clipped.shape, &mut found));
            found
        };
        let tip = "Click to change the visualizer";

        // #given the tooltip shown over the empty margin beside the cover
        let empty = egui::pos2(6.0, REMOTE_BAR_BOTTOM - 4.0);
        for _ in 0..3 {
            draw(&mut app, empty);
        }
        assert!(draw(&mut app, empty).iter().any(|text| text == tip));

        // #when the pointer moves onto the play button
        let play = egui::pos2(
            640.0,
            REMOTE_BAR_BOTTOM - crate::theme::PLAYER_BAR_HEIGHT / 2.0 - 8.0,
        );
        for _ in 0..3 {
            draw(&mut app, play);
        }

        // #then the tooltip is gone
        let shown = draw(&mut app, play);
        assert!(!shown.iter().any(|text| text == tip), "{shown:?}");
        app.backend.shutdown();
    }

    /// Hovering the player bar's play button with a custom dark theme fills
    /// it in the theme's text colour, never a hard-coded white (#1426).
    #[cfg(feature = "demo")]
    #[test]
    fn the_play_buttons_hover_follows_a_custom_theme() {
        let (ctx, mut app) = accessible_app("player-bar-play-hover");
        app.palette = crate::theme::Palette {
            text: egui::Color32::from_rgb(0xff, 0x00, 0x3c),
            accent: egui::Color32::from_rgb(0xff, 0x00, 0x3c),
            accent_hover: egui::Color32::from_rgb(0xff, 0x29, 0x5b),
            on_accent: egui::Color32::from_rgb(0x06, 0x04, 0x00),
            ..crate::theme::Palette::dark()
        };
        let mut time = 0.0;
        let mut draw = |app: &mut App, pos: egui::Pos2| {
            time += 1.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    time: Some(time),
                    events: vec![egui::Event::PointerMoved(pos)],
                    ..Default::default()
                },
                |ui| crate::ui::player_bar::show(app, ui),
            );
            output.textures_delta.clear();
            // The play disc is the bar's only circle this large.
            fn discs(shape: &egui::epaint::Shape, found: &mut Vec<egui::Color32>) {
                match shape {
                    egui::epaint::Shape::Circle(circle) if circle.radius > 17.0 => {
                        found.push(circle.fill);
                    }
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| discs(shape, found));
                    }
                    _ => {}
                }
            }
            let mut found = Vec::new();
            output
                .shapes
                .iter()
                .for_each(|clipped| discs(&clipped.shape, &mut found));
            found
        };

        // #when the pointer rests on the play button
        let play = egui::pos2(
            640.0,
            REMOTE_BAR_BOTTOM - crate::theme::PLAYER_BAR_HEIGHT / 2.0 - 8.0,
        );
        for _ in 0..3 {
            draw(&mut app, play);
        }
        let fills = draw(&mut app, play);

        // #then the disc grows in the theme's own hover, not white
        assert_eq!(fills, vec![app.palette.text_hover()]);
        assert_ne!(fills[0], egui::Color32::WHITE);
        app.backend.shutdown();
    }

    #[test]
    fn loading_collections_keep_their_hero_layout() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        fn album(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::album(app, ui, "alb0");
        }
        fn artist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::artist::show(app, ui, "art0", None);
        }
        fn show(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::show::show(app, ui, "sh0");
        }

        let (ctx, mut app) = accessible_app("loading-collections");
        app.playlist_pages.remove("pl1");
        app.album_pages.remove("alb0");
        app.artist_pages.remove("art0");
        app.show_pages.remove("sh0");
        app.library.playlists = Loadable::Loaded(Vec::new());
        app.library.albums.items.clear();
        app.library.artists.items.clear();
        app.library.shows.items.clear();
        Arc::make_mut(app.search.results.get_mut().unwrap()).albums = None;
        for (title, detail, view) in [
            (
                "Late night focus",
                DEMO_DISPLAY_NAME,
                playlist as fn(&mut App, &mut egui::Ui),
            ),
            ("Fragments", "Bonobo", album),
            ("Bonobo", "electronic, downtempo, ambient", artist),
            ("Rework", "37signals", show),
        ] {
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let title = painted.iter().find(|(text, _)| text == title).unwrap().1;
            assert!(
                painted.iter().any(|(text, _)| text.contains(detail)),
                "missing {detail}: {painted:?}"
            );
            // The songs to come are skeleton rows, which screen readers
            // hear as Loading…, below the known header (#674).
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    ..Default::default()
                },
                |ui| view(&mut app, ui),
            );
            output.textures_delta.clear();
            let tree = output.platform_output.accesskit_update.unwrap();
            let loading = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some("Loading…") || node.value() == Some("Loading…")
                })
                .and_then(|(_, node)| node.bounds())
                .expect("a loading skeleton");
            assert!(loading.y0 as f32 > title.bottom());
            assert!(
                !painted.iter().any(|(text, _)| text == "Loading…"),
                "no spinner row"
            );
        }
        app.backend.shutdown();
    }

    /// Home's shelves wait in card-shaped skeletons, not a spinner row, each
    /// heard as Loading… (#674).
    #[test]
    fn loading_home_shelves_show_card_skeletons() {
        let (ctx, mut app) = accessible_app("loading-home");
        app.home.recently_played = Loadable::Loading;
        app.home.top_artists = Loadable::Loading;
        app.home.new_releases = Loadable::Loading;
        app.home.made_for_you = Loadable::Loading;
        let view = crate::ui::home::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        assert!(!painted.iter().any(|(text, _)| text == "Loading…"));
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 2200.0),
                )),
                ..Default::default()
            },
            |ui| view(&mut app, ui),
        );
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        let skeletons = tree
            .nodes
            .iter()
            .filter(|(_, node)| {
                node.value() == Some("Loading…") || node.label() == Some("Loading…")
            })
            .count();
        assert_eq!(skeletons, 4, "one per loading shelf");
        app.backend.shutdown();
    }

    #[test]
    fn page_errors_keep_the_whole_retry_button_in_narrow_columns() {
        use crate::i18n::{Locale, gettext};

        fn view(app: &mut App, ui: &mut egui::Ui) {
            let message = if app.locale == Locale::Russian {
                "Spotify временно ограничил запросы. Попробуй позже."
            } else {
                "Spotify has temporarily limited requests. Try again later."
            };
            let bounds = ui.available_rect_before_wrap();
            let row = ui.scope(|ui| {
                crate::ui::widgets::error_row(ui, app, message, Some(Page::Home));
            });
            assert!(
                bounds.expand(1.0).contains_rect(row.response.rect),
                "{bounds:?} {:?}",
                row.response.rect
            );
        }

        let (ctx, mut app) = accessible_app("page-error-retry");
        for locale in [Locale::Russian, Locale::English] {
            app.locale = locale;
            for width in [176.0, 340.0, 492.0, 900.0] {
                let size = egui::vec2(width, 360.0);
                let painted = view_frame_sized(&ctx, &mut app, vec![], view, size);
                let label = gettext(locale, "Retry");
                let retry = painted.iter().find(|(text, _)| text == &label).unwrap().1;
                let message = painted
                    .iter()
                    .find(|(text, _)| text.starts_with("Spotify"))
                    .unwrap()
                    .1;
                if width == 176.0 {
                    assert!(message.height() > 20.0, "{locale:?} {message:?}");
                }
                if width > 800.0 {
                    assert!(retry.top() < message.bottom());
                }
                app.actions.clear();
                view_frame_sized(
                    &ctx,
                    &mut app,
                    pointer_click(retry.center(), egui::PointerButton::Primary),
                    view,
                    size,
                );
                assert!(matches!(
                    app.actions.as_slice(),
                    [Action::Reload(Page::Home)]
                ));
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn failed_collections_keep_known_metadata_above_retry() {
        fn playlist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::playlist(app, ui, "pl1");
        }
        fn album(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::collection::album(app, ui, "alb0");
        }
        fn artist(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::artist::show(app, ui, "art0", None);
        }
        fn show(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::show::show(app, ui, "sh0");
        }

        let (ctx, mut app) = accessible_app("failed-collections");
        // Exercise the online retry affordance while the demo transport stays offline.
        app.offline = false;
        app.network_reachable = true;
        app.playlist_pages.get_mut("pl1").unwrap().playlist =
            Loadable::Failed("Connection interrupted".into());
        app.album_pages.get_mut("alb0").unwrap().album =
            Loadable::Failed("Connection interrupted".into());
        app.artist_pages.get_mut("art0").unwrap().artist =
            Loadable::Failed("Connection interrupted".into());
        app.show_pages.get_mut("sh0").unwrap().show =
            Loadable::Failed("Connection interrupted".into());

        for (title, detail, view) in [
            (
                "Late night focus",
                DEMO_DISPLAY_NAME,
                playlist as fn(&mut App, &mut egui::Ui),
            ),
            ("Fragments", "Bonobo", album),
            ("Bonobo", "electronic, downtempo, ambient", artist),
            ("Rework", "37signals", show),
        ] {
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let title = painted.iter().find(|(text, _)| text == title).unwrap().1;
            assert!(
                painted.iter().any(|(text, _)| text.contains(detail)),
                "missing {detail}: {painted:?}"
            );
            assert!(
                painted
                    .iter()
                    .any(|(text, _)| text == "Connection interrupted")
            );
            let retry = painted.iter().find(|(text, _)| text == "Retry").unwrap().1;
            assert!(retry.top() > title.bottom());
        }
        app.offline = true;
        let offline = view_frame(&ctx, &mut app, vec![], artist);
        assert!(offline.iter().any(|(text, _)| text == "Bonobo"));
        assert!(offline.iter().any(|(text, _)| text == "You're offline"));
        assert!(!offline.iter().any(|(text, _)| text == "Retry"));
        app.backend.shutdown();
    }

    fn pointer_click(pos: egui::Pos2, button: egui::PointerButton) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    }

    /// Painted labels of a freshly drawn menu, for asserting which entries
    /// a context offers.
    fn menu_text(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
        fn walk(shape: &egui::epaint::Shape, text: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::epaint::Shape::Text(shape) => text.push((
                    shape.galley.job.text.clone(),
                    shape.galley.rect.translate(shape.pos.to_vec2()),
                )),
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| walk(shape, text));
                }
                _ => {}
            }
        }
        let mut text = Vec::new();
        for shape in &output.shapes {
            walk(&shape.shape, &mut text);
        }
        text
    }

    #[test]
    fn choosing_a_language_redraws_the_interface_at_once_and_is_saved() {
        use crate::i18n::{Locale, gettext};
        use crate::settings::LanguageChoice;
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("language-picker");
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), "Language".to_string())
        });
        assert_eq!(app.settings.language, LanguageChoice::System);
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], App::frame_ui);
        }
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let picker = sidebar_text(&painted, "System").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(picker, egui::PointerButton::Primary),
            App::frame_ui,
        );
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let menu_y = |name: &str| {
            painted
                .iter()
                .filter(|(text, rect)| text == name && rect.center().y > picker.y)
                .map(|(_, rect)| rect.center().y)
                .next()
        };
        // System first, then each language under its own name. The menu
        // scrolls, so only the entries above its fold are painted.
        let mut previous = menu_y("System").expect("System heads the menu");
        let shown = crate::i18n::LOCALES
            .iter()
            .map_while(|locale| menu_y(locale.native_name()))
            .inspect(|&y| {
                assert!(previous < y, "languages are listed in order");
                previous = y;
            })
            .count();
        assert!(shown >= 8, "only {shown} languages fit before scrolling");
        view_frame(
            &ctx,
            &mut app,
            pointer_click(
                sidebar_text(&painted, "Español").center(),
                egui::PointerButton::Primary,
            ),
            App::frame_ui,
        );
        assert_eq!(
            app.settings.language,
            LanguageChoice::Locale(Locale::Spanish)
        );
        assert_eq!(app.locale, Locale::Spanish);
        // The English search text no longer matches the Spanish row.
        crate::ui::settings::clear_search(&ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, &gettext(Locale::Spanish, "Home"), Role::Button);
        let id = accessible_node(&tree, &gettext(Locale::Spanish, "Language"), Role::ComboBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert_eq!(node.value(), Some("Español"));

        app.apply(Action::SetLanguage(LanguageChoice::System), &ctx);
        assert_eq!(app.settings.language, LanguageChoice::System);
        assert_eq!(app.locale, Locale::English, "tests read an English system");
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Home", Role::Button);
        app.backend.shutdown();
    }

    /// Beside the themes folder, a button opens the guide to writing a
    /// theme.
    #[test]
    fn the_theme_row_links_to_the_guide_to_making_a_theme() {
        // Only the page is drawn, so the click's action is collected and
        // never opens a browser.
        let (ctx, mut app) = accessible_app("theme-guide");
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("settings-filter"),
                "Appearance".to_string(),
            )
        });
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        }
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        let guide = sidebar_text(&painted, "How to make a theme").center();
        let folder = sidebar_text(&painted, "Open themes folder").center();
        assert!((guide.y - folder.y).abs() < 1.0, "side by side");
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(guide, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(app.actions.iter().any(|action| matches!(action,
            Action::OpenUrl(url) if url == "https://spotifast.rocks/settings-and-files/#custom-themes")));
        app.backend.shutdown();
    }

    #[test]
    fn custom_theme_picker_applies_the_clicked_palette_and_exposes_its_name_and_value() {
        let (ctx, mut app) = accessible_app("custom-theme-picker");
        app.settings.theme = crate::settings::ThemeChoice::System;
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("settings-filter"),
                "Appearance".to_string(),
            )
        });
        let mut palette = crate::theme::Palette::light();
        palette.accent = egui::Color32::from_rgb(140, 63, 165);
        app.custom_themes = crate::theme::Catalog::preview(
            vec![crate::theme::CustomTheme {
                filename: "local.json".into(),
                palette,
            }],
            false,
        );
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], App::frame_ui);
        }
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let picker = sidebar_text(&painted, "Follow system").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(picker, egui::PointerButton::Primary),
            App::frame_ui,
        );
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let menu_y = |name: &str| {
            painted
                .iter()
                .filter(|(text, rect)| text == name && rect.center().y > picker.y)
                .map(|(_, rect)| rect.center().y)
                .next()
                .expect("theme menu entry")
        };
        assert!(menu_y("Follow system") < menu_y("Light"));
        assert!(menu_y("Light") < menu_y("Dark"));
        // Listed by name, without `.json`.
        assert!(menu_y("Dark") < menu_y("local"));
        let custom = sidebar_text(&painted, "local").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(custom, egui::PointerButton::Primary),
            App::frame_ui,
        );
        assert_eq!(app.settings.custom_theme.as_deref(), Some("local.json"));
        assert_eq!(app.palette, palette);
        assert_eq!(
            app.settings.custom_theme_cache.as_ref().unwrap().palette,
            palette
        );
        assert_eq!(ctx.theme(), egui::Theme::Light);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let id = accessible_node(&tree, "Theme", egui::accesskit::Role::ComboBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert_eq!(node.value(), Some("local"), "read out as shown");
        app.backend.shutdown();
    }

    /// Settings offers Off, the window and the tray for a start at login,
    /// and a pick is an action; a run that cannot register shows no row.
    #[test]
    fn start_with_computer_offers_three_choices_and_asks_for_the_pick() {
        use fastframe_autostart::{Start, State};
        let (ctx, mut app) = accessible_app("start-with-computer");
        app.backend.shutdown();
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("settings-filter"),
                "Start with".to_string(),
            )
        });
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        }
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        sidebar_text(&painted, "Start with your computer");
        sidebar_text(&painted, "Off");
        sidebar_text(&painted, "With the window");
        let (in_tray, starting_in_tray) = if cfg!(target_os = "macos") {
            ("In the menu bar", "Starting in the menu bar")
        } else {
            ("In the tray", "Starting in the tray")
        };
        let tray = sidebar_text(&painted, in_tray).center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(tray, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(matches!(
            app.actions.as_slice(),
            [Action::SetStartWithComputer(Some(Start::Hidden))]
        ));
        app.actions.clear();

        // Off keeps the tray out of reach: the row says the window opens.
        app.autostart = Some(State::On(Start::Hidden));
        app.settings.keep_playing_in_background = false;
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        assert!(painted.iter().any(|(text, _)| {
            text.starts_with(&format!(
                "{starting_in_tray} needs Keep music playing when the window closes."
            ))
        }));

        app.autostart = Some(State::Unsupported);
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        assert!(
            !painted.iter().any(|(text, _)| text == in_tray),
            "nothing to offer where nothing can be registered"
        );
    }

    /// Follow system offers a light and a dark theme, each listing only the
    /// palettes of its base; a fixed choice hides them (#619).
    #[test]
    fn follow_system_offers_a_light_and_a_dark_theme_of_their_own_base() {
        let (ctx, mut app) = accessible_app("theme-pair-picker");
        app.settings.theme = crate::settings::ThemeChoice::System;
        app.backend.shutdown();
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::unique("settings-filter"),
                "Appearance".to_string(),
            )
        });
        let theme = |filename: &str, palette| crate::theme::CustomTheme {
            filename: filename.into(),
            palette,
        };
        app.custom_themes = crate::theme::Catalog::preview(
            vec![
                theme("Latte.json", crate::theme::Palette::light()),
                theme("Mocha.json", crate::theme::Palette::dark()),
            ],
            false,
        );
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], App::frame_ui);
        }
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        let title = sidebar_text(&painted, "Light mode theme");
        assert!(sidebar_text(&painted, "Dark mode theme").top() > title.top());
        // The picker beside the title shows Spotifast's own Light.
        let picker = painted
            .iter()
            .find(|(text, rect)| {
                text == "Light" && (rect.center().y - title.center().y).abs() < 30.0
            })
            .map(|(_, rect)| rect.center())
            .expect("light mode picker");
        view_frame(
            &ctx,
            &mut app,
            pointer_click(picker, egui::PointerButton::Primary),
            App::frame_ui,
        );
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        assert!(
            painted.iter().all(|(text, _)| text != "Mocha"),
            "a dark palette is not offered for light mode"
        );
        let latte = sidebar_text(&painted, "Latte").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(latte, egui::PointerButton::Primary),
            App::frame_ui,
        );
        assert_eq!(
            app.settings
                .theme_pair
                .filename(fastframe_theme::Base::Light),
            Some("Latte.json")
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let id = accessible_node(&tree, "Light mode theme", egui::accesskit::Role::ComboBox);
        let node = &tree
            .nodes
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .unwrap()
            .1;
        assert_eq!(node.value(), Some("Latte"), "read out as shown");

        app.apply(Action::SetTheme(crate::settings::ThemeChoice::Dark), &ctx);
        let painted = view_frame(&ctx, &mut app, vec![], App::frame_ui);
        assert!(
            painted.iter().all(|(text, _)| text != "Light mode theme"),
            "a fixed theme has no light and dark themes"
        );
    }

    #[test]
    fn themes_folder_button_is_visible_accessible_and_emits_an_action() {
        let (ctx, mut app) = accessible_app("themes-folder-button");
        app.backend.shutdown();
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), "Theme".to_string())
        });
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        }
        let painted = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
        let button = sidebar_text(&painted, "Open themes folder").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(button, egui::PointerButton::Primary),
            crate::ui::settings::show,
        );
        assert!(matches!(app.actions.as_slice(), [Action::OpenThemesFolder]));
        app.actions.clear();
        app.open(Page::Settings);
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::unique("settings-filter"), "Theme".to_string())
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Open themes folder", egui::accesskit::Role::Button);
        assert!(
            !app.dirs.config.join("themes").exists(),
            "drawing cannot open or create folders"
        );
    }

    /// The painted rect of a sidebar label, for pointer tests against the
    /// sidebar's private rows.
    fn sidebar_text(painted: &[(String, egui::Rect)], label: &str) -> egui::Rect {
        painted
            .iter()
            .find(|(text, _)| text == label)
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("missing sidebar text {label:?}"))
    }

    fn double_click(pos: egui::Pos2) -> [Vec<egui::Event>; 2] {
        [
            pointer_click(pos, egui::PointerButton::Primary),
            pointer_click(pos, egui::PointerButton::Primary),
        ]
    }

    fn played_contexts(app: &App) -> Vec<String> {
        app.actions
            .iter()
            .filter_map(|action| match action {
                Action::PlayContext { uri, .. } => Some(uri.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn search_top_result_opens_the_menu_for_its_item() {
        for kind in ["track", "artist", "album", "playlist", "show"] {
            let (ctx, mut app) = accessible_app(&format!("top-result-{kind}"));
            let (results, title, uri) = match kind {
                "track" => {
                    let item = track(0);
                    (
                        SearchResults {
                            tracks: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                "artist" => {
                    let item = artist(0);
                    (
                        SearchResults {
                            artists: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                "album" => {
                    let item = album(0);
                    (
                        SearchResults {
                            albums: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                "playlist" => {
                    let item = playlist(0);
                    (
                        SearchResults {
                            playlists: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
                _ => {
                    let item = show(0);
                    (
                        SearchResults {
                            shows: Some(page(vec![item.clone()])),
                            ..Default::default()
                        },
                        item.name,
                        item.uri,
                    )
                }
            };
            app.search.results = Loadable::Loaded(Arc::new(results));
            app.saved.clear();
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            let pos = text
                .iter()
                .find(|(text, _)| text == &title)
                .expect("top result title")
                .1
                .center();
            app.actions.clear();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(pos, egui::PointerButton::Secondary),
            );
            let text = search_frame(&ctx, &mut app, vec![]);
            assert!(
                app.actions.is_empty(),
                "right-clicking {kind} must not navigate or play"
            );
            let expected = match kind {
                "track" => &[
                    "Add to queue",
                    "Save to Liked Songs",
                    "Add to playlist",
                    "Go to song radio",
                    "Go to artist",
                    "Go to album",
                ][..],
                "artist" => &["Play", "Follow"][..],
                "album" => &[
                    "Play",
                    "Shuffle play",
                    "Add to queue",
                    "Add to Your Library",
                ][..],
                _ => &["Play", "Add to Your Library"][..],
            };
            for label in expected {
                assert!(
                    text.iter().any(|(text, _)| text == label),
                    "{kind} menu is missing {label}"
                );
            }
            let copy = text
                .iter()
                .find(|(text, _)| text == "Copy link")
                .unwrap_or_else(|| {
                    panic!("right-clicking the {kind} top result must open its menu")
                });
            search_frame(
                &ctx,
                &mut app,
                pointer_click(copy.1.center(), egui::PointerButton::Primary),
            );
            assert!(
                matches!(app.actions.as_slice(), [crate::model::Action::CopyLink(link)] if link == &uri)
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn song_menu_copies_the_title_and_artists_from_a_submenu() {
        let (ctx, mut app) = accessible_app("song-menu-copy-details");
        let mut item = track(0);
        item.artists = vec![
            ArtistRef {
                id: Some("first".into()),
                name: "Ween".into(),
                uri: Some("spotify:artist:first".into()),
            },
            ArtistRef {
                id: None,
                name: "Guest".into(),
                uri: None,
            },
        ];
        let title = item.name.clone();
        app.search.results = Loadable::Loaded(Arc::new(SearchResults {
            tracks: Some(page(vec![item])),
            ..Default::default()
        }));
        for (label, expected) in [
            ("Song title", title.clone()),
            ("Artist", "Ween, Guest".to_string()),
            ("Artist and song title", format!("Ween, Guest - {title}")),
        ] {
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            let pos = text
                .iter()
                .find(|(text, _)| text == &title)
                .expect("top result title")
                .1
                .center();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(pos, egui::PointerButton::Secondary),
            );
            let text = search_frame(&ctx, &mut app, vec![]);
            assert!(
                !text.iter().any(|(text, _)| text == "Song title"),
                "the copy entries stay inside the submenu"
            );
            let details = text
                .iter()
                .find(|(text, _)| text == "Copy details")
                .expect("the song menu offers Copy details")
                .1
                .center();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(details, egui::PointerButton::Primary),
            );
            search_frame(&ctx, &mut app, vec![]);
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::search::show(&mut app, ui),
            );
            let text = menu_text(&output);
            let tree = output.platform_output.accesskit_update.unwrap();
            // A menu item spans its menu, so its width is the menu's.
            let width = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    // A fastframe-ui menu row.
                    node.role() == egui::accesskit::Role::MenuItem
                        && node.label() == Some("Song title")
                })
                .and_then(|(_, node)| node.bounds())
                .expect("the submenu's first entry")
                .width();
            assert!(width <= 300.0, "the submenu is {width} points wide");
            let entry = text
                .iter()
                .rev()
                .find(|(text, _)| text == label)
                .unwrap_or_else(|| panic!("Copy details is missing {label}"))
                .1
                .center();
            app.actions.clear();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(entry, egui::PointerButton::Primary),
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::CopyText(text)] if text == &expected),
                "{label}: {:?}",
                app.actions
            );
        }
        app.backend.shutdown();
    }

    /// A local file's title comes from its URI and can be empty, so each
    /// entry needs only what it copies.
    #[test]
    fn copy_details_offers_only_what_the_song_has() {
        for (case, title, artist, offered) in [
            ("no-title", "", "Ween", &["Artist"][..]),
            ("no-artist", "Mutilated Lips", "", &["Song title"][..]),
            ("neither", "", "", &[][..]),
        ] {
            let (ctx, mut app) = accessible_app(&format!("song-menu-copy-{case}"));
            let mut song = track(0);
            song.name = title.into();
            song.artists = (!artist.is_empty())
                .then(|| ArtistRef {
                    name: artist.into(),
                    ..Default::default()
                })
                .into_iter()
                .collect();
            let song = PlayableItem::from(song);
            let draw = |app: &mut App, events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 800.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        crate::ui::widgets::open_menu(ui, |ui| {
                            crate::ui::widgets::item_menu(ui, app, &song, None, None)
                        });
                    },
                );
                output.textures_delta.clear();
                menu_text(&output)
            };
            draw(&mut app, vec![]);
            let text = draw(&mut app, vec![]);
            let details = text.iter().find(|(text, _)| text == "Copy details");
            let Some((_, details)) = details else {
                assert!(offered.is_empty(), "{case}: Copy details is missing");
                app.backend.shutdown();
                continue;
            };
            assert!(
                !offered.is_empty(),
                "{case}: Copy details has nothing to copy"
            );
            draw(
                &mut app,
                pointer_click(details.center(), egui::PointerButton::Primary),
            );
            draw(&mut app, vec![]);
            let text = draw(&mut app, vec![]);
            for label in ["Song title", "Artist", "Artist and song title"] {
                assert_eq!(
                    text.iter().any(|(text, _)| text == label),
                    offered.contains(&label),
                    "{case}: {label}"
                );
            }
            let entry = text
                .iter()
                .find(|(text, _)| text == offered[0])
                .expect("the submenu's entry")
                .1
                .center();
            app.actions.clear();
            draw(&mut app, pointer_click(entry, egui::PointerButton::Primary));
            let expected = if title.is_empty() { artist } else { title };
            assert!(
                matches!(app.actions.as_slice(), [Action::CopyText(text)] if text == expected),
                "{case}: {:?}",
                app.actions
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn song_top_result_artist_name_opens_the_available_profile_or_the_album() {
        for artist_id in [Some("ween"), None] {
            let (ctx, mut app) = accessible_app("top-result-song-artist");
            let mut item = track(0);
            let album_id = item.album.as_ref().unwrap().id.clone();
            item.artists = vec![ArtistRef {
                id: artist_id.map(str::to_string),
                name: "Ween".into(),
                uri: artist_id.map(|id| format!("spotify:artist:{id}")),
            }];
            app.search.results = Loadable::Loaded(Arc::new(SearchResults {
                tracks: Some(page(vec![item])),
                ..Default::default()
            }));
            search_frame(&ctx, &mut app, vec![]);
            let text = search_frame(&ctx, &mut app, vec![]);
            let songs_left = text
                .iter()
                .filter(|(text, _)| text == "Songs")
                .max_by(|(_, left), (_, right)| left.left().total_cmp(&right.left()))
                .expect("songs heading")
                .1
                .left();
            let artist = text
                .iter()
                .find(|(text, rect)| text == "Ween" && rect.left() < songs_left)
                .expect("top result artist name");
            app.actions.clear();
            search_frame(
                &ctx,
                &mut app,
                pointer_click(
                    egui::pos2(artist.1.right() - 4.0, artist.1.center().y),
                    egui::PointerButton::Primary,
                ),
            );
            if artist_id.is_some() {
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Artist(id))] if id == "ween")
                );
            } else {
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Album(id))] if id == &album_id)
                );
            }
            app.backend.shutdown();
        }
    }

    fn check_card_menu(
        app: &mut App,
        ctx: &egui::Context,
        view: fn(&mut App, &mut egui::Ui),
        section: &str,
        title: &str,
        uri: &str,
        labels: &[&str],
    ) {
        view_frame(ctx, app, vec![], view);
        let text = view_frame(ctx, app, vec![], view);
        let below = text
            .iter()
            .find(|(text, _)| text == section)
            .unwrap()
            .1
            .bottom();
        let pos = text
            .iter()
            .find(|(text, rect)| text == title && rect.top() >= below)
            .unwrap_or_else(|| panic!("{title} in {section}"))
            .1
            .center();
        let earlier_card = text
            .iter()
            .find(|(_, rect)| (rect.center().y - pos.y).abs() < 1.0 && rect.center().x < pos.x)
            .map(|(_, rect)| rect.center());
        app.actions.clear();
        view_frame(
            ctx,
            app,
            pointer_click(pos, egui::PointerButton::Secondary),
            view,
        );
        // A hovered Play button must not change which item owns the open menu.
        if let Some(pos) = earlier_card {
            view_frame(ctx, app, vec![egui::Event::PointerMoved(pos)], view);
        }
        let text = view_frame(ctx, app, vec![], view);
        // Drawing may request page metadata, independently of the menu gesture.
        app.actions
            .retain(|action| !matches!(action, Action::RequestPlayCounts(_)));
        assert!(
            app.actions.is_empty(),
            "right-click must not navigate or play"
        );
        for label in labels {
            assert!(
                text.iter().any(|(text, _)| text == label),
                "{section}: missing {label}"
            );
        }
        let copy = text
            .iter()
            .find(|(text, _)| text == "Copy link")
            .unwrap_or_else(|| panic!("{section}: no menu for {title}"));
        view_frame(
            ctx,
            app,
            pointer_click(copy.1.center(), egui::PointerButton::Primary),
            view,
        );
        app.actions
            .retain(|action| !matches!(action, Action::RequestPlayCounts(_)));
        assert!(matches!(app.actions.as_slice(), [Action::CopyLink(link)] if link == uri));
    }

    #[test]
    fn artist_direct_link_uses_only_matching_album_credits_when_the_profile_fails() {
        let (ctx, mut app) = accessible_app("artist-direct-link");
        app.offline = false;
        app.network_reachable = true;
        app.library.artists.items.clear();
        app.search.results = Loadable::NotLoaded;
        app.home.top_artists = Loadable::NotLoaded;
        assert!(app.known_artist("art0").is_none());
        let page = app.artist_pages.get_mut("art0").unwrap();
        page.artist = Loadable::Failed("Try again later.".into());
        page.top_tracks = Loadable::Loaded(Vec::<Track>::new().into());
        let list = page
            .albums
            .get_mut(DiscographyFilter::All.groups())
            .unwrap();
        list.items[0].artists = vec![artist_ref(1), artist_ref(0)];
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::artist::show(app, ui, "art0", None);
        let size = egui::vec2(460.0, 1700.0);
        view_frame_sized(&ctx, &mut app, vec![], view, size);
        let frame = view_frame_sized(&ctx, &mut app, vec![], view, size);
        assert!(
            frame
                .iter()
                .any(|(s, rect)| s == &artist(0).name && rect.top() < 300.0)
        );
        assert!(frame.iter().any(|(s, _)| s == &album(0).name));
        app.backend.shutdown();
    }

    #[test]
    fn artist_header_failure_keeps_available_songs_and_releases_interactive() {
        let (ctx, mut app) = accessible_app("artist-header-failure");
        app.offline = false;
        app.network_reachable = true;
        app.locale = crate::i18n::Locale::English;
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::artist::show(app, ui, "art0", None);
        let size = egui::vec2(460.0, 1700.0);
        for state in [
            Loadable::Loading,
            Loadable::Failed("Spotify has temporarily limited requests. Try again later.".into()),
        ] {
            app.artist_pages.get_mut("art0").unwrap().artist = state;
            view_frame_sized(&ctx, &mut app, vec![], view, size);
            let frame = view_frame_sized(&ctx, &mut app, vec![], view, size);
            assert!(frame.iter().any(|(s, _)| s == &artist(0).name));
            assert!(frame.iter().any(|(s, _)| s == &track(0).name));
            let card = sidebar_text(&frame, &album(0).name);
            app.actions.clear();
            view_frame_sized(
                &ctx,
                &mut app,
                pointer_click(card.center(), egui::PointerButton::Primary),
                view,
                size,
            );
            assert!(
                app.actions
                    .iter()
                    .any(|a| matches!(a,Action::Open(Page::Album(id)) if id=="alb0"))
            );
        }
        let frame = view_frame_sized(&ctx, &mut app, vec![], view, size);
        let button = sidebar_text(&frame, "Retry");
        assert!(button.right() <= size.x);
        app.actions.clear();
        view_frame_sized(
            &ctx,
            &mut app,
            pointer_click(button.center(), egui::PointerButton::Primary),
            view,
            size,
        );
        assert!(
            app.actions
                .iter()
                .any(|a| matches!(a,Action::RetryArtistHeader(id) if id=="art0"))
        );
        app.backend.shutdown();
    }

    #[test]
    fn card_ids_stay_stable_across_hover_and_clipping() {
        use crate::ui::widgets::{CardCover, card};
        let (ctx, mut app) = accessible_app("card-id-stability");
        let draw = |playing, clipped| {
            let mut id = None;
            let mut output = ctx.run_ui(Default::default(), |ui| {
                ui.horizontal(|ui| {
                    let original = ui.clip_rect();
                    if clipped {
                        ui.set_clip_rect(egui::Rect::NOTHING);
                    }
                    card(ui, &app, None, "A", "", CardCover::square(playing));
                    ui.set_clip_rect(original);
                    let next = card(ui, &app, None, "B", "", CardCover::square(false));
                    id = Some(next.response.id);
                });
            });
            output.textures_delta.clear();
            id.unwrap()
        };
        let id = draw(true, false);
        assert_eq!(id, draw(false, true));
        assert_eq!(id, draw(false, false));
        app.backend.shutdown();
    }

    #[test]
    fn discography_opens_each_same_named_edition_once() {
        let (ctx, mut app) = accessible_app("discography-same-name");
        let page = app.artist_pages.get_mut("art0").unwrap();
        page.view.expanded_releases = true;
        let albums = &mut page
            .albums
            .get_mut(DiscographyFilter::All.groups())
            .unwrap()
            .items;
        albums.truncate(2);
        for album in albums.iter_mut() {
            album.name = "Echo".into();
        }
        albums.push(albums[0].clone());
        let view =
            |app: &mut App, ui: &mut egui::Ui| crate::ui::artist::show(app, ui, "art0", None);
        let size = egui::vec2(1024.0, 1700.0);
        view_frame_sized(&ctx, &mut app, vec![], view, size);
        let frame = view_frame_sized(&ctx, &mut app, vec![], view, size);
        let cards: Vec<_> = frame.iter().filter(|(s, _)| s == "Echo").collect();
        assert_eq!(cards.len(), 2);
        assert!(cards[0].1.right() < cards[1].1.left());
        for (index, (_, rect)) in cards.into_iter().enumerate() {
            view_frame_sized(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(rect.center())],
                view,
                size,
            );
            app.actions.clear();
            view_frame_sized(
                &ctx,
                &mut app,
                pointer_click(rect.center(), egui::PointerButton::Primary),
                view,
                size,
            );
            let opened = app.actions.iter().find_map(|action| match action {
                Action::Open(Page::Album(id)) => Some(id.as_str()),
                _ => None,
            });
            assert_eq!(opened, Some(album(index).id.as_str()));
        }
        app.backend.shutdown();
    }

    #[test]
    fn artist_music_shelf_switches_between_ranking_and_catalog_without_refetching() {
        let (ctx, mut app) = accessible_app("ranked-discography");
        app.locale = crate::i18n::Locale::English;
        fn view(app: &mut App, ui: &mut egui::Ui) {
            crate::ui::artist::show(app, ui, "art0", None);
        }
        let mut sample = album(0);
        sample.name = "Ranked first".into();
        app.demo_artist_metadata(
            artist(0).uri,
            crate::session_reads::PageMetadata {
                artist_profile: crate::session_reads::ArtistProfile {
                    ranked_releases: vec![sample, album(1)].into(),
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        let draw = |app: &mut App, events| view_frame(&ctx, app, events, view);
        let click = |app: &mut App, label: &str| {
            let frame = draw(app, vec![]);
            let pos = sidebar_text(&frame, label).center();
            app.actions.clear();
            draw(app, pointer_click(pos, egui::PointerButton::Primary));
            draw(app, vec![])
        };
        draw(&mut app, vec![]);
        let start = draw(&mut app, vec![]);
        assert!(start.iter().any(|(s, _)| s == "Popular releases"));
        assert!(!start.iter().any(|(s, _)| s == "Compilations"));
        click(&mut app, "Ranked first");
        assert!(
            app.actions
                .iter()
                .any(|a| matches!(a,Action::Open(Page::Album(id)) if id=="alb0"))
        );
        let expanded = click(&mut app, "Show all");
        assert!(expanded.iter().any(|(s, _)| s == "Compilations"));
        assert!(!expanded.iter().any(|(s, _)| s == "Ranked first"));
        assert!(app.actions.is_empty());
        let collapsed = click(&mut app, "Show less");
        assert!(collapsed.iter().any(|(s, _)| s == "Ranked first"));
        assert!(!collapsed.iter().any(|(s, _)| s == "Compilations"));
        app.demo_artist_metadata(artist(0).uri, Default::default());
        let fallback = draw(&mut app, vec![]);
        assert!(
            !fallback
                .iter()
                .any(|(s, _)| s == "Popular releases" || s == "Ranked first")
        );
        assert!(fallback.iter().any(|(s, _)| s == "All"));
        app.backend.shutdown();
    }

    #[test]
    fn library_and_discography_cards_open_their_own_menus() {
        for (page, section, title, uri, labels) in [
            (
                Page::Albums,
                "Albums",
                album(1).name,
                album(1).uri,
                vec!["Add to queue", "Shuffle play"],
            ),
            (
                Page::Artists,
                "Artists",
                artist(1).name,
                artist(1).uri,
                vec!["Follow"],
            ),
            (
                Page::Podcasts,
                "Podcasts",
                show(1).name,
                show(1).uri,
                vec!["Add to Your Library"],
            ),
            (
                Page::Artist("art0".into()),
                "Music",
                album(1).name,
                album(1).uri,
                vec!["Add to queue", "Shuffle play"],
            ),
            (
                Page::Artist("art0".into()),
                "Fans also like",
                artist(2).name,
                artist(2).uri,
                vec!["Follow"],
            ),
        ] {
            let (ctx, mut app) = accessible_app(&format!("library-card-{section}"));
            app.open(page);
            fn view(app: &mut App, ui: &mut egui::Ui) {
                if let Page::Artist(id) = app.page().clone() {
                    crate::ui::artist::show(app, ui, &id, None);
                } else {
                    crate::ui::library::show(app, ui, app.page().clone());
                }
            }
            check_card_menu(&mut app, &ctx, view, section, &title, &uri, &labels);
            app.backend.shutdown();
        }
    }

    #[test]
    fn a_search_result_song_plays_on_its_own_not_the_other_results() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("search-song-plays-alone");
        app.open(Page::Search);
        app.search.filter = SearchFilter::Songs;
        let Loadable::Loaded(results) = &app.search.results else {
            panic!("demo search results");
        };
        let songs = results.tracks.as_ref().expect("demo songs").items.clone();
        assert!(songs.len() > 2, "the demo needs several results");
        let chosen = PlayableItem::from(songs[1].clone());
        let label = format!("Play {}, {}", chosen.name(), chosen.subtitle());
        // Only the search view: its actions stay queued instead of being applied.
        let render = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::search::show(app, ui),
            );
            output.textures_delta.clear();
            output
                .platform_output
                .accesskit_update
                .expect("screen-reader tree")
        };
        render(&mut app, vec![]);
        let tree = render(&mut app, vec![]);
        let row = accessible_node(&tree, &label, Role::Button);
        app.actions.clear();
        render(
            &mut app,
            vec![accessible_action(row, AccessibleAction::Click, None)],
        );
        let played = app.actions.iter().find_map(|action| match action {
            crate::model::Action::PlayFromRow {
                context: RowContext::Uris(uris),
                uri,
                ..
            } => Some((uris.to_vec(), uri.clone())),
            _ => None,
        });
        assert_eq!(
            played,
            Some((vec![chosen.uri().to_string()], chosen.uri().to_string())),
            "a search result is not a queue of the other results"
        );
        app.backend.shutdown();
    }

    #[test]
    fn search_playlist_menu_opens_the_owner_without_starting_playback() {
        let (ctx, mut app) = accessible_app("profile-owner-menu");
        app.locale = crate::i18n::Locale::English;
        app.search.filter = SearchFilter::Playlists;
        let view = crate::ui::search::show;
        let editorial = playlist(0);
        assert!(editorial.owned_by("spotify"));
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let at = sidebar_text(&painted, &editorial.name).center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(at, egui::PointerButton::Secondary),
            view,
        );
        let menu = view_frame(&ctx, &mut app, vec![], view);
        let owner = sidebar_text(&menu, "View owner’s profile").center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(owner, egui::PointerButton::Primary),
            view,
        );
        assert!(matches!(app.actions.as_slice(), [Action::Open(Page::User(id))] if id=="spotify"));
        app.backend.shutdown();
    }

    #[test]
    fn search_shelves_and_filtered_grids_open_item_menus() {
        for (filter, title, uri, labels) in [
            (
                SearchFilter::Artists,
                artist(1).name,
                artist(1).uri,
                vec!["Follow"],
            ),
            (
                SearchFilter::Albums,
                album(0).name,
                album(0).uri,
                vec!["Add to queue", "Add to Your Library"],
            ),
            (
                SearchFilter::Playlists,
                playlist(1).name,
                playlist(1).uri,
                vec!["Edit details", "Delete"],
            ),
            (
                SearchFilter::Podcasts,
                show(0).name,
                show(0).uri,
                vec!["Add to Your Library"],
            ),
        ] {
            for selected in [SearchFilter::All, filter] {
                let (ctx, mut app) =
                    accessible_app(&format!("search-card-{selected:?}-{filter:?}"));
                app.saved.clear();
                app.search.filter = selected;
                // Keep matching artist subtitles in song rows out of the card lookup.
                if let Loadable::Loaded(results) = &mut app.search.results {
                    let results = Arc::make_mut(results);
                    results.tracks = None;
                    results.episodes = None;
                }
                let section = if selected == SearchFilter::All {
                    filter.label(crate::i18n::Locale::English)
                } else {
                    "All".into()
                };
                check_card_menu(
                    &mut app,
                    &ctx,
                    crate::ui::search::show,
                    &section,
                    &title,
                    &uri,
                    &labels,
                );
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn home_json_hides_only_the_chosen_recommendation_shelves() {
        let (ctx, mut app) = accessible_app("home-json-visibility");
        let view = crate::ui::home::show;
        for (made_for_you, recommendations) in
            [(true, true), (false, true), (true, false), (false, false)]
        {
            app.settings.home = serde_json::from_str(&format!(
                r#"{{"made_for_you":{{"visible":{made_for_you}}},"recommendations":{{"visible":{recommendations}}}}}"#
            )).unwrap();
            let size = egui::vec2(1280.0, 3200.0);
            view_frame_sized(&ctx, &mut app, vec![], view, size);
            let text = view_frame_sized(&ctx, &mut app, vec![], view, size);
            for (label, expected) in [
                ("Made for you", made_for_you),
                ("Your top mixes", made_for_you),
                ("New releases", true),
                ("Recommended for you", recommendations),
                ("Liked Songs", true),
                ("Recently played", true),
                ("Your top artists", true),
                ("Your top songs", true),
            ] {
                assert_eq!(
                    text.iter().any(|(text, _)| text == label),
                    expected,
                    "{label}, made_for_you={made_for_you}, recommendations={recommendations}"
                );
            }
        }
        app.backend.shutdown();
    }

    /// #907: the New releases page lists the releases' songs, newest
    /// release first, under a Play button.
    #[test]
    fn the_new_releases_page_lists_the_songs_of_the_releases() {
        let (ctx, mut app) = accessible_app("new-releases-page");
        let view = crate::ui::new_releases::page;
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let first = app.home.new_release_tracks.get().unwrap()[0].clone();
        assert_eq!(
            first.album.as_ref().map(|album| album.uri.as_str()),
            app.home
                .new_releases
                .get()
                .unwrap()
                .first()
                .map(|album| album.uri.as_str())
        );
        for label in ["New releases", first.name.as_str()] {
            assert!(
                text.iter().any(|(text, _)| text == label),
                "{label} missing from {:?}",
                text.iter().map(|(text, _)| text).collect::<Vec<_>>()
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn home_sections_open_from_their_own_link_and_keep_card_destinations() {
        use crate::model::{Action, HomeSection};
        use crate::ui::home;
        fn grid(app: &mut App, ui: &mut egui::Ui) {
            let Page::HomeSection(section) = *app.page() else {
                panic!("missing section")
            };
            home::section_page(app, ui, section);
        }

        assert_eq!(Page::decode("home:unknown"), None);
        for (section, heading, title, target) in [
            (
                HomeSection::MadeForYou,
                "Made for you",
                playlist(0).name,
                Page::Playlist(playlist(0).id),
            ),
            (
                HomeSection::TopMixes,
                "Your top mixes",
                top_mix(0).name,
                Page::Playlist(top_mix(0).id),
            ),
            (
                HomeSection::Recent,
                "Recently played",
                track(5).name,
                Page::Album(track(5).album.unwrap().id),
            ),
            (
                HomeSection::TopArtists,
                "Your top artists",
                artist(0).name,
                Page::Artist(artist(0).id),
            ),
        ] {
            let (ctx, mut app) = accessible_app(&format!("home-grid-{section:?}"));
            app.locale = crate::i18n::Locale::English;
            app.open(Page::Home);
            let page = Page::HomeSection(section);
            assert_eq!(Page::decode(&page.encode()), Some(page.clone()));
            let size = egui::vec2(918.0, 3400.0);
            view_frame_sized(&ctx, &mut app, vec![], home::show, size);
            let painted = view_frame_sized(&ctx, &mut app, vec![], home::show, size);
            let header = sidebar_text(&painted, heading);
            let (_, link) = painted
                .iter()
                .find(|(t, r)| t == "Show all" && (r.center().y - header.center().y).abs() < 7.0)
                .unwrap_or_else(|| panic!("missing Show all for {heading}"));
            assert!(header.right() < link.left() && (size.x - link.right()).abs() < 2.0);
            app.actions.clear();
            view_frame_sized(
                &ctx,
                &mut app,
                pointer_click(link.center(), egui::PointerButton::Primary),
                home::show,
                size,
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(p)] if p == &page),
                "{heading}"
            );
            app.actions.clear();
            let generation = app.home.generation;
            app.open(page.clone());
            assert_eq!(generation, app.home.generation);
            view_frame_sized(&ctx, &mut app, vec![], grid, size);
            let cards = view_frame_sized(&ctx, &mut app, vec![], grid, size);
            sidebar_text(&cards, heading);
            let card = sidebar_text(&cards, &title);
            app.actions.clear();
            view_frame_sized(
                &ctx,
                &mut app,
                pointer_click(card.center(), egui::PointerButton::Primary),
                grid,
                size,
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(p)] if p == &target),
                "{title}"
            );
            app.actions.clear();
            app.apply(Action::Back, &ctx);
            assert_eq!(app.page(), &Page::Home);
            app.backend.shutdown();
        }
    }

    #[test]
    fn personalized_home_uses_display_names_and_distinguishes_show_all_links() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("personalized-home");
        app.locale = crate::i18n::Locale::English;
        app.home.made_for_you_personalized = true;
        for (name, width, displayed) in [
            (Some("  Taylor  "), 918.0, true),
            (Some("Taylor"), 380.0, false),
            (Some("   "), 918.0, false),
            (None, 918.0, false),
        ] {
            app.user.as_mut().unwrap().display_name = name.map(String::from);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 3400.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::home::show(&mut app, ui),
            );
            output.textures_delta.clear();
            let tree = output.platform_output.accesskit_update.unwrap();
            accessible_node(&tree, "Show all — Made for you", Role::Link);
            accessible_node(&tree, "Show all — Your top mixes", Role::Link);
            accessible_node(
                &tree,
                if displayed { "Taylor" } else { "Made for you" },
                Role::Link,
            );
            assert!(
                !tree
                    .nodes
                    .iter()
                    .any(|(_, node)| node.role() == Role::Link && node.label() == app.user_id())
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn home_cards_open_item_menus() {
        for (section, title, uri, labels) in [
            (
                "All".to_string(),
                playlist(1).name,
                playlist(1).uri,
                vec!["Edit details", "Delete"],
            ),
            (
                "All".to_string(),
                playlist(0).name,
                playlist(0).uri,
                vec!["Remove from Your Library"],
            ),
            (
                "Made for you".into(),
                playlist(0).name,
                playlist(0).uri,
                vec!["Remove from Your Library"],
            ),
            (
                "Made for you".into(),
                playlist(1).name,
                playlist(1).uri,
                vec!["Edit details", "Delete"],
            ),
            (
                "Your top mixes".into(),
                top_mix(0).name,
                top_mix(0).uri,
                vec!["Go to playlist radio"],
            ),
            (
                "New releases".into(),
                album(0).name,
                album(0).uri,
                vec!["Add to queue", "Go to album radio"],
            ),
            (
                "Recently played".into(),
                track(5).name,
                track(5).uri,
                vec!["Add to queue", "Add to playlist", "Go to song radio"],
            ),
            (
                "Your top artists".into(),
                artist(1).name,
                artist(1).uri,
                vec!["Follow"],
            ),
        ] {
            let (ctx, mut app) = accessible_app(&format!("home-card-{section}-{title}"));
            check_card_menu(
                &mut app,
                &ctx,
                crate::ui::home::show,
                &section,
                &title,
                &uri,
                &labels,
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn home_refresh_cancels_clicks_on_replaced_tiles() {
        let (ctx, mut app) = accessible_app("tile-refresh");
        let draw = |app: &mut App, events| {
            app.actions.clear();
            view_frame(&ctx, app, events, crate::ui::home::show)
        };
        draw(&mut app, vec![]);
        let text = draw(&mut app, vec![]);
        let pos = sidebar_text(&text, &playlist(1).name).center();
        let mut press = pointer_click(pos, egui::PointerButton::Primary);
        let release = press.pop().unwrap();
        draw(&mut app, press);
        app.home.recently_played.get_mut().unwrap()[0]
            .context
            .as_mut()
            .unwrap()
            .uri = playlist(2).uri;
        let changed = draw(&mut app, vec![release]);
        assert!(sidebar_text(&changed, &playlist(2).name).contains(pos));
        assert!(
            app.actions.is_empty(),
            "opened a replacement tile: {:?}",
            app.actions
        );
        draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
        assert!(
            matches!(app.actions.as_slice(), [Action::Open(Page::Playlist(id))] if id == "pl2")
        );

        // In the 1280-point fixture the first tile ends at x=311.
        let play = egui::pos2(279.0, pos.y);
        for _ in 0..15 {
            draw(&mut app, vec![egui::Event::PointerMoved(play)]);
        }
        let mut press = pointer_click(play, egui::PointerButton::Primary);
        let release = press.pop().unwrap();
        draw(&mut app, press);
        app.home.recently_played.get_mut().unwrap()[0]
            .context
            .as_mut()
            .unwrap()
            .uri = playlist(3).uri;
        draw(&mut app, vec![release]);
        assert!(
            app.actions.is_empty(),
            "played a replacement tile: {:?}",
            app.actions
        );
        draw(&mut app, pointer_click(play, egui::PointerButton::Primary));
        assert!(
            matches!(app.actions.as_slice(), [Action::PlayContext { uri, .. }] if uri == &playlist(3).uri),
            "{:?}",
            app.actions
        );
    }

    #[test]
    fn home_refresh_cancels_navigation_and_play_on_replaced_shelf_cards() {
        use crate::model::HomeSection;
        use crate::ui::home;
        fn grid(app: &mut App, ui: &mut egui::Ui) {
            home::section_page(app, ui, HomeSection::TopMixes);
        }

        for play in [true, false] {
            let (ctx, mut app) = accessible_app("shelf-refresh");
            app.open(Page::HomeSection(HomeSection::TopMixes));
            let draw = |app: &mut App, events| {
                app.actions.clear();
                view_frame(&ctx, app, events, grid)
            };
            draw(&mut app, vec![]);
            let title = sidebar_text(&draw(&mut app, vec![]), &top_mix(0).name);
            let pos = if play {
                egui::pos2(
                    title.left() + crate::ui::widgets::CARD_ART - 28.0,
                    title.top() - 38.0,
                )
            } else {
                title.center()
            };
            for _ in 0..18 {
                draw(&mut app, vec![egui::Event::PointerMoved(pos)]);
            }
            let mut press = pointer_click(pos, egui::PointerButton::Primary);
            let release = press.pop().unwrap();
            draw(&mut app, press);
            let mixes = app.home.top_mixes.get_mut().unwrap();
            mixes[0].id = "replacement".into();
            mixes[0].uri = "spotify:playlist:replacement".into();
            draw(&mut app, vec![release]);
            assert!(
                app.actions.is_empty(),
                "activated a replacement card: {:?}",
                app.actions
            );
            draw(&mut app, pointer_click(pos, egui::PointerButton::Primary));
            if play {
                assert!(
                    matches!(app.actions.as_slice(), [Action::PlayContext { uri, .. }] if uri == "spotify:playlist:replacement"),
                    "{:?}",
                    app.actions
                );
            } else {
                assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::Playlist(id))] if id == "replacement")
                );
            }
        }
    }

    #[test]
    fn hovering_the_home_cover_keeps_navigation_separate_from_playback() {
        let (ctx, mut app) = accessible_app("home-cover-navigation");
        let view = crate::ui::home::show;
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let label = text
            .iter()
            .find(|(text, _)| text == "Liked Songs")
            .unwrap()
            .1;
        let cover = egui::pos2(label.left() - 34.0, label.center().y);
        for _ in 0..3 {
            view_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(cover)], view);
        }
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(cover, egui::PointerButton::Primary),
            view,
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::Open(Page::LikedSongs)]),
            "{:?}",
            app.actions
        );
        app.backend.shutdown();
    }

    #[test]
    fn home_filters_fit_the_panel_and_open_podcasts_in_every_language() {
        use crate::i18n::{gettext, pgettext};
        use egui::accesskit::Role;
        for &locale in crate::i18n::LOCALES {
            let (ctx, mut app) = accessible_app("home-filters");
            app.locale = locale;
            let draw = |app: &mut App, width, events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 600.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| crate::ui::home::show(app, ui),
                );
                out.textures_delta.clear();
                out.platform_output.accesskit_update.unwrap()
            };
            for width in [640.0, 216.0] {
                draw(&mut app, width, vec![]);
                let tree = draw(&mut app, width, vec![]);
                let [all, music, podcasts] = [
                    pgettext(locale, "filter", "All"),
                    gettext(locale, "Music"),
                    gettext(locale, "Podcasts"),
                ]
                .map(|label| {
                    let id = accessible_node(&tree, &label, Role::Button);
                    let bounds = tree
                        .nodes
                        .iter()
                        .find(|(i, _)| *i == id)
                        .unwrap()
                        .1
                        .bounds()
                        .unwrap();
                    assert!(
                        bounds.x0 >= 0.0 && bounds.x1 <= f64::from(width),
                        "{locale:?} {label:?} clipped at {width}: {bounds:?}"
                    );
                    bounds
                });
                if width == 640.0 {
                    assert_eq!(all.y0, music.y0);
                    assert_eq!(music.y0, podcasts.y0);
                } else {
                    let pos = egui::pos2(
                        podcasts.x1 as f32 - 4.0,
                        ((podcasts.y0 + podcasts.y1) / 2.0) as f32,
                    );
                    let tree = draw(
                        &mut app,
                        width,
                        pointer_click(pos, egui::PointerButton::Primary),
                    );
                    accessible_node(&tree, &gettext(locale, "Episodes"), Role::Button);
                }
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn compact_home_keeps_short_single_word_labels_on_one_line() {
        let (ctx, mut app) = accessible_app("compact-home-labels");
        app.locale = crate::i18n::Locale::German;
        let mut draw = |width| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 600.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::home::show(&mut app, ui),
            );
            out.textures_delta.clear();
            out
        };
        for width in [624.0, 660.0, 1100.0] {
            draw(width);
            let out = draw(width);
            let label = out
                .shapes
                .iter()
                .find_map(|s| painted_label(&s.shape, "Lieblingssongs"))
                .unwrap();
            assert_eq!(
                label.galley.rows.len(),
                1,
                "width {width}, {:?}",
                label.galley.size()
            );
            assert!(!label.galley.elided, "width {width}");
        }
        app.backend.shutdown();
    }

    #[test]
    fn home_liked_songs_tile_keeps_its_primary_click_only() {
        let (ctx, mut app) = accessible_app("home-liked-tile");
        let view = crate::ui::home::show;
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let pos = text
            .iter()
            .find(|(text, _)| text == "Liked Songs")
            .unwrap()
            .1
            .center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(pos, egui::PointerButton::Secondary),
            view,
        );
        let text = view_frame(&ctx, &mut app, vec![], view);
        assert!(app.actions.is_empty());
        assert!(!text.iter().any(|(text, _)| text == "Copy link"));
        view_frame(
            &ctx,
            &mut app,
            pointer_click(pos, egui::PointerButton::Primary),
            view,
        );
        assert!(matches!(
            app.actions.as_slice(),
            [Action::Open(Page::LikedSongs)]
        ));
        app.backend.shutdown();
    }

    fn frame_events(ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.frame_ui(ui);
        });
        output.textures_delta.clear();
    }

    /// The rolled-up player keeps the real analyser, its repaint cadence,
    /// and its local-audio-only behaviour inside the skin's tiny display.
    #[cfg(feature = "demo")]
    #[test]
    fn the_collapsed_winamp_visualizer_draws_and_repaints_only_while_moving() {
        use crate::settings::VisMode;
        let (ctx, mut app) = accessible_app("winamp-shade-vis");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("winamp-bars,shade"));
        let mut frame = 0;
        let mut draw = |app: &mut App| {
            frame += 1;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(f64::from(frame) / 60.0),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(550.0, 28.0),
                    )),
                    ..Default::default()
                },
                |ui| crate::ui::winamp::show(app, ui),
            );
            output.textures_delta.clear();
            output
        };
        let display = egui::Rect::from_min_size(egui::pos2(158.0, 10.0), egui::vec2(76.0, 10.0));
        let pixels = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if display.contains_rect(rect.rect) && rect.rect != display =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let wants_frames = |output: &egui::FullOutput| {
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
                < std::time::Duration::from_millis(100)
        };
        draw(&mut app);
        let bars = draw(&mut app);
        assert!(!pixels(&bars).is_empty(), "local sound draws compact bars");
        assert!(
            wants_frames(&bars),
            "shade mode must keep the animation cadence"
        );
        assert!(!app.winamp.analyser.settled());

        // A loading/live item can have no seek duration. That early return
        // must still report that the visualiser is moving.
        app.local.track.as_mut().unwrap().duration_ms = 0;
        assert!(wants_frames(&draw(&mut app)));

        app.settings.vis = VisMode::Scope;
        let wave = draw(&mut app);
        assert_ne!(pixels(&wave), pixels(&bars));
        assert!(wants_frames(&wave));
        assert!(
            pixels(&wave)
                .iter()
                .any(|rect| rect.top() != pixels(&wave)[0].top())
        );

        app.local.playback = crate::player::Playback::Paused;
        draw(&mut app);
        let paused = draw(&mut app);
        let flat = pixels(&paused);
        assert!(!flat.is_empty());
        assert!(flat.iter().all(|rect| rect.top() == flat[0].top()));
        assert!(
            !wants_frames(&paused),
            "a paused scope needs no animation frames"
        );

        app.settings.vis = VisMode::Off;
        draw(&mut app);
        let off = draw(&mut app);
        assert!(pixels(&off).is_empty());
        assert!(!wants_frames(&off));

        // A remote device must not display the old samples left in the tap.
        app.local = Default::default();
        assert!(app.now_playing().is_some_and(|now| !now.local));
        app.settings.vis = VisMode::Bars;
        app.winamp.analyser.reset();
        draw(&mut app);
        let remote = draw(&mut app);
        assert!(pixels(&remote).is_empty());
        assert!(!wants_frames(&remote));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn clicking_the_collapsed_visualizer_cycles_without_unshading_or_seeking() {
        use crate::settings::VisMode;
        let (ctx, mut app) = accessible_app("winamp-shade-vis-click");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("winamp-bars,shade"));
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        crate::ui::winamp::initial_size(&app.settings, &app.winamp.skin),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::winamp::show(app, ui),
            );
            output.textures_delta.clear();
        };
        // The hit target scales with the skin, and remains active when off.
        for scale in 1..=4 {
            app.settings.skin_scale = Some(scale);
            for mode in [VisMode::Bars, VisMode::Scope, VisMode::Off] {
                app.settings.vis = mode;
                draw(&mut app, Vec::new());
                draw(&mut app, Vec::new());
                app.actions.clear();
                let at = egui::pos2(98.0, 7.0) * f32::from(scale);
                draw(&mut app, pointer_click(at, egui::PointerButton::Primary));
                assert!(matches!(app.actions.as_slice(), [Action::CycleVisualiser]));
                assert!(app.settings.winamp_shaded);
                assert!(!app.winamp.time_remaining);
            }
        }
        app.backend.shutdown();
    }

    /// A click just past the end of the mini player's volume bar is near
    /// the balance slider, which egui would hand it to, but it leaves the
    /// balance alone; a click on the balance slider's own track still moves
    /// it (#804).
    #[cfg(feature = "demo")]
    #[test]
    fn a_click_beside_the_balance_slider_leaves_the_balance_centred() {
        let (ctx, mut app) = accessible_app("winamp-balance-halo");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("winamp"));
        let draw = |app: &mut App, events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(550.0, 232.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
        };
        draw(&mut app, Vec::new());
        draw(&mut app, Vec::new());
        // Two points per skin pixel. The volume bar ends at x 175 and the
        // balance slider starts at 177, both centred on y 63.5.
        let y = 63.5 * 2.0;
        for x in [175.6, 176.4, 176.9] {
            draw(
                &mut app,
                pointer_click(egui::pos2(x * 2.0, y), egui::PointerButton::Primary),
            );
            draw(&mut app, Vec::new());
            assert_eq!(app.settings.balance, 0.0, "a click at x {x}");
        }
        // Just outside the slider, above and below.
        for dy in [-8.0, 8.0] {
            draw(
                &mut app,
                pointer_click(
                    egui::pos2(200.0 * 2.0, y + dy * 2.0),
                    egui::PointerButton::Primary,
                ),
            );
            draw(&mut app, Vec::new());
            assert_eq!(app.settings.balance, 0.0, "a click {dy} skin pixels off");
        }
        // The right end of the balance track.
        draw(
            &mut app,
            pointer_click(egui::pos2(214.0 * 2.0, y), egui::PointerButton::Primary),
        );
        draw(&mut app, Vec::new());
        assert_eq!(app.settings.balance, 1.0);
        app.backend.shutdown();
    }

    #[test]
    fn zoomed_login_keeps_account_controls_inside_the_window() {
        use egui::accesskit::Role;
        for &locale in crate::i18n::LOCALES {
            let (ctx, mut app, _) = blank_app("zoomed-login");
            app.backend.set_offline(true);
            app.locale = locale;
            app.auth = AuthStatus::SignedOut;
            let draw = |app: &mut App, events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(304.0, 208.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| crate::ui::login::show(app, ui, false),
                );
                out.textures_delta.clear();
                out.platform_output.accesskit_update.unwrap()
            };
            for manual in [false, true] {
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique("login-steps-open"), manual));
                draw(&mut app, vec![]);
                let tree = draw(&mut app, vec![]);
                let mut visible_button = false;
                let mut visible_field = false;
                for (_, node) in &tree.nodes {
                    if matches!(node.role(), Role::Button | Role::TextInput | Role::Link)
                        && let Some(bounds) = node.bounds()
                    {
                        assert!(
                            bounds.x0 >= 20.5 && bounds.x1 <= 283.5,
                            "clipped {:?} in {locale:?}: {bounds:?}",
                            node.label()
                        );
                        // The first action and the manual field must fit above
                        // the fold. Extra instructions scroll below them.
                        if bounds.y0 >= 38.5 && bounds.y1 <= 169.5 {
                            visible_button |= node.role() == Role::Button;
                            visible_field |= node.role() == Role::TextInput;
                        }
                    }
                }
                assert!(visible_button, "{locale:?}, manual={manual}");
                assert_eq!(visible_field, manual);
            }
            app.auth = AuthStatus::WaitingForBrowser {
                url: "https://example.invalid/".into(),
            };
            draw(
                &mut app,
                vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
            );
            assert!(matches!(app.actions.as_slice(), [Action::CancelSignIn]));
            assert!(app.settings.web_client_id.is_none());
            app.backend.shutdown();
        }
    }

    #[cfg(windows)]
    #[test]
    fn manual_setup_translates_the_secret_warning_and_helper_actions() {
        use crate::i18n::{LOCALES, Locale, gettext};
        use egui::accesskit::Role;
        let mut clipped = Vec::new();
        for &locale in LOCALES {
            let (ctx, mut app, _) = blank_app("manual-language");
            app.backend.set_offline(true);
            app.locale = locale;
            app.auth = AuthStatus::SignedOut;
            app.actions.clear();
            ctx.data_mut(|d| {
                d.insert_temp(egui::Id::unique("login-steps-open"), true);
                d.insert_temp(egui::Id::unique("login-id-draft"), String::new());
            });
            let warning = gettext(
                locale,
                "Paste the app URL or Client ID. Never paste Client Secret.",
            );
            assert!(warning.contains("Client ID") && warning.contains("Client Secret"));
            if locale != Locale::English {
                assert_ne!(
                    warning, "Paste the app URL or Client ID. Never paste Client Secret.",
                    "{locale:?}"
                );
            }
            for size in [egui::vec2(760.0, 520.0), egui::vec2(304.0, 208.0)] {
                let mut draw = || {
                    let mut out = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| crate::ui::login::show(&mut app, ui, false),
                    );
                    out.textures_delta.clear();
                    assert!(out.platform_output.commands.is_empty());
                    out.platform_output.accesskit_update.unwrap()
                };
                draw();
                let tree = draw();
                assert!(
                    tree.nodes
                        .iter()
                        .any(|(_, n)| [n.label(), n.value()].contains(&Some(warning.as_ref()))),
                    "{locale:?} {size:?}"
                );
                if size.y == 520.0 {
                    let bounds = tree
                        .nodes
                        .iter()
                        .find(|(_, n)| {
                            [n.label(), n.value()]
                                .into_iter()
                                .flatten()
                                .any(|text| text.contains("Web API"))
                        })
                        .and_then(|(_, n)| n.bounds())
                        .expect("Web API instruction");
                    if bounds.y1 > 432.0 {
                        clipped.push((locale, bounds.y1));
                    }
                }
                for (action, role) in [
                    ("Fill form", Role::Button),
                    ("Get ID after saving", Role::Link),
                ] {
                    let label = gettext(locale, action);
                    if locale != Locale::English {
                        assert_ne!(action, label, "{locale:?}");
                    }
                    let id = accessible_node(&tree, &label, role);
                    let bounds = tree
                        .nodes
                        .iter()
                        .find(|(node_id, _)| *node_id == id)
                        .unwrap()
                        .1
                        .bounds()
                        .unwrap();
                    assert!(
                        bounds.x0 >= 0.0 && bounds.x1 <= f64::from(size.x),
                        "{locale:?} {label} {bounds:?}"
                    );
                }
            }
            assert!(app.actions.is_empty());
            app.backend.shutdown();
        }
        assert!(clipped.is_empty(), "Web API clipped: {clipped:?}");
    }

    #[cfg(windows)]
    #[test]
    fn translated_windows_login_retry_keeps_the_registration_until_reset() {
        use crate::auth::BrowserInterruption;
        use crate::backend::SignInProblem;
        use crate::i18n::{LOCALES, Locale, gettext};
        use egui::accesskit::{Action as A, Role};
        for &locale in LOCALES {
            let (ctx, mut app, _) = blank_app("translated-retry");
            app.backend.set_offline(true);
            app.locale = locale;
            app.auth = AuthStatus::SignedOut;
            app.actions.clear();
            let draw = |app: &mut App, events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 520.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| crate::ui::login::show(app, ui, false),
                );
                out.textures_delta.clear();
                assert!(out.platform_output.commands.is_empty());
                out.platform_output.accesskit_update.unwrap()
            };
            let label = |source: &'static str| {
                let text = gettext(locale, source);
                if locale != Locale::English {
                    assert_ne!(text, source, "{locale:?}");
                }
                text
            };
            if !option_env!("SPOTIRUST_CLIENT_ID").is_some_and(crate::auth::looks_like_client_id) {
                draw(&mut app, vec![]);
                let tree = draw(&mut app, vec![]);
                accessible_node(&tree, &label("Connect Spotify"), Role::Button);
            }
            let id = "abcdef0123456789abcdef0123456789";
            app.retry_client_id = Some(id.into());
            for reason in [
                BrowserInterruption::TimedOut,
                BrowserInterruption::Unavailable,
                BrowserInterruption::Declined,
            ] {
                app.auth = AuthStatus::Refused(SignInProblem::Browser(reason));
                draw(&mut app, vec![]);
                let tree = draw(&mut app, vec![]);
                let resume = accessible_node(&tree, &label("Resume sign-in"), Role::Button);
                accessible_node(&tree, &label("Start over"), Role::Link);
                draw(&mut app, vec![accessible_action(resume, A::Click, None)]);
                assert!(matches!(app.actions.as_slice(), [Action::SignIn(value)] if value==id));
                app.actions.clear();
            }
            app.auth = AuthStatus::Refused(SignInProblem::AccountNotAllowed);
            draw(&mut app, vec![]);
            let tree = draw(&mut app, vec![]);
            let reset = accessible_node(&tree, &label("Start over"), Role::Link);
            draw(&mut app, vec![accessible_action(reset, A::Click, None)]);
            assert!(matches!(
                app.actions.as_slice(),
                [Action::ForgetSignInAttempt]
            ));
            let action = app.actions.pop().unwrap();
            app.apply(action, &ctx);
            assert!(app.retry_client_id.is_none());
            assert!(app.settings.web_client_id.is_none());
            app.backend.shutdown();
        }
    }

    #[cfg(windows)]
    #[test]
    fn warm_login_links_reveal_the_prompt_without_erasing_proxy_edits() {
        use egui::accesskit::Role;
        let (ctx, mut app, _) = blank_app("warm-login-link");
        app.backend.set_offline(true);
        app.user = None;
        app.auth = AuthStatus::SignedOut;
        app.settings.proxy_mode = crate::settings::ProxyMode::Http;
        app.settings.proxy_host = "draft.invalid".into();
        let proxy = egui::Id::unique("login-proxy-open");
        ctx.data_mut(|d| d.insert_temp(proxy, true));
        let draw = |app: &mut App, events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(304.0, 208.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::login::show(app, ui, false),
            );
            out.textures_delta.clear();
            out.platform_output.accesskit_update.unwrap()
        };
        let settle = |app: &mut App| {
            for _ in 0..15 {
                draw(app, vec![]);
            }
            draw(app, vec![])
        };
        for waiting in [false, true] {
            if waiting {
                app.auth = AuthStatus::WaitingForBrowser {
                    url: "https://example.invalid".into(),
                };
            }
            for uri in [
                "spotify:playlist:first",
                "spotify:artist:second",
                "spotify:artist:second",
            ] {
                settle(&mut app);
                draw(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(egui::pos2(150.0, 120.0)),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -900.0),
                            modifiers: egui::Modifiers::NONE,
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Unknown,
                        },
                    ],
                );
                let scrolled = settle(&mut app);
                let apply = accessible_node(&scrolled, "Apply settings", Role::Button);
                let bounds = scrolled
                    .nodes
                    .iter()
                    .find(|(id, _)| *id == apply)
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap();
                assert!(bounds.y0 >= 38.5 && bounds.y1 <= 169.5, "{bounds:?}");
                app.apply(Action::OpenLink(uri.into()), &ctx);
                app.actions.clear();
                let tree = settle(&mut app);
                let ignore = accessible_node(&tree, "Ignore link", Role::Link);
                let bounds = tree
                    .nodes
                    .iter()
                    .find(|(id, _)| *id == ignore)
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap();
                assert!(
                    bounds.y0 >= 38.5 && bounds.y1 <= 169.5,
                    "{uri}, waiting={waiting}: {bounds:?}"
                );
                assert!(ctx.data(|d| d.get_temp::<bool>(proxy)).unwrap());
                assert_eq!(app.settings.proxy_host, "draft.invalid");
                assert_eq!(app.pending_spotify_link(), Some(uri));
                assert_eq!(
                    matches!(app.auth, AuthStatus::WaitingForBrowser { .. }),
                    waiting
                );
            }
        }
        app.backend.shutdown();
    }

    #[test]
    fn a_replacement_login_link_ignores_the_previous_dismissal() {
        use egui::accesskit::{Action as A, Role};
        let (ctx, mut app, _) = blank_app("replace-login-link");
        app.backend.set_offline(true);
        app.auth = AuthStatus::SignedOut;
        app.user = None;
        let open = |app: &mut App, uri: &str| {
            app.apply(Action::OpenLink(uri.into()), &ctx);
            app.actions.clear();
            accessible_frame(&ctx, app, vec![]);
            let tree = accessible_frame(&ctx, app, vec![]);
            accessible_node(&tree, "Ignore link", Role::Link)
        };
        let old = open(&mut app, "spotify:playlist:first");
        let new = open(&mut app, "spotify:playlist:second");
        accessible_frame(&ctx, &mut app, vec![accessible_action(old, A::Click, None)]);
        assert_eq!(app.pending_spotify_link(), Some("spotify:playlist:second"));
        assert_ne!(old, new);
        accessible_frame(&ctx, &mut app, vec![accessible_action(new, A::Click, None)]);
        assert!(app.pending_spotify_link().is_none());
        app.backend.shutdown();
    }

    #[cfg(windows)]
    #[test]
    fn pending_link_and_connect_fit_the_initial_scroll_view_at_high_zoom() {
        use crate::i18n::{LOCALES, gettext};
        use egui::accesskit::Role;
        for &locale in LOCALES {
            let (ctx, mut app, _) = blank_app("pending-login-zoom");
            app.backend.set_offline(true);
            app.locale = locale;
            app.auth = AuthStatus::SignedOut;
            app.apply(Action::OpenLink("spotify:playlist:AbC123".into()), &ctx);
            app.actions.clear();
            for zoom in [2.5, 2.0, 1.75, 1.5, 1.25, 1.0] {
                let size = egui::vec2(760.0, 520.0) / zoom;
                let mut draw = || {
                    let mut out = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| crate::ui::login::show(&mut app, ui, false),
                    );
                    out.textures_delta.clear();
                    out.platform_output.accesskit_update.unwrap()
                };
                draw();
                let tree = draw();
                // Account for card margins and the footer. Checking the window
                // alone misses controls clipped by the scroll area.
                let bottom = if size.x < 640.0 { 39.0 } else { 89.0 };
                for (name, role) in [
                    ("Connect Spotify", Role::Button),
                    ("Ignore link", Role::Link),
                ] {
                    let id = accessible_node(&tree, &gettext(locale, name), role);
                    let bounds = tree
                        .nodes
                        .iter()
                        .find(|(node, _)| *node == id)
                        .unwrap()
                        .1
                        .bounds()
                        .unwrap();
                    assert!(
                        bounds.y0 >= 0.0 && bounds.y1 <= (size.y - bottom + 0.5) as f64,
                        "{locale:?} at {zoom}x, {name}: {bounds:?}",
                    );
                }
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn pending_login_link_is_private_and_can_be_dismissed_without_cancelling_sign_in() {
        use crate::i18n::{Locale, gettext};
        use clap::ValueEnum;
        use egui::accesskit::{Action as A, Role};
        for &locale in Locale::value_variants() {
            let translated = gettext(locale, "Ignore link");
            let label = translated.as_ref();
            let (ctx, mut app, _) = blank_app("pending-login-link");
            app.backend.set_offline(true);
            app.locale = locale;
            app.auth = AuthStatus::SignedOut;
            app.actions.clear();
            let uri = "spotify:search:PrivateTerm";
            let mut commands = Vec::new();
            let mut draw = |app: &mut App, events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 520.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| crate::ui::login::show(app, ui, false),
                );
                out.textures_delta.clear();
                commands.extend(out.platform_output.commands);
                out.platform_output.accesskit_update.unwrap()
            };
            for destination in [
                "spotify:artist:PrivateCode",
                "spotify:playlist:PrivateCode",
                "spotify:track:PrivateCode",
                "spotify:album:PrivateCode",
                "spotify:show:PrivateCode",
                "spotify:episode:PrivateCode",
                "spotify:collection:tracks",
                "spotify:user:PrivateCode",
                uri,
            ] {
                app.apply(Action::OpenLink(destination.into()), &ctx);
                app.actions.clear();
                draw(&mut app, vec![]);
                let tree = draw(&mut app, vec![]);
                assert!(tree.nodes.iter().all(|(_, n)| {
                    [n.label(), n.value()]
                        .into_iter()
                        .flatten()
                        .all(|s| !s.contains("PrivateTerm") && !s.contains("PrivateCode"))
                }));
                let dismiss = accessible_node(&tree, label, Role::Link);
                let bounds = tree
                    .nodes
                    .iter()
                    .find(|(id, _)| *id == dismiss)
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap();
                assert!(bounds.y1 <= 431.0, "{locale:?}: {destination} {bounds:?}");
            }
            app.auth = AuthStatus::WaitingForBrowser {
                url: "https://example.invalid/".into(),
            };
            draw(&mut app, vec![]);
            let tree = draw(&mut app, vec![]);
            let show = gettext(locale, "Trouble signing in?");
            let hide = gettext(locale, "Hide help");
            if locale != Locale::English {
                assert_ne!(show, "Trouble signing in?", "{locale:?}");
                assert_ne!(hide, "Hide help", "{locale:?}");
            }
            let toggle = accessible_node(&tree, &show, Role::Link);
            draw(&mut app, vec![accessible_action(toggle, A::Click, None)]);
            let expanded = draw(&mut app, vec![]);
            let copy = gettext(locale, "Copy");
            let button = accessible_node(&expanded, &copy, Role::Button);
            draw(&mut app, vec![accessible_action(button, A::Click, None)]);
            let toggle = accessible_node(&expanded, &hide, Role::Link);
            draw(&mut app, vec![accessible_action(toggle, A::Click, None)]);
            assert!(app.actions.is_empty());
            assert_eq!(app.pending_spotify_link(), Some(uri));
            let tree = draw(&mut app, vec![]);
            let waiting_dismiss = accessible_node(&tree, label, Role::Link);
            draw(
                &mut app,
                vec![accessible_action(waiting_dismiss, A::Click, None)],
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::DismissLoginLink(delivery)] if *delivery == app.login_link_delivery)
            );
            let action = app.actions.pop().unwrap();
            app.apply(action, &ctx);
            assert!(app.pending_spotify_link().is_none());
            assert!(matches!(app.auth, AuthStatus::WaitingForBrowser { .. }));
            let tree = draw(&mut app, vec![]);
            assert!(tree.nodes.iter().all(|(_, n)| n.label() != Some(label)));
            assert_eq!(
                commands,
                [egui::OutputCommand::CopyText(
                    crate::auth::personal_redirect_uri()
                )],
                "{locale:?}"
            );
            app.backend.shutdown();
        }
    }

    fn manual_registration(ctx: &egui::Context, app: &mut App) -> &'static str {
        use egui::accesskit::{Action as A, Role};
        app.backend.set_offline(true);
        app.locale = crate::i18n::Locale::English;
        app.auth = AuthStatus::SignedOut;
        app.actions.clear();
        let link =
            if option_env!("SPOTIRUST_CLIENT_ID").is_some_and(crate::auth::looks_like_client_id) {
                "Use a different Client ID"
            } else {
                "Paste Client ID and sign in"
            };
        let start = registration_frame(ctx, app, vec![]);
        let open = accessible_node(&start, link, Role::Link);
        registration_frame(ctx, app, vec![accessible_action(open, A::Click, None)]);
        link
    }

    fn registration_frame(
        ctx: &egui::Context,
        app: &mut App,
        events: Vec<egui::Event>,
    ) -> egui::accesskit::TreeUpdate {
        let mut out = ctx.run_ui(
            egui::RawInput {
                events,
                // Allow an idle editor to record an undo checkpoint between events.
                predicted_dt: 1.0,
                ..Default::default()
            },
            |ui| {
                crate::ui::login::show(app, ui, false);
            },
        );
        out.textures_delta.clear();
        out.platform_output.accesskit_update.unwrap()
    }

    #[test]
    fn escape_leaves_manual_setup_without_submitting_a_late_paste() {
        use egui::accesskit::Role;
        let (ctx, mut app, _) = blank_app("login-back");
        let link = manual_registration(&ctx, &mut app);
        let manual = registration_frame(&ctx, &mut app, vec![]);
        accessible_node(&manual, "Back", Role::Link);
        let back = registration_frame(
            &ctx,
            &mut app,
            vec![
                keyboard(egui::Key::Escape, egui::Modifiers::NONE),
                egui::Event::Paste("0123456789abcdef0123456789abcdef".into()),
            ],
        );
        accessible_node(&back, link, Role::Link);
        assert!(app.actions.is_empty());
        assert!(app.settings.web_client_id.is_none());
        ctx.data(|d| {
            assert!(
                d.get_temp::<String>(egui::Id::unique("login-id-draft"))
                    .is_none()
            );
            assert!(
                d.get_temp::<std::time::Instant>(egui::Id::unique("login-paste-request"))
                    .is_none()
            );
        });
        app.backend.shutdown();
    }

    #[test]
    fn closing_manual_registration_discards_editor_history_and_focus() {
        use egui::accesskit::{Action as A, Role};
        let (ctx, mut app, _) = blank_app("login-discard");
        let link = manual_registration(&ctx, &mut app);
        let id = egui::Id::unique("login-client-id");
        let draft = egui::Id::unique("login-id-draft");
        registration_frame(&ctx, &mut app, vec![]);
        registration_frame(&ctx, &mut app, vec![egui::Event::Text("unfinished".into())]);
        registration_frame(&ctx, &mut app, vec![]);
        assert_eq!(
            ctx.data(|d| d.get_temp::<String>(draft)).as_deref(),
            Some("unfinished")
        );
        assert!(egui::text_edit::TextEditState::load(&ctx, id).is_some());
        let back = registration_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );
        assert!(!ctx.memory(|m| m.has_focus(id)));
        assert!(egui::text_edit::TextEditState::load(&ctx, id).is_none());
        assert!(
            ctx.data(|d| d.get_temp::<egui::text::CCursorRange>(id.with("edit-menu-selection")))
                .is_none()
        );
        let open = accessible_node(&back, link, Role::Link);
        registration_frame(
            &ctx,
            &mut app,
            vec![accessible_action(open, A::Click, None)],
        );
        registration_frame(&ctx, &mut app, vec![]);
        registration_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Z, egui::Modifiers::COMMAND)],
        );
        assert_eq!(
            ctx.data(|d| d.get_temp::<String>(draft)).as_deref(),
            Some("")
        );
        assert!(app.actions.is_empty());
        assert!(app.settings.web_client_id.is_none());
        app.backend.shutdown();
    }

    #[test]
    fn first_login_copies_only_redirect_and_requires_intent_to_submit_the_id() {
        use egui::accesskit::{Action as A, Role};
        let (ctx, mut app, _) = blank_app("guided-sign-in");
        app.backend.set_offline(true);
        assert!(app.user.is_none());
        assert!(app.settings.web_client_id.is_none());
        app.locale = crate::i18n::Locale::English;
        app.auth = AuthStatus::SignedOut;
        app.actions.clear();
        let draw = |app: &mut App, events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 520.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::login::show(app, ui, false),
            );
            out.textures_delta.clear();
            out
        };
        let click = |out: &egui::FullOutput, text| {
            let tree = out.platform_output.accesskit_update.as_ref().unwrap();
            let button = accessible_node(tree, text, Role::Button);
            vec![accessible_action(button, A::Click, None)]
        };
        draw(&mut app, vec![]);
        let start = draw(&mut app, vec![]);
        if let Some(public) =
            option_env!("SPOTIRUST_CLIENT_ID").filter(|id| crate::auth::looks_like_client_id(id))
        {
            let direct = draw(&mut app, click(&start, "Sign in with Spotify"));
            assert!(matches!(app.actions.as_slice(), [Action::SignIn(id)] if id == public));
            assert!(!direct.platform_output.commands.iter().any(|cmd| matches!(
                cmd,
                egui::OutputCommand::OpenUrl(_) | egui::OutputCommand::CopyText(_)
            )));
            app.actions.clear();
            let tree = direct.platform_output.accesskit_update.as_ref().unwrap();
            let other = accessible_node(tree, "Use a different Client ID", Role::Link);
            draw(&mut app, vec![accessible_action(other, A::Click, None)]);
        } else {
            let primary = if cfg!(windows) {
                "Connect Spotify"
            } else {
                "Copy URI and open Spotify"
            };
            let first = draw(&mut app, click(&start, primary));
            assert_eq!(
                first
                    .platform_output
                    .commands
                    .contains(&egui::OutputCommand::CopyText(
                        crate::auth::personal_redirect_uri()
                    )),
                !cfg!(windows)
            );
            #[cfg(windows)]
            {
                draw(&mut app, vec![]);
                let wizard = draw(&mut app, vec![]);
                let tree = wizard.platform_output.accesskit_update.as_ref().unwrap();
                accessible_node(tree, "Set up manually", Role::Link);
                let cancel = accessible_node(tree, "Cancel", Role::Button);
                draw(&mut app, vec![accessible_action(cancel, A::Click, None)]);
                let retry = draw(&mut app, vec![]);
                let tree = retry.platform_output.accesskit_update.as_ref().unwrap();
                accessible_node(tree, "Continue sign-in", Role::Button);
                draw(&mut app, click(&retry, "Continue sign-in"));
                draw(
                    &mut app,
                    vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
                );
                let retry = draw(&mut app, vec![]);
                draw(&mut app, click(&retry, "Continue sign-in"));
                let waiting = draw(&mut app, vec![]);
                let tree = waiting.platform_output.accesskit_update.as_ref().unwrap();
                accessible_node(tree, "Cancel", Role::Button);
                let manual = accessible_node(tree, "Set up manually", Role::Link);
                draw(&mut app, vec![accessible_action(manual, A::Click, None)]);
            }
            #[cfg(windows)]
            let destination = crate::ui::login::CREATE_APP_URL;
            #[cfg(not(windows))]
            let destination = crate::ui::login::DASHBOARD_URL;
            assert!(first.platform_output.commands.iter().any(|cmd| matches!(
                cmd, egui::OutputCommand::OpenUrl(url) if url.url == destination
            )));
            assert!(app.actions.is_empty());
        }
        draw(&mut app, vec![]);
        #[cfg(windows)]
        {
            // Simulate only the draft returned by the helper. No desktop access in tests.
            let empty = draw(&mut app, vec![]);
            let tree = empty.platform_output.accesskit_update.as_ref().unwrap();
            accessible_node(tree, "Get ID after saving", Role::Link);
            let draft = egui::Id::unique("login-id-draft");
            ctx.data_mut(|d| d.insert_temp(draft, "0123456789abcdef0123456789abcdef".to_owned()));
            let imported = draw(&mut app, vec![]);
            let tree = imported.platform_output.accesskit_update.as_ref().unwrap();
            accessible_node(tree, "Sign in with Spotify", Role::Button);
            assert!(app.actions.is_empty());
            assert!(app.settings.web_client_id.is_none());
            assert!(
                !imported.platform_output.commands.iter().any(|cmd| matches!(
                    cmd,
                    egui::OutputCommand::OpenUrl(_) | egui::OutputCommand::CopyText(_)
                ))
            );
            ctx.data_mut(|d| d.insert_temp(draft, String::new()));
        }
        let setup = draw(&mut app, vec![]);
        let result = draw(&mut app, click(&setup, "Copy URI and open Spotify"));
        assert!(
            result
                .platform_output
                .commands
                .contains(&egui::OutputCommand::CopyText(
                    crate::auth::personal_redirect_uri()
                ))
        );
        assert!(result.platform_output.commands.iter().any(|cmd| matches!(cmd, egui::OutputCommand::OpenUrl(url) if url.url == crate::ui::login::DASHBOARD_URL)));
        let paste = "Paste Client ID and sign in";
        let requested = draw(&mut app, click(&result, paste));
        assert!(
            requested
                .viewport_output
                .values()
                .any(|v| v.commands.contains(&egui::ViewportCommand::RequestPaste))
        );
        let invalid = draw(&mut app, vec![egui::Event::Paste("not a client id".into())]);
        assert!(app.actions.is_empty());
        draw(&mut app, click(&invalid, paste));
        let id = "0123456789abcdef0123456789abcdef";
        let address = format!(" https://developer.spotify.com/dashboard/{id}/settings ");
        draw(&mut app, vec![egui::Event::Paste(address)]);
        assert!(matches!(app.actions.as_slice(), [Action::SignIn(value)] if value == id));
        assert!(app.settings.web_client_id.is_none(), "not yet verified");
        app.actions.clear();
        if !option_env!("SPOTIRUST_CLIENT_ID").is_some_and(crate::auth::looks_like_client_id) {
            draw(&mut app, vec![]);
            let intro = draw(&mut app, vec![]);
            let tree = intro.platform_output.accesskit_update.as_ref().unwrap();
            let link = accessible_node(tree, paste, Role::Link);
            let shortcut = draw(&mut app, vec![accessible_action(link, A::Click, None)]);
            assert!(
                !shortcut.platform_output.commands.iter().any(|cmd| matches!(
                    cmd,
                    egui::OutputCommand::OpenUrl(_) | egui::OutputCommand::CopyText(_)
                ))
            );
            assert!(app.actions.is_empty());
            draw(&mut app, vec![egui::Event::Paste(id.into())]);
            assert!(matches!(app.actions.as_slice(), [Action::SignIn(value)] if value == id));
            assert!(app.settings.web_client_id.is_none());
            app.actions.clear();
        }
        let retry_id = "abcdef0123456789abcdef0123456789";
        app.retry_client_id = Some(retry_id.into());
        for status in [
            AuthStatus::Failed("offline".into()),
            AuthStatus::Refused(crate::backend::SignInProblem::Browser(
                crate::auth::BrowserInterruption::TimedOut,
            )),
            AuthStatus::Refused(crate::backend::SignInProblem::Browser(
                crate::auth::BrowserInterruption::Declined,
            )),
            AuthStatus::Refused(crate::backend::SignInProblem::AccountNotAllowed),
        ] {
            app.auth = status;
            draw(&mut app, vec![]);
            let retry = draw(&mut app, vec![]);
            let tree = retry.platform_output.accesskit_update.as_ref().unwrap();
            accessible_node(tree, "Start over", Role::Link);
            let resumed = draw(&mut app, click(&retry, "Resume sign-in"));
            assert!(matches!(app.actions.as_slice(), [Action::SignIn(value)] if value == retry_id));
            assert!(!resumed.platform_output.commands.iter().any(|cmd| matches!(
                cmd,
                egui::OutputCommand::OpenUrl(_) | egui::OutputCommand::CopyText(_)
            )));
            assert!(app.settings.web_client_id.is_none());
            app.actions.clear();
        }
        app.retry_client_id = None;
        app.settings.web_client_id = Some(id.into());
        for status in [
            AuthStatus::SignedOut,
            AuthStatus::Refused(crate::backend::SignInProblem::AccountNotAllowed),
        ] {
            app.auth = status;
            draw(&mut app, vec![]);
            let returning = draw(&mut app, vec![]);
            draw(&mut app, click(&returning, "Sign in with Spotify"));
            assert!(matches!(app.actions.as_slice(), [Action::SignIn(value)] if value == id));
            app.actions.clear();
        }
        app.auth = AuthStatus::WaitingForBrowser {
            url: "https://example.invalid/authorization".into(),
        };
        draw(&mut app, vec![]);
        let waiting = draw(&mut app, vec![]);
        let tree = waiting.platform_output.accesskit_update.as_ref().unwrap();
        let help = accessible_node(tree, "Trouble signing in?", Role::Link);
        let opened = draw(&mut app, vec![accessible_action(help, A::Click, None)]);
        assert!(!opened.platform_output.commands.iter().any(|cmd| matches!(
            cmd,
            egui::OutputCommand::OpenUrl(_) | egui::OutputCommand::CopyText(_)
        )));
        let expanded = draw(&mut app, vec![]);
        let result = draw(&mut app, click(&expanded, "Copy"));
        let copied: Vec<_> = result
            .platform_output
            .commands
            .iter()
            .filter_map(|cmd| match cmd {
                egui::OutputCommand::CopyText(value) => Some(value.as_str()),
                egui::OutputCommand::OpenUrl(_) => panic!("copy opened a browser"),
                _ => None,
            })
            .collect();
        assert_eq!(copied, [crate::auth::personal_redirect_uri()]);
        assert!(app.actions.is_empty());
        app.backend.shutdown();
    }

    #[test]
    #[cfg(windows)]
    fn windows_link_offer_supports_later_setup_and_undo_without_playback() {
        use egui::accesskit::{Action as A, Role};
        if !crate::soloist::install::supported() {
            return;
        }
        let (ctx, mut app) = accessible_app("windows-link-offer");
        app.backend.set_offline(true);
        app.soloist_onboarding = crate::settings::SoloistOnboarding::Welcome;
        let before = app.selected_device.clone();
        let press = |app: &mut App, label, role| {
            accessible_frame(&ctx, app, vec![]);
            let tree = accessible_frame(&ctx, app, vec![]);
            let node = accessible_node(&tree, label, role);
            accessible_frame(&ctx, app, vec![accessible_action(node, A::Click, None)]);
        };
        press(&mut app, "Set as default", Role::Button);
        let pending = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&pending, "Windows settings", Role::Link);
        accessible_node(&pending, "Check again", Role::Link);
        press(&mut app, "Restore previous handler", Role::Link);
        press(&mut app, "Later", Role::Link);
        assert_eq!(
            app.soloist_onboarding,
            crate::settings::SoloistOnboarding::Complete
        );
        assert_eq!(app.selected_device, before);
        app.backend.shutdown();
    }

    #[test]
    fn switching_intro_and_connected_library_are_reachable_in_both_themes() {
        use crate::i18n::Locale;
        use egui::accesskit::{Action as A, Role};
        for locale in [Locale::Russian, Locale::English] {
            for light in [false, true] {
                let (ctx, mut app) = accessible_app("switch-intro");
                app.backend.set_offline(true);
                ctx.set_theme(if light {
                    egui::Theme::Light
                } else {
                    egui::Theme::Dark
                });
                app.locale = locale;
                let me = app.user.take().unwrap();
                let auth = app.auth.clone();
                app.auth = AuthStatus::SignedOut;
                app.settings.web_client_id = None;
                let size = egui::vec2(760.0, 520.0);
                let intro = if locale == Locale::Russian {
                    "Переходишь со Spotify?"
                } else {
                    "Switching from Spotify?"
                };
                let draw = |app: &mut App| view_frame_sized(&ctx, app, vec![], App::frame_ui, size);
                draw(&mut app);
                let texts = draw(&mut app);
                assert!(texts.iter().any(|(s, _)| s == intro), "{texts:?}");
                for (s, r) in &texts {
                    assert!(
                        r.left() >= 0.0
                            && r.right() <= size.x
                            && r.top() >= 0.0
                            && r.bottom() <= size.y,
                        "{s} {r:?}"
                    );
                }
                ctx.data_mut(|d| d.insert_temp(egui::Id::unique("login-steps-open"), true));
                draw(&mut app);
                let setup = draw(&mut app);
                for phrase in ["Client Secret", "Web API"] {
                    let rect = setup
                        .iter()
                        .find(|(s, _)| s.contains(phrase))
                        .expect("setup instruction")
                        .1;
                    assert!(
                        rect.top() >= 0.0 && rect.bottom() <= size.y - 88.0,
                        "{phrase} must be readable without scrolling at minimum size: {rect:?}"
                    );
                }
                if crate::soloist::install::supported() {
                    app.auth = auth;
                    app.user = Some(me);
                    app.soloist_onboarding = crate::settings::SoloistOnboarding::Welcome;
                    let label = if locale == Locale::Russian {
                        "Открыть медиатеку"
                    } else {
                        "Open my library"
                    };
                    draw(&mut app);
                    let texts = draw(&mut app);
                    assert!(
                        texts
                            .iter()
                            .any(|(s, r)| s == label && r.bottom() <= size.y),
                        "{texts:?}"
                    );
                    let tree = accessible_frame(&ctx, &mut app, vec![]);
                    let open = accessible_node(&tree, label, Role::Button);
                    let before = app.selected_device.clone();
                    accessible_frame(
                        &ctx,
                        &mut app,
                        vec![accessible_action(open, A::Click, None)],
                    );
                    assert_eq!(
                        app.soloist_onboarding,
                        crate::settings::SoloistOnboarding::Complete
                    );
                    assert_eq!(before, app.selected_device);
                }
                app.backend.shutdown();
            }
        }
    }

    /// Every line of the sign-in card is drawn whole, without a scroll bar,
    /// in each state at the smallest main window and a usual one (#782).
    #[test]
    fn the_sign_in_card_fits_what_it_shows_without_scrolling() {
        let (ctx, mut app) = accessible_app("sign-in-card");
        app.backend.set_offline(true);
        let states = [
            AuthStatus::SignedOut,
            AuthStatus::WaitingForBrowser {
                url: "https://accounts.spotify.com/authorize".into(),
            },
            AuthStatus::Connecting,
            // The longest explanations, beside the setup steps.
            AuthStatus::Refused(crate::backend::SignInProblem::SharedRetired),
            AuthStatus::Refused(crate::backend::SignInProblem::AccountNotAllowed),
            AuthStatus::Refused(crate::backend::SignInProblem::MalformedClientId),
        ];
        for size in [
            egui::vec2(
                crate::window::MAIN_MIN_SIZE[0],
                crate::window::MAIN_MIN_SIZE[1],
            ),
            egui::vec2(1280.0, 800.0),
        ] {
            let draw = |app: &mut App, events: Vec<egui::Event>| {
                let mut events = Some(events);
                let mut output = None;
                for _ in 0..6 {
                    let mut frame = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            events: events.take().unwrap_or_default(),
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    frame.textures_delta.clear();
                    output = Some(frame);
                }
                output.unwrap()
            };
            // The card's title, and that no text in the card is cut off.
            let title = |output: &egui::FullOutput, state: &AuthStatus| {
                let mut title = None;
                for clipped in &output.shapes {
                    if let egui::epaint::Shape::Text(text) = &clipped.shape {
                        let rect = text.galley.rect.translate(text.pos.to_vec2());
                        assert!(
                            clipped.clip_rect.expand(0.5).contains_rect(rect),
                            "{:?} is cut off at {size:?} in {state:?}",
                            text.galley.job.text
                        );
                        if text.galley.job.text == "Spotirust" {
                            title = Some(rect);
                        }
                    }
                }
                title.unwrap_or_else(|| panic!("the card was drawn in {state:?}"))
            };
            for state in &states {
                app.auth = state.clone();
                app.user = None;
                let before = title(&draw(&mut app, Vec::new()), state);
                // A card with nothing hidden has nothing to scroll, and so
                // shows no scroll bar.
                let wheel = vec![
                    egui::Event::PointerMoved(before.center()),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -400.0),
                        modifiers: egui::Modifiers::NONE,
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                    },
                ];
                draw(&mut app, wheel);
                let after = title(&draw(&mut app, Vec::new()), state);
                assert_eq!(before, after, "the card scrolled at {size:?} in {state:?}");
                // Back to the top for the next state.
                let wheel = vec![egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, 400.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                }];
                draw(&mut app, wheel);
                draw(&mut app, Vec::new());
            }
        }
        app.backend.shutdown();
    }

    /// A toast is wide enough to avoid wrapping every word.
    #[test]
    fn a_toast_is_wide_enough_to_read() {
        let (ctx, mut app) = ui_fixture("toast-test");
        populate(&mut app);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        // A short toast first: the toasts area remembers its size, and a
        // long toast used to inherit the narrow width and wrap inside it.
        app.toast("Saved");
        for _ in 0..2 {
            frame(&ctx, &mut app);
        }
        app.toasts.clear();
        app.toast("Wish You Were Here added to queue");
        // Two frames: an area sizes itself on its first one.
        let mut first = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
        first.textures_delta.clear();
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();

        fn widest_toast_text(shape: &egui::epaint::Shape) -> Option<f32> {
            match shape {
                egui::epaint::Shape::Text(text)
                    if text.galley.job.text.contains("Wish You Were Here") =>
                {
                    Some(text.galley.rect.width())
                }
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().filter_map(widest_toast_text).next()
                }
                _ => None,
            }
        }
        let width = output
            .shapes
            .iter()
            .filter_map(|clipped| widest_toast_text(&clipped.shape))
            .next()
            .expect("the toast's text is painted");
        assert!(
            width > 150.0,
            "one word per line again: the toast text is only {width}px wide"
        );
        app.backend.shutdown();
    }

    /// The shortcuts are longer than a small window is tall, so the
    /// dialog scrolls them rather than running off the bottom with the
    /// Done button somewhere past the edge of the screen.
    #[test]
    fn the_shortcuts_dialog_fits_a_small_window() {
        let (ctx, mut app) = ui_fixture("shortcuts-test");
        populate(&mut app);
        app.dialog = Some(Dialog::Shortcuts);

        let height = 420.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, height),
            )),
            ..Default::default()
        };
        // Two frames: the dialog sizes itself on the first.
        let mut first = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
        first.textures_delta.clear();
        let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
        output.textures_delta.clear();

        let dialog = app.dialog_rect.expect("the dialog drew itself");
        let bottom = dialog.max.y;
        assert!(
            bottom <= height + 1.0,
            "the dialog runs {} pixels past the bottom of a {height}-tall window",
            bottom - height
        );
        app.backend.shutdown();
    }

    /// Playlist forms stay sized to their content even on a tall window.
    #[test]
    fn playlist_dialogs_stay_compact_on_tall_windows() {
        for light in [false, true] {
            for size in [egui::vec2(1280.0, 800.0), egui::vec2(720.0, 1600.0)] {
                for edit in [false, true] {
                    for busy in [false, true] {
                        let (ctx, mut app) = accessible_app("compact-playlist-dialog");
                        app.settings.theme = if light {
                            crate::settings::ThemeChoice::Light
                        } else {
                            crate::settings::ThemeChoice::Dark
                        };
                        app.actions.push(Action::SettingsChanged);
                        app.playlist_busy = busy;
                        let input = egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            ..Default::default()
                        };
                        // The same modal area has already shown a longer dialog.
                        app.dialog = Some(Dialog::Shortcuts);
                        for _ in 0..3 {
                            let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                            output.textures_delta.clear();
                        }
                        app.dialog = None;
                        let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                        output.textures_delta.clear();
                        app.dialog = Some(if edit {
                            Dialog::EditPlaylist {
                                id: "pl1".into(),
                                name: "Long Way Home".into(),
                                description: "Songs for the road".into(),
                                public: Some(false),
                                cover: Default::default(),
                            }
                        } else {
                            Dialog::CreatePlaylist {
                                name: "Peak Masculinity".into(),
                                public: false,
                                add_uris: vec!["spotify:track:trk1".into()].into(),
                            }
                        });
                        for _ in 0..3 {
                            let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                            output.textures_delta.clear();
                        }
                        let dialog = app.dialog_rect.expect("playlist dialog");
                        let limit = if edit { 600.0 } else { 360.0 };
                        assert!(
                            dialog.height() <= limit,
                            "edit={edit}, busy={busy}, light={light}, size={size:?}: {dialog:?}"
                        );
                        assert!(dialog.top() >= 0.0 && dialog.bottom() <= size.y);
                        app.backend.shutdown();
                    }
                }
            }
        }
    }

    /// Rule: the interface zoom control puts minus on the left and plus
    /// on the right. The setting row's control is right-to-left, which
    /// used to reverse the two buttons.
    #[test]
    fn interface_zoom_puts_minus_on_the_left() {
        let (ctx, mut app) = ui_fixture("zoom-order-test");
        populate(&mut app);
        app.settings.zoom = 1.0;
        app.open(Page::Settings);

        let mut placed: Vec<(String, f32, f32)> = Vec::new();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 4000.0),
            )),
            ..Default::default()
        };
        for _ in 0..2 {
            placed.clear();
            let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
            output.textures_delta.clear();
            fn walk(shape: &egui::epaint::Shape, placed: &mut Vec<(String, f32, f32)>) {
                match shape {
                    egui::epaint::Shape::Text(text) => {
                        placed.push((text.galley.job.text.clone(), text.pos.x, text.pos.y))
                    }
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| walk(shape, placed))
                    }
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut placed);
            }
        }
        let percent = placed
            .iter()
            .find(|(text, _, _)| text == "100%")
            .unwrap_or_else(|| panic!("the zoom percent was never drawn: {placed:?}"));
        let on_row = |label: &str| -> f32 {
            placed
                .iter()
                .filter(|(text, _, y)| text == label && (y - percent.2).abs() < 8.0)
                .min_by(|a, b| (a.1 - percent.1).abs().total_cmp(&(b.1 - percent.1).abs()))
                .unwrap_or_else(|| panic!("{label} was never drawn next to 100%: {placed:?}"))
                .1
        };
        let minus = on_row("-");
        let plus = on_row("+");
        assert!(
            minus < percent.1 && percent.1 < plus,
            "zoom control should read minus, percent, plus; got - at {minus}, 100% at {}, + at {plus}",
            percent.1
        );
        app.backend.shutdown();
    }

    /// The frame rate is a dial with detents: it stops at the rates
    /// worth having, names the one it is on, and moving it one notch
    /// lands on the next of them rather than somewhere in between.
    #[cfg(feature = "milkdrop")]
    #[test]
    fn the_frame_rate_dial_steps_between_its_stops() {
        let (ctx, mut app) = ui_fixture("fps-dial-test");
        populate(&mut app);
        app.settings.milkdrop_screen_hz = 144;
        app.settings.milkdrop_fps = 60;
        // The main window's screen is not MilkDrop's: its dial keeps
        // the rate MilkDrop reported.
        app.screen_hz = 60;
        app.open(Page::Settings);

        // Read labels from the real Settings page.
        let drawn = |app: &mut App, ctx: &egui::Context| -> Vec<String> {
            let input = egui::RawInput {
                // Draw the full Settings page, including MilkDrop.
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 4000.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
            output.textures_delta.clear();
            let mut said = Vec::new();
            fn walk(shape: &egui::epaint::Shape, said: &mut Vec<String>) {
                match shape {
                    egui::epaint::Shape::Text(text) => said.push(text.galley.job.text.clone()),
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| walk(shape, said))
                    }
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut said);
            }
            said
        };

        for _ in 0..3 {
            let said = drawn(&mut app, &ctx);
            assert!(
                said.iter().any(|text| text.contains("60 fps")),
                "the dial names the rate it is on: {said:?}"
            );
        }

        // Every stop can be reached, and each names itself.
        for (rate, expected) in [
            (144, "144 fps, your screen"),
            (0, "Uncapped"),
            (30, "30 fps"),
        ] {
            app.settings.milkdrop_fps = rate;
            let said = drawn(&mut app, &ctx);
            assert!(
                said.iter().any(|text| text == expected),
                "the dial on {rate} should read {expected}: {said:?}"
            );
        }
        app.backend.shutdown();
    }

    /// The visualizers' frame-rate dial names the rate of the screen showing
    /// the main window as the screen's with MilkDrop never opened, and
    /// MilkDrop's until the window's screen has said.
    #[test]
    fn the_visualizer_dial_knows_the_screen_without_milkdrop() {
        let (ctx, mut app) = ui_fixture("screen-dial-test");
        populate(&mut app);
        app.open(Page::Settings);

        // Read labels from the real Settings page.
        let drawn = |app: &mut App, ctx: &egui::Context| -> Vec<String> {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 4000.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
            output.textures_delta.clear();
            let mut said = Vec::new();
            fn walk(shape: &egui::epaint::Shape, said: &mut Vec<String>) {
                match shape {
                    egui::epaint::Shape::Text(text) => said.push(text.galley.job.text.clone()),
                    egui::epaint::Shape::Vec(shapes) => {
                        shapes.iter().for_each(|shape| walk(shape, said))
                    }
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut said);
            }
            said
        };

        assert_eq!(app.settings.milkdrop_screen_hz, 0, "MilkDrop never opened");
        app.screen_hz = 165;
        app.settings.visualizer_fps = 165;
        let mut said = Vec::new();
        for _ in 0..3 {
            said = drawn(&mut app, &ctx);
        }
        assert!(
            said.iter().any(|text| text == "165 fps, your screen"),
            "the dial names the window's screen: {said:?}"
        );

        app.screen_hz = 0;
        app.settings.milkdrop_screen_hz = 144;
        app.settings.visualizer_fps = 144;
        let said = drawn(&mut app, &ctx);
        assert!(
            said.iter().any(|text| text == "144 fps, your screen"),
            "MilkDrop's screen until the window's has said: {said:?}"
        );
        app.backend.shutdown();
    }

    #[test]
    fn recents_wait_for_retry_when_the_next_page_fails() {
        let (ctx, mut app) = accessible_app("recents-retry");
        app.backend.set_offline(true);
        app.locale = crate::i18n::Locale::English;
        app.queue_tab = QueueTab::Recents;
        app.recents.items.truncate(2);
        app.rebuild_recents();
        let size = egui::vec2(320.0, 360.0);
        let view = crate::ui::queue::side_panel;
        app.actions.clear();
        view_frame_sized(&ctx, &mut app, vec![], view, size);
        assert!(
            app.actions
                .iter()
                .any(|a| matches!(a, Action::LoadMoreRecents))
        );
        app.recents.error = Some("connection closed".into());
        app.actions.clear();
        for _ in 0..3 {
            view_frame_sized(&ctx, &mut app, vec![], view, size);
        }
        assert!(
            !app.actions
                .iter()
                .any(|a| matches!(a, Action::LoadMoreRecents)),
            "a failed page requested itself without a click"
        );
        let labels = view_frame_sized(&ctx, &mut app, vec![], view, size);
        let retry = sidebar_text(&labels, "Retry");
        assert!(retry.top() > 2.0 * crate::theme::COMPACT_ROW_HEIGHT);
        assert!(!labels.iter().any(|(text, _)| text == "Load more"));
        view_frame_sized(
            &ctx,
            &mut app,
            pointer_click(retry.center(), egui::PointerButton::Primary),
            view,
            size,
        );
        assert_eq!(
            app.actions
                .iter()
                .filter(|a| matches!(a, Action::LoadMoreRecents))
                .count(),
            1
        );
        app.backend.shutdown();
    }

    #[test]
    fn queue_tabs_keep_separate_scroll_positions() {
        for view in [
            crate::ui::queue::side_panel as fn(&mut App, &mut egui::Ui),
            crate::ui::queue::fullscreen_column,
        ] {
            let (ctx, mut app) = accessible_app("queue-scroll");
            app.backend.set_offline(true);
            app.locale = crate::i18n::Locale::English;
            app.queue_tab = QueueTab::Recents;
            app.recents.complete = true;
            let first = app.recents_view[0].track.name.clone();
            let frame = |app: &mut App, events| {
                view_frame_sized(&ctx, app, events, view, egui::vec2(360.0, 280.0))
            };
            frame(&mut app, vec![]);
            let top = sidebar_text(&frame(&mut app, vec![]), &first).top();
            app.queue_tab = QueueTab::Queue;
            frame(&mut app, vec![]);
            let initial = frame(&mut app, vec![]);
            let title = initial
                .iter()
                .find(|(t, rect)| rect.top() > 45.0 && !t.is_empty())
                .unwrap()
                .0
                .clone();
            for _ in 0..22 {
                frame(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(egui::pos2(150.0, 165.0)),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -10.0),
                            modifiers: egui::Modifiers::NONE,
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Unknown,
                        },
                    ],
                );
            }
            let scrolled = frame(&mut app, vec![]);
            assert!(
                !scrolled
                    .iter()
                    .any(|(text, r)| text == &title && r.top() > 45.0)
            );
            app.queue_tab = QueueTab::Recents;
            let recent = frame(&mut app, vec![]);
            assert!(
                recent
                    .iter()
                    .any(|(text, r)| text == &first && (r.top() - top).abs() < 1.0),
                "history inherited queue position"
            );
            app.queue_tab = QueueTab::Queue;
            let restored = frame(&mut app, vec![]);
            assert!(
                !restored
                    .iter()
                    .any(|(text, r)| text == &title && r.top() > 45.0)
            );
            app.backend.shutdown();
        }
    }

    #[test]
    fn short_recents_explains_empty_history_above_the_player() {
        use crate::i18n::{Locale, gettext};
        for locale in [Locale::English, Locale::Russian] {
            let (ctx, mut app) = accessible_app("short-recents");
            app.backend.set_offline(true);
            app.locale = locale;
            app.queue_tab = QueueTab::Recents;
            app.recents.items.clear();
            app.recents_view = Default::default();
            app.recents.complete = true;
            for height in [182.0, 80.0, 140.0] {
                let size = egui::vec2(304.0, height);
                let view = crate::ui::queue::side_panel;
                view_frame_sized(&ctx, &mut app, vec![], view, size);
                let rows = view_frame_sized(&ctx, &mut app, vec![], view, size);
                for text in ["No recent plays", "Played songs appear here."] {
                    let label = gettext(locale, text);
                    let rect = sidebar_text(&rows, &label);
                    assert!(
                        rect.bottom() <= height - 4.0,
                        "{locale:?} {height} {label} {rect:?}"
                    );
                }
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn narrow_recents_keeps_retry_inside_the_panel() {
        use crate::i18n::{Locale, gettext};
        for locale in [Locale::English, Locale::Russian] {
            let (ctx, mut app) = accessible_app("recents-error-wrap");
            app.backend.set_offline(true);
            app.locale = locale;
            app.queue_tab = QueueTab::Recents;
            app.recents.loaded_once = true;
            app.recents.loading = false;
            app.recents.items.truncate(1);
            app.rebuild_recents();
            app.recents.error = Some("The service could not fetch the next group of recently played songs. Please try again later.".into());
            let size = egui::vec2(240.0, 350.0);
            let view = crate::ui::queue::fullscreen_column;
            for has_rows in [true, false] {
                if !has_rows {
                    app.recents_view = std::sync::Arc::from([]);
                }
                assert_eq!(!app.recents_view.is_empty(), has_rows);
                view_frame_sized(&ctx, &mut app, vec![], view, size);
                let rows = view_frame_sized(&ctx, &mut app, vec![], view, size);
                let retry = sidebar_text(&rows, &gettext(locale, "Retry"));
                assert!(retry.right() < size.x - 12.0, "{locale:?} {retry:?}");
                app.actions.clear();
                view_frame_sized(
                    &ctx,
                    &mut app,
                    pointer_click(retry.center(), egui::PointerButton::Primary),
                    view,
                    size,
                );
                assert!(app.actions.iter().any(|action| matches!(
                    (has_rows, action),
                    (true, Action::LoadMoreRecents) | (false, Action::ReloadRecents)
                )));
            }
            // With the header scrolling above the message, keep the
            // retry action in the first visible part of the panel.
            app.recents.error = Some("connection closed".into());
            let size = egui::vec2(304.0, 80.0);
            let view = crate::ui::queue::side_panel;
            view_frame_sized(&ctx, &mut app, vec![], view, size);
            let rows = view_frame_sized(&ctx, &mut app, vec![], view, size);
            let retry = sidebar_text(&rows, &gettext(locale, "Retry"));
            assert!(retry.bottom() <= size.y - 4.0, "{locale:?} {retry:?}");
            let network = gettext(locale, "Network connection error. Check your connection.");
            let message = sidebar_text(&rows, &network);
            assert!(message.bottom() <= size.y - 4.0, "{locale:?} {message:?}");
            app.backend.shutdown();
        }
    }

    #[test]
    fn queue_header_keeps_keyboard_focus_when_it_starts_scrolling() {
        use crate::i18n::{Locale, gettext};
        use egui::accesskit::Action as Access;
        for locale in [Locale::English, Locale::Russian] {
            for fullscreen in [false, true] {
                let (ctx, mut app) = accessible_app("queue-header-focus");
                app.backend.set_offline(true);
                app.locale = locale;
                app.show_queue_panel = true;
                app.lyrics_fullscreen = fullscreen.then_some(false);
                let frame = |app: &mut App, height, events| {
                    let mut out = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(
                                    if fullscreen && height >= 300. {
                                        840.
                                    } else {
                                        304.
                                    },
                                    height,
                                ),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            if fullscreen {
                                crate::ui::lyrics::fullscreen(app, ui);
                            } else {
                                crate::ui::queue::side_panel(app, ui);
                            }
                        },
                    );
                    out.textures_delta.clear();
                    out.platform_output.accesskit_update.unwrap()
                };
                let header = |tree: &egui::accesskit::TreeUpdate| {
                    ["Queue", "Recent", "Close", "Save as a playlist"].map(|text| {
                        let label = gettext(locale, text);
                        tree.nodes
                            .iter()
                            .find(|(_, n)| n.label() == Some(label.as_ref()))
                            .unwrap_or_else(|| panic!("missing {text} in {locale:?}"))
                            .0
                    })
                };
                frame(&mut app, 500.0, vec![]);
                let ids = header(&frame(&mut app, 500.0, vec![]));
                let focused = frame(
                    &mut app,
                    500.0,
                    vec![accessible_action(ids[1], Access::Focus, None)],
                );
                assert_eq!(focused.focus, ids[1]);
                for height in [104.0, 182.0, 300.0, 90.0] {
                    let tree = frame(&mut app, height, vec![]);
                    assert_eq!(
                        header(&tree),
                        ids,
                        "header moved at {height} fullscreen={fullscreen}"
                    );
                    assert_eq!(tree.focus, ids[1]);
                }
                app.actions.clear();
                frame(
                    &mut app,
                    90.0,
                    vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
                );
                assert!(
                    app.actions
                        .iter()
                        .any(|a| matches!(a, Action::SetQueueTab(QueueTab::Recents)))
                );
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn compact_panel_shortcuts_leave_global_search() {
        use egui::{Key, Modifiers};
        let command = Modifiers::COMMAND;
        let queue = if cfg!(target_os = "macos") {
            (Key::U, command)
        } else {
            (Key::Q, command | Modifiers::SHIFT)
        };
        for ((key, mods), tab, label) in [
            ((Key::B, command), QueueTab::Queue, "Collapse Your Library"),
            (queue, QueueTab::Queue, "Queue"),
            (queue, QueueTab::Recents, "Recent"),
        ] {
            let (ctx, mut app) = accessible_app("compact-panel-focus");
            app.backend.set_offline(true);
            app.locale = crate::i18n::Locale::English;
            app.queue_tab = tab;
            app.show_queue_panel = false;
            app.now_playing_open = Some(false);
            let frame = |app: &mut App, events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(304.0, 208.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                out.textures_delta.clear();
                out.platform_output.accesskit_update.unwrap()
            };
            frame(&mut app, vec![keyboard(Key::F, command)]);
            frame(&mut app, vec![]);
            let search = egui::Id::unique("global-search");
            assert!(ctx.memory(|m| m.has_focus(search)));
            frame(&mut app, vec![keyboard(key, mods)]);
            let tree = frame(&mut app, vec![]);
            let name = tree
                .nodes
                .iter()
                .find(|(id, _)| *id == tree.focus)
                .and_then(|(_, n)| n.label());
            assert_eq!(name, Some(label), "focus after {key:?}");
            assert!(crate::ui::page_obscured(&app, &ctx));
            assert!(
                !ctx.memory(|m| m.has_focus(search)),
                "search kept focus after {key:?}"
            );
            let query = app.search.query.clone();
            frame(&mut app, vec![egui::Event::Text("x".into())]);
            assert_eq!(app.search.query, query);
            frame(&mut app, vec![keyboard(Key::Escape, Modifiers::NONE)]);
            assert!(!crate::ui::page_obscured(&app, &ctx));
            assert!(matches!(app.page(), Page::Search));
            app.backend.shutdown();
        }
    }

    #[test]
    fn queue_tabs_fit_beside_save_and_close_at_minimum_width() {
        use crate::i18n::{Locale, gettext};
        let (ctx, mut app) = accessible_app("queue-tabs-fit");
        assert!(app.can_save_queue());
        for locale in [Locale::English, Locale::Russian] {
            app.locale = locale;
            for width in [crate::ui::queue::FULLSCREEN_COLUMN_MIN, 280.0, 380.0] {
                let size = egui::vec2(width, 600.0);
                let view = crate::ui::queue::fullscreen_column;
                let frame = view_frame_sized(&ctx, &mut app, vec![], view, size);
                let label = gettext(locale, "Recent");
                let recent = frame.iter().find(|(s, _)| s == &label).unwrap().1;
                let queue = frame
                    .iter()
                    .find(|(s, _)| s == &gettext(locale, "Queue"))
                    .unwrap()
                    .1;
                let controls = 2.0 * crate::theme::icon_button_side(&ctx, 18.0) + 4.0;
                assert!(queue.left() >= 12.0 && queue.right() < recent.left());
                assert!(
                    recent.right() + 4.0 <= width - controls,
                    "{locale:?} {width} {recent:?}"
                );
                app.actions.clear();
                let edge = egui::pos2(recent.right() - 1.0, recent.center().y);
                view_frame_sized(
                    &ctx,
                    &mut app,
                    pointer_click(edge, egui::PointerButton::Primary),
                    view,
                    size,
                );
                assert!(
                    app.actions
                        .iter()
                        .any(|a| matches!(a, Action::SetQueueTab(QueueTab::Recents))),
                    "{locale:?} {width} {recent:?}"
                );
            }
        }
        app.backend.shutdown();
    }

    /// Rule: side-panel headers stay on one line at their narrowest width.
    #[test]
    fn the_narrowest_panels_keep_their_headers_on_one_row() {
        let (ctx, mut app) = ui_fixture("queue-header-test");
        populate(&mut app);
        app.settings.queue_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        app.settings.lyrics_width = crate::theme::SIDE_PANEL_MIN_WIDTH;
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_following = false;

        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let drawn = |app: &mut App| {
            let mut placed = Vec::new();
            // A panel applies its requested width after the first frame.
            for _ in 0..2 {
                placed.clear();
                let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                output.textures_delta.clear();
                fn walk(shape: &egui::epaint::Shape, placed: &mut Vec<(String, egui::Rect)>) {
                    match shape {
                        egui::epaint::Shape::Text(text) => {
                            placed.push((text.galley.job.text.clone(), text.visual_bounding_rect()))
                        }
                        egui::epaint::Shape::Vec(shapes) => {
                            shapes.iter().for_each(|shape| walk(shape, placed))
                        }
                        _ => {}
                    }
                }
                for clipped in &output.shapes {
                    walk(&clipped.shape, &mut placed);
                }
            }
            placed
        };
        let assert_same_row = |placed: &[(String, egui::Rect)], left: &str, right: &str| {
            let at = |label: &str| {
                placed
                    .iter()
                    .find(|(text, _)| text == label)
                    .unwrap_or_else(|| panic!("{label} was never drawn: {placed:?}"))
                    .1
            };
            let (left_rect, right_rect) = (at(left), at(right));
            assert!(
                (left_rect.center().y - right_rect.center().y).abs() < 10.0
                    && (left_rect.right() <= right_rect.left()
                        || right_rect.right() <= left_rect.left()),
                "{left} and {right} should share a clear row at minimum width: {left_rect:?} vs {right_rect:?}"
            );
        };

        for (queue, lyrics) in [(false, false), (true, false), (false, true), (true, true)] {
            app.show_queue_panel = queue;
            app.show_lyrics_panel = lyrics;
            let placed = drawn(&mut app);
            if queue {
                assert_same_row(&placed, "Queue", "Recent");
            }
            if lyrics && !queue {
                assert_same_row(&placed, "Lyrics", "Follow");
            } else if queue {
                assert!(!placed.iter().any(|(s, _)| s == "Follow"));
            }
        }
        app.backend.shutdown();
    }

    /// The queue names where the playing song comes from, on one row
    /// with its label: the playlist, or the song a radio is seeded by.
    /// With nothing reported, the row is not drawn.
    #[test]
    fn the_queue_names_where_the_song_plays_from() {
        let (ctx, mut app) = ui_fixture("playing-from-test");
        populate(&mut app);
        app.show_queue_panel = true;

        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            ..Default::default()
        };
        let drawn = |app: &mut App| {
            let mut placed = Vec::new();
            // A panel applies its requested width after the first frame.
            for _ in 0..2 {
                placed.clear();
                let mut output = ctx.run_ui(input.clone(), |ui| app.frame_ui(ui));
                output.textures_delta.clear();
                fn walk(shape: &egui::epaint::Shape, placed: &mut Vec<(String, egui::Rect)>) {
                    match shape {
                        egui::epaint::Shape::Text(text) => {
                            placed.push((text.galley.job.text.clone(), text.visual_bounding_rect()))
                        }
                        egui::epaint::Shape::Vec(shapes) => {
                            shapes.iter().for_each(|shape| walk(shape, placed))
                        }
                        _ => {}
                    }
                }
                for clipped in &output.shapes {
                    walk(&clipped.shape, &mut placed);
                }
            }
            placed
        };
        let find = |placed: &[(String, egui::Rect)], label: &str| {
            placed
                .iter()
                .find(|(text, _)| text == label)
                .map(|(_, rect)| *rect)
                .unwrap_or_else(|| panic!("{label} was never drawn: {placed:?}"))
        };

        // The name sits to the right of its label on one row. The sidebar
        // draws the same playlist name elsewhere, so look beside the label.
        let beside = |placed: &[(String, egui::Rect)], text: &str| {
            let label = find(placed, "Playing from");
            placed
                .iter()
                .find(|(drawn, rect)| {
                    drawn == text
                        && (rect.center().y - label.center().y).abs() < 10.0
                        && rect.left() >= label.right()
                })
                .unwrap_or_else(|| panic!("{text} was not drawn beside its label: {placed:?}"));
        };

        // The demo plays the second playlist.
        beside(&drawn(&mut app), "Late night focus");

        // A song radio is named after its song.
        if let Some(remote) = app.remote.as_mut() {
            remote.state.context = Some(Context {
                uri: "spotify:station:track:trk0".into(),
                kind: "station".into(),
            });
        }
        beside(&drawn(&mut app), "Rosewood Radio");

        // Nothing reported, nothing named.
        if let Some(remote) = app.remote.as_mut() {
            remote.state.context = None;
        }
        let placed = drawn(&mut app);
        assert!(
            !placed.iter().any(|(text, _)| text == "Playing from"),
            "the row hides without a context"
        );
        app.backend.shutdown();
    }

    /// Staged fixture combinations never leave both side panels open,
    /// no matter the surface order: the queue wins.
    #[cfg(feature = "demo")]
    #[test]
    fn demo_surfaces_keep_a_single_panel() {
        for (i, show) in [
            "lyrics,queue",
            "queue,lyrics",
            "lyrics-fullscreen-view,queue",
            "queue,lyrics-fullscreen-view",
        ]
        .iter()
        .enumerate()
        {
            let (_ctx, mut app) = accessible_app(&format!("single-panel-{i}"));
            apply_flags(&mut app, None, Some(show));
            assert!(
                !(app.show_queue_panel && app.show_lyrics_panel),
                "{show} leaves both panels open"
            );
            assert!(app.show_queue_panel, "{show} keeps the queue");
        }
    }

    /// The line being sung sits high in the lyrics, a fifth of the way
    /// down, in the panel and in full screen, so the lines to come fill
    /// the view.
    #[test]
    fn the_sung_line_sits_high_in_the_lyrics() {
        for fullscreen in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("sung-line-{fullscreen}"));
            app.show_lyrics_panel = true;
            app.lyrics_fullscreen = Some(fullscreen);
            app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
            app.lyrics_following = true;
            let remote = app.remote.as_mut().unwrap();
            remote.state.is_playing = false;
            remote.state.progress_ms = Some(106_000);
            let mut centre = None;
            for frame in 0..60 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(f64::from(frame) / 30.0),
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 800.0),
                        )),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                centre = output.shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text)
                        if text.galley.job.text == "Somewhere past the county line" =>
                    {
                        Some(text.pos.y + text.galley.size().y / 2.0)
                    }
                    _ => None,
                });
            }
            let centre = centre.expect("the sung line is drawn");
            assert!(
                (60.0..320.0).contains(&centre),
                "fullscreen {fullscreen}: the sung line is at {centre} of 800"
            );
            app.backend.shutdown();
        }
    }

    /// Full screen puts the cover and the lyrics side by side as one centred
    /// group, and a song without words gets its cover alone in the middle.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_lyrics_show_the_cover_beside_the_words_or_alone() {
        let find = |shapes: &[egui::epaint::ClippedShape], wanted: &str| {
            shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == wanted => {
                    Some(egui::Rect::from_min_size(text.pos, text.galley.size()))
                }
                _ => None,
            })
        };
        for (surface, words) in [
            ("lyrics-fullscreen-view", true),
            ("lyrics-fullscreen-instrumental", false),
        ] {
            let (ctx, mut app) = accessible_app(surface);
            apply_flags(&mut app, None, Some(surface));
            let mut shapes = Vec::new();
            for frame in 0..30 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(f64::from(frame) / 30.0),
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1600.0, 900.0),
                        )),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                shapes = output.shapes;
            }
            let lyric = find(&shapes, "Somewhere past the county line");
            let detail = find(&shapes, "No timed lyrics for this track.");
            if words {
                let lyric = lyric.expect("the words are drawn");
                // Right of a cover that starts well in from the left edge.
                assert!(lyric.left() > 600.0, "beside the cover: {lyric:?}");
                assert!(lyric.left() < 1000.0, "the group is centred: {lyric:?}");
            } else {
                assert!(lyric.is_none());
                let detail = detail.expect("why there are no words");
                assert!((detail.center().x - 800.0).abs() < 2.0, "{detail:?}");
            }
            app.backend.shutdown();
        }
    }

    /// The cover moves aside only once there are words: while lyrics load,
    /// and when fetching them failed, it stays in the middle, the failure
    /// with its retry beneath.
    #[cfg(feature = "demo")]
    #[test]
    fn full_screen_lyrics_keep_the_cover_centred_until_there_are_words() {
        let centred = |shapes: &[egui::epaint::ClippedShape], wanted: &str| {
            shapes.iter().any(|shape| match &shape.shape {
                // A centred label anchors at its middle, so measure what is
                // drawn rather than where it starts.
                egui::Shape::Text(text) if text.galley.job.text == wanted => {
                    (shape.shape.visual_bounding_rect().center().x - 800.0).abs() < 3.0
                }
                _ => false,
            })
        };
        for (state, below) in [
            (Loadable::Loading, None),
            (
                Loadable::Failed("Connection interrupted".into()),
                Some("Try again"),
            ),
        ] {
            let (ctx, mut app) = accessible_app("lyrics-centred-while-loading");
            apply_flags(&mut app, None, Some("lyrics-fullscreen-view"));
            app.lyrics = state;
            let mut shapes = Vec::new();
            for frame in 0..10 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(f64::from(frame) / 30.0),
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1600.0, 900.0),
                        )),
                        ..Default::default()
                    },
                    |ui| app.frame_ui(ui),
                );
                output.textures_delta.clear();
                shapes = output.shapes;
            }
            assert!(centred(&shapes, "Rosewood"), "the title stays centred");
            if let Some(below) = below {
                assert!(centred(&shapes, below), "{below} under the cover");
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn fullscreen_lyrics_reuse_one_scroll_state_across_tracks() {
        let (ctx, mut app) = accessible_app("lyrics-scroll-reuse");
        app.backend.set_offline(true);
        app.lyrics_fullscreen = Some(false);
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_following = false;
        for song in 0..48 {
            app.remote.as_mut().unwrap().state.item = Some(PlayableItem::from(track(song)));
            app.lyrics_uri = app.now_playing().map(|now| now.uri);
            view_frame_sized(
                &ctx,
                &mut app,
                vec![],
                crate::ui::lyrics::fullscreen,
                egui::vec2(1280., 800.),
            );
            assert_eq!(ctx.data(|data| data.count::<egui::scroll_area::State>()), 1);
        }
        app.backend.shutdown();
    }

    #[test]
    fn fullscreen_queue_centres_the_art_and_lyrics_together() {
        let (ctx, mut app) = accessible_app("queue-lyrics-wide");
        app.backend.set_offline(true);
        app.lyrics_fullscreen = Some(false);
        app.show_queue_panel = true;
        app.settings.queue_width = 360.;
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_following = false;
        for width in [1920., 3840.] {
            let frame = |app: &mut App| {
                view_frame_sized(
                    &ctx,
                    app,
                    vec![],
                    crate::ui::lyrics::fullscreen,
                    egui::vec2(width, 1080.),
                )
            };
            frame(&mut app);
            let rows = frame(&mut app);
            let cover = rows
                .iter()
                .filter(|(t, _)| t == "Rosewood")
                .map(|(_, r)| *r)
                .min_by(|a, b| a.left().total_cmp(&b.left()))
                .unwrap();
            let words = sidebar_text(&rows, "Streetlights blinking down the river road");
            // The cover and lyrics reach their caps at these widths.
            let (cover_width, lyrics_width, gap) = (520., 640., 64.);
            let middle = (width - app.settings.queue_width - gap) / 2.;
            let group_width = cover_width + gap + lyrics_width;
            assert!(
                (cover.left() - (middle - group_width / 2.)).abs() < 1.,
                "{width}: {cover:?}"
            );
            assert!(
                (words.left() - cover.left() - cover_width - gap).abs() < 1.,
                "{width}: {words:?}"
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn fullscreen_queue_leaves_room_to_retry_a_long_lyrics_error() {
        let (ctx, mut app) = accessible_app("lyrics-queue-error");
        app.backend.set_offline(true);
        app.locale = crate::i18n::Locale::English;
        app.lyrics_fullscreen = Some(false);
        app.show_queue_panel = true;
        app.settings.queue_width = 380.;
        app.lyrics = Loadable::Failed("Connection interrupted. ".repeat(20));
        let frame = |app: &mut App, events| {
            view_frame_sized(
                &ctx,
                app,
                events,
                crate::ui::lyrics::fullscreen,
                egui::vec2(1024., 480.),
            )
        };
        frame(&mut app, vec![]);
        let rows = frame(&mut app, vec![]);
        let retry = sidebar_text(&rows, "Try again");
        assert!(retry.bottom() < 480.);
        let (_, error) = rows
            .iter()
            .find(|(t, _)| t.contains("Connection interrupted"))
            .unwrap();
        assert!(error.left() >= 48. && error.right() <= 532., "{error:?}");
        assert!(error.bottom() < retry.top());
        app.actions.clear();
        frame(
            &mut app,
            pointer_click(retry.center(), egui::PointerButton::Primary),
        );
        assert!(app.actions.iter().any(|a| matches!(a, Action::RetryLyrics)));
        app.backend.shutdown();
    }

    #[test]
    fn fullscreen_queue_keeps_scroll_when_docking() {
        let (ctx, mut app) = accessible_app("queue-dock-scroll");
        app.backend.set_offline(true);
        app.locale = crate::i18n::Locale::English;
        app.show_queue_panel = true;
        app.lyrics_fullscreen = Some(false);
        app.settings.queue_width = 360.;
        let frame = |app: &mut App, width, events| {
            view_frame_sized(
                &ctx,
                app,
                events,
                crate::ui::lyrics::fullscreen,
                egui::vec2(width, 290.),
            )
        };
        frame(&mut app, 512., vec![]);
        let initial = frame(&mut app, 512., vec![]);
        let in_view = |rows: &[(String, egui::Rect)]| {
            rows.iter()
                .any(|(t, r)| t == "Now playing" && r.top() >= 80.)
        };
        assert!(in_view(&initial));
        for _ in 0..15 {
            frame(
                &mut app,
                512.,
                vec![
                    egui::Event::PointerMoved(egui::pos2(150., 165.)),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0., -10.),
                        modifiers: egui::Modifiers::NONE,
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                    },
                ],
            );
        }
        for width in [512., 840., 512.] {
            let rows = frame(&mut app, width, vec![]);
            assert!(!in_view(&rows), "queue jumped back to the top at {width}");
        }
        app.backend.shutdown();
    }

    #[test]
    fn fullscreen_queue_drag_uses_the_rendered_width() {
        for (width, right) in [(700., 692.), (1024., 976.)] {
            let (ctx, mut app) = accessible_app("queue-grip");
            app.backend.set_offline(true);
            app.lyrics_fullscreen = Some(false);
            app.show_queue_panel = true;
            app.settings.queue_width = 540.;
            let frame = |app: &mut App, events| {
                view_frame_sized(
                    &ctx,
                    app,
                    events,
                    crate::ui::lyrics::fullscreen,
                    egui::vec2(width, 580.),
                )
            };
            let pos = egui::pos2(right - 380., 240.);
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            };
            frame(&mut app, vec![]);
            frame(
                &mut app,
                vec![egui::Event::PointerMoved(pos), button(pos, true)],
            );
            let end = pos + egui::vec2(48., 0.);
            frame(&mut app, vec![egui::Event::PointerMoved(end)]);
            frame(&mut app, vec![button(end, false)]);
            assert_eq!(app.settings.queue_width, 332., "width {width}");
            app.backend.shutdown();
        }
    }

    #[test]
    fn fullscreen_lyrics_queue_remains_reachable_without_a_large_cover() {
        let (ctx, mut app) = accessible_app("lyrics-queue-resize");
        app.backend.set_offline(true);
        app.locale = crate::i18n::Locale::English;
        app.lyrics_fullscreen = Some(false);
        app.show_queue_panel = true;
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        let width = app.settings.queue_width;
        for (w, h) in [(304., 104.), (980., 416.), (1280., 700.)] {
            let frame = |app: &mut App, events| {
                view_frame_sized(
                    &ctx,
                    app,
                    events,
                    crate::ui::lyrics::fullscreen,
                    egui::vec2(w, h),
                )
            };
            frame(&mut app, vec![]);
            let rows = frame(&mut app, vec![]);
            let recent = sidebar_text(&rows, "Recent");
            assert!(recent.min.y > 0. && recent.max.y < h && recent.max.x < w);
            if w > 900. {
                assert!(recent.min.x > w / 2.);
            }
            app.actions.clear();
            frame(
                &mut app,
                pointer_click(recent.center(), egui::PointerButton::Primary),
            );
            assert!(
                app.actions
                    .iter()
                    .any(|action| matches!(action, Action::SetQueueTab(QueueTab::Recents)))
            );
            assert_eq!(app.settings.queue_width, width);
        }
        app.backend.shutdown();
    }

    #[test]
    fn fullscreen_lyrics_follow_the_paused_line_across_window_sizes() {
        let (ctx, mut app) = accessible_app("lyrics-resize");
        app.backend.set_offline(true);
        let remote = app.remote.as_mut().unwrap();
        remote.state.is_playing = false;
        remote.state.progress_ms = Some(81_000);
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_following = true;
        app.show_lyrics_panel = true;
        app.lyrics_fullscreen = Some(false);
        // Include the player and Connect strip. The smallest viewport is
        // a 760 by 520 window at 250% zoom.
        let mut frame = 0;
        for (w, h) in [
            (1280., 800.),
            (512., 350.),
            (304., 208.),
            (360., 320.),
            (1280., 800.),
        ] {
            let mut shown = None;
            for step in 0..36 {
                // In the narrowest view, visit the queue and return.
                app.show_queue_panel = w == 304. && step < 3;
                frame += 1;
                let input = egui::RawInput {
                    time: Some(f64::from(frame) / 30.0),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(w, h),
                    )),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
                output.textures_delta.clear();
                shown = output.shapes.iter().find_map(|s| {
                    let text =
                        painted_label(&s.shape, "But the night is wide and the road is long")?;
                    let bounds = egui::Rect::from_min_size(text.pos, text.galley.size());
                    Some((bounds, s.clip_rect))
                });
            }
            let (bounds, clip) = shown.unwrap_or_else(|| panic!("no active lyric at {w} by {h}"));
            assert!(
                clip.expand(1.0).contains_rect(bounds),
                "{w} by {h}: {bounds:?} in {clip:?}"
            );
            assert!(app.lyrics_following);
        }
        app.backend.shutdown();
    }

    #[test]
    fn fullscreen_lyrics_highlight_preserves_line_layout() {
        let (ctx, mut app) = ui_fixture("lyrics-layout");
        populate(&mut app);
        app.show_lyrics_panel = true;
        app.lyrics_fullscreen = Some(false);
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.lyrics_following = false;
        // Light differs from the dark palette this view is always drawn in.
        let accent = crate::theme::Palette::light().accent;
        ctx.set_theme(egui::Theme::Light);
        let mut sizes = Vec::new();
        let mut sung = None;
        for (step, position) in [0, 41_000].into_iter().enumerate() {
            let remote = app.remote.as_mut().unwrap();
            remote.state.is_playing = false;
            remote.state.progress_ms = Some(position);
            for frame in 0..30 {
                let input = egui::RawInput {
                    time: Some(step as f64 + f64::from(frame) / 30.0),
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| app.frame_ui(ui));
                output.textures_delta.clear();
                if frame == 29 {
                    let line = output
                        .shapes
                        .iter()
                        .find_map(|shape| {
                            if let egui::Shape::Text(text) = &shape.shape
                                && text.galley.job.text
                                    == "Streetlights blinking down the river road"
                            {
                                sung = text.galley.job.sections.first().map(|s| s.format.color);
                                Some(text.galley.rows.len())
                            } else {
                                None
                            }
                        })
                        .expect("the lyric line is rendered");
                    sizes.push(line);
                }
            }
        }
        app.backend.shutdown();
        assert_eq!(sizes[0], sizes[1], "highlighting must not rewrap a line");
        assert_eq!(sung, Some(accent), "the sung line takes the theme's accent");
    }

    #[test]
    fn soloist_mode_hides_only_builtin_preferences_and_preserves_them() {
        let (ctx, mut app) = accessible_app("soloist-preferences");
        app.settings.bitrate = 160;
        app.settings.normalisation = false;
        app.settings.audio_cache_mb = 4096;
        for enabled in [true, false] {
            app.settings.soloist_enabled = enabled;
            // Soloist has an Audio quality row of its own, so this looks for
            // the built-in one by what it says.
            let text = settings_text(&ctx, &mut app, "Audio quality");
            assert_eq!(
                text.iter()
                    .any(|label| label == "Higher bitrates use more data and cache space."),
                !enabled,
                "{text:?}"
            );
            let text = settings_text(&ctx, &mut app, "Normalize volume");
            assert_eq!(
                text.iter()
                    .any(|label| label == "Keep loud and quiet tracks at a similar level."),
                !enabled,
                "{text:?}"
            );
            for title in [
                "Autoplay",
                "Gapless playback",
                "Local files",
                "Audio cache",
                "Equalizer",
                "MilkDrop",
                "Player bar visualizer",
            ] {
                let text = settings_text(&ctx, &mut app, title);
                assert_eq!(
                    text.iter().filter(|label| *label == title).count() > 1,
                    !enabled && (title != "MilkDrop" || cfg!(feature = "milkdrop")),
                    "{title}: {text:?}"
                );
            }
            for title in [
                "Keep music playing when the window closes",
                "Start with your computer",
                "Release notes",
            ] {
                let text = settings_text(&ctx, &mut app, title);
                assert!(
                    text.iter().filter(|label| *label == title).count() > 1,
                    "{title}: {text:?}"
                );
            }
        }
        assert_eq!(app.settings.bitrate, 160);
        assert!(!app.settings.normalisation);
        assert_eq!(app.settings.audio_cache_mb, 4096);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn short_activity_shows_a_name_and_song_and_scrolls_to_the_last_friend() {
        for locale in [crate::i18n::Locale::English, crate::i18n::Locale::Russian] {
            let (ctx, mut app) = accessible_app("short-friends");
            app.backend.set_offline(true);
            app.locale = locale;
            app.friends = Loadable::Loaded(demo_friends());
            let frame = |app: &mut App, events| {
                view_frame_sized(
                    &ctx,
                    app,
                    events,
                    crate::ui::friends::side_panel,
                    egui::vec2(304.0, 80.0),
                )
            };
            frame(&mut app, vec![]);
            let rows = frame(&mut app, vec![]);
            for text in ["Ana", "Northern Lights"] {
                let rect = sidebar_text(&rows, text);
                assert!(
                    rect.top() >= 4.0 && rect.bottom() <= 76.0,
                    "{text} {rect:?}"
                );
            }
            let mut last = None;
            for _ in 0..50 {
                let rows = frame(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(egui::pos2(190.0, 40.0)),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -10.0),
                            modifiers: egui::Modifiers::NONE,
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Unknown,
                        },
                    ],
                );
                if let Some((_, r)) = rows
                    .iter()
                    .find(|(t, r)| t == "Lee" && r.top() >= 5.0 && r.bottom() <= 74.0)
                {
                    last = Some(r.center());
                    break;
                }
            }
            app.actions.clear();
            frame(
                &mut app,
                pointer_click(
                    last.expect("last friend reachable"),
                    egui::PointerButton::Primary,
                ),
            );
            assert!(
                matches!(app.actions.as_slice(), [Action::Open(Page::User(user))] if user == "lee")
            );
            app.backend.shutdown();
        }
    }

    #[cfg(feature = "demo")]
    #[test]
    fn friend_names_open_profiles_without_playing_their_tracks() {
        use egui::accesskit::{Action as Access, Role};
        let (ctx, mut app) = accessible_app("friends-profile");
        app.backend.set_offline(true);
        let mut friends = demo_friends();
        friends[0].user_uri = "spotify:user:Zo%C3%A9~3".into();
        friends[1].user_uri = "spotify:user:test:collection".into();
        app.friends = Loadable::Loaded(friends.clone());
        let view = crate::ui::friends::side_panel;
        let size = egui::vec2(304.0, 440.0);
        view_frame_sized(&ctx, &mut app, vec![], view, size);
        let painted = view_frame_sized(&ctx, &mut app, vec![], view, size);
        for (name, id) in [("Ana", Some("Zoé~3")), ("Marek", None)] {
            let at = sidebar_text(&painted, name).center();
            app.actions.clear();
            view_frame_sized(
                &ctx,
                &mut app,
                pointer_click(at, egui::PointerButton::Primary),
                view,
                size,
            );
            match id {
                Some(id) => assert!(
                    matches!(app.actions.as_slice(), [Action::Open(Page::User(user))] if user == id),
                    "{:?}",
                    app.actions
                ),
                None => assert!(app.actions.is_empty()),
            }
        }
        let avatar = sidebar_text(&painted, "Ana").left_center() + egui::vec2(-30.0, 5.0);
        let mut press = pointer_click(avatar, egui::PointerButton::Primary);
        let release = press.pop().unwrap();
        view_frame_sized(&ctx, &mut app, press, view, size);
        friends[0].track_uri = "spotify:track:replacement".into();
        app.friends = Loadable::Loaded(friends.clone());
        view_frame_sized(&ctx, &mut app, vec![release], view, size);
        assert!(app.actions.is_empty(), "a changed song started on release");
        view_frame_sized(
            &ctx,
            &mut app,
            pointer_click(avatar, egui::PointerButton::Primary),
            view,
            size,
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::PlayUris { uris, index: 0 }] if uris == &["spotify:track:replacement"])
        );
        app.actions.clear();
        let draw = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ui| view(app, ui),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let id = accessible_node(&draw(&mut app, vec![]), "Ana", Role::Link);
        assert_eq!(
            draw(&mut app, vec![accessible_action(id, Access::Focus, None)]).focus,
            id
        );
        friends.swap(0, 2);
        app.friends = Loadable::Loaded(friends);
        let reordered = draw(&mut app, vec![]);
        assert_eq!(accessible_node(&reordered, "Ana", Role::Link), id);
        assert_eq!(reordered.focus, id);
        app.actions.clear();
        draw(
            &mut app,
            vec![keyboard(egui::Key::Enter, egui::Modifiers::NONE)],
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::Open(Page::User(user))] if user == "Zoé~3")
        );
        app.backend.shutdown();
    }

    #[test]
    fn soloist_activity_offers_authorization_for_missing_or_empty_results() {
        let (ctx, mut app) = accessible_app("soloist-activity-access");
        app.settings.soloist_enabled = true;
        app.local_ready = false;
        app.local_playback = crate::backend::LocalPlayback::Unavailable;
        for results in [
            Loadable::NotLoaded,
            Loadable::Failed("no session".into()),
            Loadable::Loaded(Vec::new()),
        ] {
            app.friends = results;
            view_frame(&ctx, &mut app, vec![], crate::ui::friends::side_panel);
            let text = view_frame(&ctx, &mut app, vec![], crate::ui::friends::side_panel);
            assert!(text.iter().any(|(s, _)| s == "Authorize"), "{text:?}");
            assert!(
                text.iter()
                    .any(|(s, _)| s == "Connect Spotify to see listening activity."),
                "{text:?}"
            );
        }
        app.backend.shutdown();
    }

    #[test]
    fn routed_soloist_shows_only_supported_audio_controls() {
        let (ctx, mut app) = accessible_app("soloist-processing");
        app.settings.soloist_enabled = true;
        app.soloist_audio = true;
        for title in ["Equalizer", "MilkDrop", "Player bar visualizer"] {
            let text = settings_text(&ctx, &mut app, title);
            // Windows can observe the owned process but cannot apply EQ to
            // its audible output. Keep the visualizers without promising EQ.
            let supported = match title {
                "Equalizer" => !cfg!(target_os = "windows"),
                "MilkDrop" => cfg!(feature = "milkdrop"),
                _ => true,
            };
            assert_eq!(
                text.iter().filter(|label| *label == title).count() > 1,
                supported,
                "{title}: {text:?}"
            );
        }
        let text = settings_text(&ctx, &mut app, "Normalize volume");
        assert!(
            !text
                .iter()
                .any(|label| label == "Keep loud and quiet tracks at a similar level."),
            "{text:?}"
        );
        for title in ["Local files", "Audio cache"] {
            let text = settings_text(&ctx, &mut app, title);
            assert_eq!(
                text.iter().filter(|label| *label == title).count(),
                1,
                "{title}: {text:?}"
            );
        }
        app.soloist_audio = false;
        assert!(!app.audio_processing_available());
        assert!(!app.visualizers_available());
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_drives_the_media_player_skin_visualizer() {
        let (_ctx, mut app) = accessible_app("soloist-skin-visualizer");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-playing,devices"));
        assert!(app.targets_own_soloist());
        assert!(!app.now_playing().unwrap().local);
        app.settings.vis = crate::settings::VisMode::Scope;
        app.winamp.tap.push(&demo_sound(), 1.0);
        // Soloist's captured sound reaches the skin like the player bar's.
        app.soloist_audio = true;
        assert!(crate::ui::winamp::skin_effect_moving(&mut app));
        // Without the capture there is nothing to show.
        app.soloist_audio = false;
        assert!(!crate::ui::winamp::skin_effect_moving(&mut app));
        app.backend.shutdown();
    }

    #[test]
    fn soloist_keeps_spotify_feature_authorization_available() {
        use crate::backend::LocalPlayback;
        let (ctx, mut app) = accessible_app("soloist-spotify-access");
        app.settings.soloist_enabled = true;
        app.selected_device = Some("own-soloist".into());
        app.local_ready = false;
        app.local_playback = LocalPlayback::Unavailable;
        for query in ["Spotify access", "lyrics", "activity", "Made for you"] {
            let text = settings_text(&ctx, &mut app, query);
            assert!(text.iter().any(|s| s == "Spotify access"), "{text:?}");
            assert!(text.iter().any(|s| s == "Authorize"), "{text:?}");
        }
        for (state, label, can_authorize) in [
            (LocalPlayback::Unavailable, "Authorize", true),
            (LocalPlayback::Failed("expired".into()), "Try again", true),
            (
                LocalPlayback::Authorizing,
                "Finish authorizing in your browser.",
                false,
            ),
            (LocalPlayback::Connecting, "Connecting to Spotify…", false),
            (
                LocalPlayback::WaitingForNetwork,
                "Waiting for network…",
                false,
            ),
            (
                LocalPlayback::Ready {
                    device_id: "built-in".into(),
                },
                "Connected",
                false,
            ),
        ] {
            app.local_playback = state;
            settings_text(&ctx, &mut app, "Spotify access");
            let text = view_frame(&ctx, &mut app, vec![], crate::ui::settings::show);
            let pos = text
                .iter()
                .find(|(s, _)| s == label)
                .expect(label)
                .1
                .center();
            app.actions.clear();
            view_frame(
                &ctx,
                &mut app,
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
                ],
                crate::ui::settings::show,
            );
            assert_eq!(
                app.actions
                    .iter()
                    .any(|a| matches!(a, Action::EnablePlayback)),
                can_authorize
            );
            assert!(
                !app.actions
                    .iter()
                    .any(|a| matches!(a, Action::UseBuiltInPlayer | Action::SetSoloist(false)))
            );
            assert!(app.settings.soloist_enabled);
            assert_eq!(app.selected_device.as_deref(), Some("own-soloist"));
        }
        app.settings.soloist_enabled = false;
        let text = settings_text(&ctx, &mut app, "lyrics");
        assert!(!text.iter().any(|s| s == "Spotify access"));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_local_presentation_keeps_remote_routing_and_other_devices() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("soloist-local-ui");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-playing,devices"));
        // A matching name is not proof that a player belongs to this process.
        app.devices.push(Device {
            id: Some("someone-elses-soloist".into()),
            name: "Spotifast Soloist (12345678)".into(),
            kind: "speaker".into(),
            ..Default::default()
        });
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "This computer", Role::Button);
        accessible_node(&tree, "Spotifast Soloist (12345678)", Role::Button);
        assert!(!tree.nodes.iter().any(|(_, n)| n.label().is_some_and(|s| {
            s.starts_with("Playing on") || s == "Spotifast (this computer)" || s == "Audio output"
        })));
        assert!(app.targets_own_soloist());
        assert!(
            matches!(app.target(), crate::app::Target::Remote(Some(id)) if id == "demo-soloist")
        );
        assert!(
            !app.now_playing().unwrap().local,
            "Soloist cannot inherit the built-in audio/queue capabilities"
        );

        app.soloist_audio = true;
        assert!(app.visualizer_sounding(app.now_playing().as_ref()));
        assert_eq!(app.visualizer_lag(), 0);
        app.selected_device = Some("someone-elses-soloist".into());
        app.remote.as_mut().unwrap().state.device = app.devices.last().cloned();
        assert!(!app.visualizer_sounding(app.now_playing().as_ref()));
        assert_eq!(app.visualizer_lag(), crate::vis::LAG);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(!app.targets_own_soloist());
        accessible_node(
            &tree,
            "Playing on Spotifast Soloist (12345678)",
            Role::Button,
        );

        app.apply(Action::SetSoloist(false), &ctx);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Spotifast (this computer)", Role::Button);
        accessible_node(&tree, "Audio output", Role::Button);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_ready_card_keeps_details_visible_and_can_switch_back() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-compact-card");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-ready"));
        let text = settings_text(&ctx, &mut app, "Spotify Soloist");
        assert!(text.iter().any(|s| s == "Ready on this computer."));
        assert!(text.iter().any(|s| s.starts_with("1.3.10, good until")));
        assert!(text.iter().any(|s| s == "Audio quality"));
        assert!(text.iter().any(|s| s == "Spotify access"));
        assert!(
            !text
                .iter()
                .any(|s| s == "Details" || s.contains("12345678"))
        );
        assert!(text.iter().any(|s| s == "Setup, privacy and limitations"));
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let off = accessible_node(&tree, "Turn off", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(off, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.soloist_enabled);
        assert!(matches!(app.soloist_status, crate::soloist::Status::Off));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn connection_status_centers_the_translated_label_below_the_dots() {
        use clap::ValueEnum;
        for &locale in crate::i18n::Locale::value_variants() {
            for (flag, message) in [
                ("connecting", "Connecting to Spotify…"),
                ("soloist-verifying", "Verifying Soloist…"),
            ] {
                let (ctx, mut app) = accessible_app("loading-status-centered");
                app.backend.set_offline(true);
                apply_flags(&mut app, None, Some(flag));
                app.locale = locale;
                for width in [760.0, 1280.0] {
                    let texts = view_frame_sized(
                        &ctx,
                        &mut app,
                        vec![],
                        App::frame_ui,
                        egui::vec2(width, 900.0),
                    );
                    let label = &texts
                        .iter()
                        .find(|(text, _)| *text == crate::i18n::gettext(locale, message))
                        .expect("connection status drawn")
                        .1;
                    let center = label.center().x;
                    assert!(
                        (center - width / 2.0).abs() < 1.0,
                        "{locale:?} {flag} at {width}: status centered at {center}"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_verification_uses_the_sign_in_loading_screen() {
        let (ctx, mut app) = accessible_app("soloist-verifying");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-verifying"));
        app.open(Page::Home);
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let texts = view_frame_sized(
            &ctx,
            &mut app,
            vec![],
            App::frame_ui,
            egui::vec2(1280.0, 800.0),
        );
        assert!(texts.iter().any(|(text, _)| text == "Verifying Soloist…"));
        assert!(texts.iter().any(|(text, _)| text == "Spotirust"));
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Next"))
        );
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Set up Soloist")),
            "waiting is no way into setup, which a saved session would remember"
        );
        assert_eq!(
            app.soloist_onboarding,
            crate::settings::SoloistOnboarding::Complete
        );
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_setup_is_the_first_screen_and_the_builtin_exit_works_during_pairing() {
        if !crate::soloist::install::supported() {
            return;
        }
        use crate::settings::SoloistOnboarding;
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-welcome");
        apply_flags(&mut app, None, Some("soloist-welcome"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let setup = accessible_node(&tree, "Set up Soloist", Role::Button);
        accessible_node(&tree, "Use the built-in player", Role::Link);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(setup, AccessibleAction::Click, None)],
        );
        assert_eq!(app.soloist_onboarding, SoloistOnboarding::Setup);
        assert!(
            !app.settings.soloist_enabled,
            "choosing setup does not download without a key"
        );
        apply_flags(&mut app, None, Some("soloist-pairing"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let builtin = accessible_node(&tree, "Use the built-in player", Role::Link);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(builtin, AccessibleAction::Click, None)],
        );
        assert!(!app.settings.soloist_enabled);
        assert_eq!(app.soloist_onboarding, SoloistOnboarding::Complete);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_pairing_focuses_on_the_instruction_and_exact_device_name() {
        if !crate::soloist::install::supported() {
            return;
        }
        for light in [false, true] {
            for size in [egui::vec2(760.0, 720.0), egui::vec2(1240.0, 800.0)] {
                for (flag, title, instruction, waiting) in [
                    (
                        "soloist-pairing",
                        "Choose Soloist in Spotify",
                        "Open its list of devices and choose:",
                        "Waiting for Spotify…",
                    ),
                    (
                        "soloist-verifying",
                        "Almost there",
                        "Soloist is connected. Spotify is confirming it's on your account.",
                        "Verifying Soloist…",
                    ),
                ] {
                    let (ctx, mut app) = accessible_app("soloist-pairing-hierarchy");
                    app.backend.set_offline(true);
                    apply_flags(
                        &mut app,
                        None,
                        Some(&format!(
                            "soloist-onboarding,{flag}{}",
                            if light { ",light" } else { "" }
                        )),
                    );
                    for _ in 0..3 {
                        view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                    }
                    let text = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                    let bounds = |label: &str| {
                        text.iter()
                            .find(|(s, _)| s == label)
                            .unwrap_or_else(|| panic!("missing {label}: {text:?}"))
                            .1
                    };
                    let title = bounds(title);
                    let instruction = bounds(instruction);
                    let device = bounds("Spotifast Soloist (12345678)");
                    let status = bounds(waiting);
                    let fallback = bounds("Use the built-in player");
                    assert!(title.bottom() < instruction.top());
                    assert!(instruction.bottom() < device.top());
                    assert!(device.bottom() < status.top());
                    assert!(status.bottom() < fallback.top(), "fallback outside card");
                    for rect in [title, instruction, device, status, fallback] {
                        assert!(
                            rect.left() >= 0.0
                                && rect.right() <= size.x
                                && rect.top() >= 0.0
                                && rect.bottom() <= size.y,
                            "{rect:?} in {size:?}"
                        );
                    }
                    for unwanted in [
                        "Listen with Spotify Soloist",
                        "Setup, privacy and limitations",
                        "Spotify manages audio quality.",
                        "Start listening",
                    ] {
                        assert!(!text.iter().any(|(s, _)| s == unwanted), "{unwanted}");
                    }
                    assert!(!text.iter().any(|(s, _)| s.starts_with("Version ")));
                    let tree = accessible_frame(&ctx, &mut app, vec![]);
                    accessible_node(
                        &tree,
                        "Use the built-in player",
                        egui::accesskit::Role::Link,
                    );
                    app.backend.shutdown();
                }
            }
        }
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_pairing_wraps_a_long_device_name_without_hiding_it() {
        if !crate::soloist::install::supported() {
            return;
        }
        let (ctx, mut app) = accessible_app("soloist-long-device");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-onboarding,soloist-pairing"));
        let name = "Spotifast Soloist on the living room computer (12345678)";
        app.soloist_status = crate::soloist::Status::Pairing {
            name: name.into(),
            version: "test".into(),
        };
        let size = egui::vec2(760.0, 520.0);
        for _ in 0..3 {
            view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
        }
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        let text = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == name => Some(text),
                _ => None,
            })
            .expect("complete device name drawn");
        assert!(!text.galley.elided);
        assert!(text.galley.rows.len() > 1);
        let rect = text.galley.rect.translate(text.pos.to_vec2());
        assert!(rect.left() >= 0.0 && rect.right() <= size.x && rect.bottom() <= size.y);
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn soloist_verified_setup_offers_one_primary_action() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-ready-step");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-onboarding,soloist-ready"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let start = accessible_node(&tree, "Start listening", Role::Button);
        accessible_node(&tree, "Use the built-in player", Role::Link);
        assert_eq!(
            tree.nodes
                .iter()
                .filter(|(_, n)| n.role() == Role::Button && n.label() == Some("Start listening"))
                .count(),
            1
        );
        let text = view_frame_sized(
            &ctx,
            &mut app,
            vec![],
            App::frame_ui,
            egui::vec2(760.0, 520.0),
        );
        assert!(text.iter().any(|(s, _)| s == "Ready to listen"));
        assert!(!text.iter().any(|(s, _)| s.starts_with("Version ")
            || s == "Updates automatically."
            || s == "Setup, privacy and limitations"));
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(start, AccessibleAction::Click, None)],
        );
        assert_eq!(
            app.soloist_onboarding,
            crate::settings::SoloistOnboarding::Complete
        );
        app.backend.shutdown();
    }

    #[test]
    fn soloist_can_be_enabled_again_without_pasting_the_saved_key() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-saved-key");
        app.backend.set_offline(true);
        app.open(Page::Settings);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let button = accessible_node(&tree, "Set up Soloist", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(button, AccessibleAction::Click, None)],
        );
        assert!(app.settings.soloist_enabled);
        assert!(app.soloist_key.is_empty());
        assert!(matches!(
            app.soloist_status,
            crate::soloist::Status::Starting
        ));
        assert_eq!(app.soloist_view(), crate::app::SoloistView::Setup);
        app.backend.shutdown();
    }

    /// Someone who finished setup keeps the app when Soloist stops, with the
    /// message and one way forward over it, and no key field (the page this
    /// used to be).
    #[cfg(feature = "demo")]
    #[test]
    fn a_stopped_soloist_offers_try_again_over_the_app() {
        if !crate::soloist::install::supported() {
            return;
        }
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("soloist-stopped-banner");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-error,soloist-home"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.soloist_view(), crate::app::SoloistView::App);
        accessible_node(&tree, "Home", Role::Button);
        accessible_node(&tree, "Use the built-in player", Role::Button);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Download Soloist"))
        );
        let retry = accessible_node(&tree, "Try again", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(retry, AccessibleAction::Click, None)],
        );
        assert!(matches!(
            app.soloist_status,
            crate::soloist::Status::Starting
        ));
        app.backend.shutdown();
    }

    /// While Spotifast restarts the player there is nothing to press.
    #[cfg(feature = "demo")]
    #[test]
    fn a_reconnecting_soloist_asks_for_nothing() {
        let (ctx, mut app) = accessible_app("soloist-reconnecting-banner");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-reconnecting,soloist-home"));
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Try again"))
        );
        let text = view_frame_sized(
            &ctx,
            &mut app,
            vec![],
            App::frame_ui,
            egui::vec2(1180.0, 800.0),
        );
        assert!(text.iter().any(|(s, _)| s == "Reconnecting Soloist…"));
        app.backend.shutdown();
    }

    /// Setup says how far along it is, and a key that cannot be one never
    /// gets as far as the button (#1137 thought that button was dead).
    #[cfg(feature = "demo")]
    #[test]
    fn soloist_setup_shows_its_step_and_guards_the_key() {
        if !crate::soloist::install::supported() {
            return;
        }
        let (ctx, mut app) = accessible_app("soloist-key-step");
        app.backend.set_offline(true);
        apply_flags(&mut app, None, Some("soloist-onboarding,soloist-setup"));
        let size = egui::vec2(640.0, 800.0);
        for key in ["", "has a space"] {
            app.soloist_key = key.into();
            view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
            let text = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
            assert!(text.iter().any(|(s, _)| s == "Step 1 of 3"));
            assert_eq!(
                text.iter()
                    .any(|(s, _)| s == "That doesn't look like a Soloist key."),
                !key.is_empty(),
            );
        }
        app.backend.shutdown();
    }

    /// Long translations stay inside the card at the narrowest window.
    #[cfg(feature = "demo")]
    #[test]
    fn soloist_setup_fits_narrow_windows_in_every_language() {
        use clap::ValueEnum;
        if !crate::soloist::install::supported() {
            return;
        }
        for &locale in crate::i18n::Locale::value_variants() {
            for flag in [
                "soloist-welcome",
                "soloist-pairing",
                "soloist-error",
                "soloist-bad-build",
            ] {
                let (ctx, mut app) = accessible_app("soloist-narrow");
                app.backend.set_offline(true);
                apply_flags(&mut app, None, Some(&format!("soloist-onboarding,{flag}")));
                app.locale = locale;
                let size = egui::vec2(640.0, 800.0);
                view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                let text = view_frame_sized(&ctx, &mut app, vec![], App::frame_ui, size);
                for (label, rect) in &text {
                    assert!(
                        rect.left() >= 0.0 && rect.right() <= size.x,
                        "{locale:?} {flag}: {label} at {rect:?}"
                    );
                }
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn soloist_setup_states_render_in_both_themes() {
        let (ctx, mut app) = accessible_app("soloist");
        app.open(Page::Settings);
        for dark in [false, true] {
            app.settings.theme = if dark {
                crate::settings::ThemeChoice::Dark
            } else {
                crate::settings::ThemeChoice::Light
            };
            for status in [
                crate::soloist::Status::Off,
                crate::soloist::Status::NeedsKey,
                crate::soloist::Status::Downloading {
                    received: 5,
                    total: 10,
                },
                crate::soloist::Status::Pairing {
                    name: "Spotifast Soloist (12345678)".into(),
                    version: "1.3".into(),
                },
                crate::soloist::Status::Ready {
                    name: "Spotifast Soloist (12345678)".into(),
                    version: "1.3".into(),
                    expires: crate::soloist::install::now() + 86400,
                },
                crate::soloist::Status::Failed(crate::soloist::Failure::Stopped),
            ] {
                app.soloist_status = status;
                frame(&ctx, &mut app);
            }
        }
    }

    /// Every page, panel, and dialog lays out without panicking.
    #[test]
    fn every_surface_renders_headless() {
        let (ctx, mut app) = ui_fixture("render-test");
        populate(&mut app);
        // These frames never advance the clock or take pictures.
        app.reveal_theme_changes = false;

        let pages = [
            Page::Home,
            Page::TopSongs,
            Page::Search,
            Page::LikedSongs,
            Page::Albums,
            Page::Artists,
            Page::Podcasts,
            Page::Episodes,
            Page::Playlist("pl1".into()),
            Page::Playlist("missing".into()),
            Page::Album("alb0".into()),
            Page::Artist("art0".into()),
            Page::Show("sh0".into()),
            Page::Queue,
            Page::Settings,
        ];
        for page in pages {
            app.open(page.clone());
            for _ in 0..3 {
                frame(&ctx, &mut app);
            }
            assert_eq!(app.page(), &page);
        }
        app.settings.sidebar_visible = false;
        frame(&ctx, &mut app);
        app.settings.sidebar_visible = true;
        app.show_queue_panel = true;
        app.show_devices = true;
        frame(&ctx, &mut app);
        // Draw the Playing next section with a manual queue row.
        if let Loadable::Loaded(queue) = &app.queue
            && let Some(first) = queue.queue.first()
        {
            app.manual_queue = vec![first.uri().to_string()];
        }
        frame(&ctx, &mut app);
        app.manual_queue.clear();
        app.lyrics_uri = app.now_playing().map(|now| now.uri);
        app.lyrics = Loadable::Loaded(Some(sample_lyrics()));
        app.show_lyrics_panel = true;
        frame(&ctx, &mut app);
        app.lyrics_fullscreen = Some(false);
        frame(&ctx, &mut app);
        app.lyrics_fullscreen = None;
        app.show_lyrics_panel = false;
        for dialog in [
            Dialog::Shortcuts,
            Dialog::CreatePlaylist {
                name: "x".into(),
                public: true,
                add_uris: Default::default(),
            },
            Dialog::EditPlaylist {
                cover: Default::default(),
                id: "pl1".into(),
                name: "x".into(),
                description: String::new(),
                public: Some(false),
            },
            Dialog::ConfirmDeletePlaylist {
                id: "pl1".into(),
                name: "x".into(),
                owned: true,
            },
            Dialog::ConfirmPlaylistDuplicates {
                position: None,
                playlist_id: "pl1".into(),
                playlist_name: "x".into(),
                items: vec![PlayableItem::from(track(1))],
                duplicate_uris: vec!["spotify:track:trk1".into()],
            },
        ] {
            app.dialog = Some(dialog);
            frame(&ctx, &mut app);
        }
        app.settings.theme = crate::settings::ThemeChoice::Light;
        app.actions.push(Action::SettingsChanged);
        app.open(Page::Home);
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        assert!(!app.palette.dark);
        app.lyrics_fullscreen = Some(false);
        frame(&ctx, &mut app);
        app.backend.shutdown();
    }

    /// Virtual queue rows and library cards still draw a long list, and the
    /// library still asks for the next page when the end is near.
    #[test]
    fn a_long_virtual_queue_and_library_still_draw() {
        let (ctx, mut app) = ui_fixture("virtual-long");
        populate(&mut app);
        if let Loadable::Loaded(queue) = &mut app.queue {
            let seed = queue.queue.clone();
            queue.queue = seed.iter().cloned().cycle().take(200).collect();
            app.manual_queue = queue
                .queue
                .iter()
                .take(80)
                .map(|item| item.uri().to_string())
                .collect();
        }
        app.show_queue_panel = true;
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        app.library.albums.items = (0..80)
            .map(|index| SavedAlbum {
                added_at: None,
                album: album(index % 8),
            })
            .collect();
        app.library.albums.next_offset = Some(80);
        app.library.albums.loaded_once = true;
        app.open(Page::Albums);
        app.actions.clear();
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        app.backend.shutdown();
    }

    /// A drag in flight renders, and releasing it over an owned playlist
    /// row lands in the same add-to-playlist plumbing the row menu uses.
    #[test]
    fn dropping_selected_songs_on_a_sidebar_playlist_adds_them_all() {
        drop_songs_on_sidebar(2);
    }

    #[test]
    fn dropping_a_song_on_a_sidebar_playlist_adds_it() {
        drop_songs_on_sidebar(1);
    }

    fn drop_songs_on_sidebar(count: usize) {
        let (ctx, mut app) = ui_fixture("drag-test");
        populate(&mut app);
        app.library
            .playlists
            .get_mut()
            .expect("the demo library")
            .retain(|playlist| playlist.id == "pl1");
        app.open(Page::Playlist("pl1".into()));
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        let before = app.playlist_pages["pl1"].items.items.len();
        let mut dragged = vec![
            PlayableItem::from(Track {
                id: Some("not-in-demo-playlists".into()),
                uri: "spotify:track:not-in-demo-playlists".into(),
                name: "A new song".into(),
                ..Default::default()
            }),
            PlayableItem::from(Track {
                id: Some("also-not-in-demo-playlists".into()),
                uri: "spotify:track:also-not-in-demo-playlists".into(),
                name: "Another new song".into(),
                ..Default::default()
            }),
        ];

        dragged.truncate(count);

        // Sweep a held track down the sidebar; somewhere along the sweep
        // the pointer crosses an owned playlist row, and releasing there
        // must mark the playlist edit busy through the existing plumbing.
        // Where exactly the rows sit depends on the loaded fonts, so the
        // sweep does not hardcode a row position.
        let mut dropped = false;
        for step in 0..40 {
            let pos = egui::pos2(120.0, 120.0 + step as f32 * 15.0);
            egui::DragAndDrop::set_payload(
                &ctx,
                DragTrack {
                    title: "A new song".into(),
                    image: None,
                    items: dragged.clone(),
                    from: None,
                    source_playlist: None,
                },
            );
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert!(!egui::DragAndDrop::has_any_payload(&ctx));
            if app.playlist_busy {
                dropped = true;
                break;
            }
        }
        assert!(dropped, "no sweep position landed on an owned playlist row");
        assert_eq!(app.playlist_pages["pl1"].items.items.len(), before + count);
        assert_eq!(
            app.playlist_pages["pl1"].items.items[before..]
                .iter()
                .map(|row| row.playable().unwrap().uri())
                .collect::<Vec<_>>(),
            dragged.iter().map(PlayableItem::uri).collect::<Vec<_>>()
        );
        app.backend.shutdown();
    }

    #[test]
    fn selecting_album_rows_then_dragging_to_a_playlist_copies_display_order() {
        use egui::accesskit::Role;
        for compact in [false, true] {
            for sorted in [false, true] {
                let (ctx, mut app) =
                    accessible_app(&format!("album-selection-drag-{compact}-{sorted}"));
                app.settings.tracklist_compact = compact;
                let source = Page::Album("alb0".into());
                app.open(source.clone());
                let tracks = &mut app.album_pages.get_mut("alb0").unwrap().tracks;
                tracks.items.truncate(3);
                for (index, name) in ["Charlie", "Bravo", "Alpha"].iter().enumerate() {
                    tracks.items[index].name = name.to_string();
                    tracks.items[index].uri = format!("spotify:track:source{index}");
                    tracks.items[index].id = Some(format!("source{index}"));
                }
                tracks.total = Some(3);
                tracks.next_offset = None;
                tracks.revision += 1;
                if sorted {
                    app.table_sorts.insert(
                        source.clone(),
                        crate::model::TableSort {
                            column: crate::model::SortColumn::Title,
                            ascending: true,
                        },
                    );
                }
                let draw = |app: &mut App, mut events: Vec<egui::Event>, modifiers| {
                    events.insert(0, egui::Event::ModifiersChanged(modifiers));
                    accessible_frame(&ctx, app, events)
                };
                draw(&mut app, vec![], egui::Modifiers::NONE);
                let tree = draw(&mut app, vec![], egui::Modifiers::NONE);
                let row = |name: &str| {
                    let prefix = format!("Play {name},");
                    let bounds = tree
                        .nodes
                        .iter()
                        .find(|(_, node)| {
                            node.role() == Role::Button
                                && node.label().is_some_and(|label| label.starts_with(&prefix))
                        })
                        .unwrap()
                        .1
                        .bounds()
                        .unwrap();
                    egui::pos2(bounds.x0 as f32 + 130.0, bounds.y0 as f32 + 8.0)
                };
                let first = row(if sorted { "Alpha" } else { "Charlie" });
                let last = row(if sorted { "Charlie" } else { "Alpha" });
                // Pick in reverse order, using Cmd on macOS or Ctrl elsewhere.
                draw(
                    &mut app,
                    pointer_click(last, egui::PointerButton::Primary),
                    egui::Modifiers::NONE,
                );
                assert_eq!(
                    app.picked_rows(&source)
                        .map(|rows| rows.iter().copied().collect::<Vec<_>>()),
                    Some(vec![2]),
                    "first click at {last:?}, page {:?}",
                    app.page()
                );
                let modifier = egui::Modifiers {
                    command: true,
                    mac_cmd: cfg!(target_os = "macos"),
                    ctrl: !cfg!(target_os = "macos"),
                    ..Default::default()
                };
                let mut click = pointer_click(first, egui::PointerButton::Primary);
                for event in &mut click {
                    if let egui::Event::PointerButton { modifiers, .. } = event {
                        *modifiers = modifier;
                    }
                }
                draw(&mut app, click, modifier);
                assert_eq!(
                    app.picked_rows(&source)
                        .unwrap()
                        .iter()
                        .copied()
                        .collect::<Vec<_>>(),
                    [0, 2]
                );
                draw(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(last),
                        egui::Event::PointerButton {
                            pos: last,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    egui::Modifiers::NONE,
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(last + egui::vec2(15.0, 0.0))],
                    egui::Modifiers::NONE,
                );
                let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
                    .expect("drag from a selected row");
                let expected = if sorted {
                    ["spotify:track:source2", "spotify:track:source0"]
                } else {
                    ["spotify:track:source0", "spotify:track:source2"]
                };
                assert_eq!(
                    payload
                        .items
                        .iter()
                        .map(PlayableItem::uri)
                        .collect::<Vec<_>>(),
                    expected
                );
                assert_eq!(payload.from, None);
                let bounds = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| {
                        node.role() == Role::Button && node.label() == Some("Late night focus")
                    })
                    .unwrap()
                    .1
                    .bounds()
                    .unwrap();
                let target = egui::pos2(
                    ((bounds.x0 + bounds.x1) / 2.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                );
                let before = app.playlist_pages["pl1"].items.items.len();
                let playing = app.current_track_uri();
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(target)],
                    egui::Modifiers::NONE,
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerButton {
                        pos: target,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    egui::Modifiers::NONE,
                );
                assert_eq!(
                    app.playlist_pages["pl1"].items.items[before..]
                        .iter()
                        .map(|row| row.playable().unwrap().uri())
                        .collect::<Vec<_>>(),
                    expected
                );
                let sent = app.backend.take_playlist_add_requests();
                assert!(
                    matches!(sent.as_slice(), [crate::backend::ApiRequest::AddToPlaylist { playlist_id, uris, position: None, .. }] if playlist_id == "pl1" && uris == &expected)
                );
                assert_eq!(app.current_track_uri(), playing);
                app.backend.shutdown();
            }
        }
    }

    /// Double-clicking a playable Library row plays its context, in both the
    /// normal and compact sidebar modes. The first click still opens the page.
    #[test]
    fn double_clicking_a_sidebar_row_plays_its_context() {
        for compact in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("sidebar-double-click-{compact}"));
            app.settings.sidebar_compact = compact;
            let view = crate::ui::sidebar::show;
            view_frame(&ctx, &mut app, vec![], view);
            let painted = view_frame(&ctx, &mut app, vec![], view);
            let name = sidebar_text(&painted, "Sunday morning").center();
            app.actions.clear();
            let [first, second] = double_click(name);
            view_frame(&ctx, &mut app, first, view);
            view_frame(&ctx, &mut app, second, view);
            assert_eq!(played_contexts(&app), ["spotify:playlist:pl2"]);
            assert!(
                app.actions.iter().any(
                    |action| matches!(action, Action::Open(Page::Playlist(id)) if id == "pl2")
                ),
                "double click must still open the page"
            );
            app.backend.shutdown();
        }
    }

    /// A single Library row click keeps navigating and never starts playback.
    #[test]
    fn single_clicking_a_sidebar_row_only_navigates() {
        let (ctx, mut app) = accessible_app("sidebar-single-click");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Sunday morning").center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(name, egui::PointerButton::Primary),
            view,
        );
        assert!(played_contexts(&app).is_empty());
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::Open(Page::Playlist(id)) if id == "pl2"))
        );
        app.backend.shutdown();
    }

    /// A Liked Songs row plays the collection while its rows are still
    /// loading. It used to play only the loaded rows as a nameless list,
    /// which stopped after the last of them and gave Spotify no context.
    #[test]
    fn a_liked_row_plays_the_collection_before_all_rows_load() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("liked-row-plays-collection");
        app.open(Page::LikedSongs);
        let liked = &mut app.library.liked;
        liked.next_offset = Some(liked.items.len() as u32);
        assert!(!app.library.liked.is_complete(), "more rows to load");
        let chosen = PlayableItem::from(app.library.liked.items[1].track.as_ref().clone());
        let label = format!("Play {}, {}", chosen.name(), chosen.subtitle());
        // Only the page: its actions stay queued instead of being applied.
        let render = |app: &mut App, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 2200.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| crate::ui::collection::liked(app, ui),
            );
            output.textures_delta.clear();
            output
                .platform_output
                .accesskit_update
                .expect("screen-reader tree")
        };
        render(&mut app, vec![]);
        let tree = render(&mut app, vec![]);
        let row = accessible_node(&tree, &label, Role::Button);
        app.actions.clear();
        render(
            &mut app,
            vec![accessible_action(row, AccessibleAction::Click, None)],
        );
        let played = app.actions.iter().find_map(|action| match action {
            Action::PlayFromRow {
                context: RowContext::Context { uri: context, .. },
                uri,
                ..
            } => Some((context.clone(), uri.clone())),
            _ => None,
        });
        assert_eq!(
            played,
            Some((
                "spotify:user:demo:collection".to_string(),
                chosen.uri().to_string()
            ))
        );
        app.backend.shutdown();
    }

    #[test]
    fn double_clicking_a_sidebar_liked_row_plays_the_collection() {
        let (ctx, mut app) = accessible_app("sidebar-double-click-liked");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Liked Songs").center();
        app.actions.clear();
        let [first, second] = double_click(name);
        view_frame(&ctx, &mut app, first, view);
        view_frame(&ctx, &mut app, second, view);
        assert_eq!(played_contexts(&app), ["spotify:user:demo:collection"]);
        app.backend.shutdown();
    }

    #[test]
    fn double_clicking_a_sidebar_folder_plays_nothing() {
        use crate::player::RootlistEntry;
        let (ctx, mut app) = accessible_app("sidebar-double-click-folder");
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "f1".into(),
                name: "Focus".into(),
            },
            RootlistEntry::Playlist("spotify:playlist:pl1".into()),
            RootlistEntry::Playlist("spotify:playlist:pl2".into()),
            RootlistEntry::FolderEnd,
        ];
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Focus").center();
        app.actions.clear();
        let [first, second] = double_click(name);
        view_frame(&ctx, &mut app, first, view);
        view_frame(&ctx, &mut app, second, view);
        assert!(played_contexts(&app).is_empty(), "folders must not play");
        app.backend.shutdown();
    }

    /// The cover play button sits on top of its row. A double click on it
    /// sends one play command, not one for each click plus the row's.
    #[test]
    fn double_clicking_a_sidebar_cover_plays_once() {
        let (ctx, mut app) = accessible_app("sidebar-double-click-cover");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Sunday morning");
        // The cover is the 44 point square centered 34 points left of the
        // name and on the row's centre, nine points below the name line.
        let cover = egui::pos2(name.left() - 34.0, name.center().y + 9.0);
        app.actions.clear();
        let [first, second] = double_click(cover);
        view_frame(&ctx, &mut app, first, view);
        assert_eq!(played_contexts(&app), ["spotify:playlist:pl2"]);
        view_frame(&ctx, &mut app, second, view);
        assert_eq!(
            played_contexts(&app),
            ["spotify:playlist:pl2"],
            "the second click must not play again"
        );
        app.backend.shutdown();
    }

    /// The cover's control follows its row: the playlist that is playing
    /// offers pause on its cover, not a restart of the context.
    #[test]
    fn clicking_the_cover_of_the_playing_playlist_pauses() {
        let (ctx, mut app) = accessible_app("sidebar-cover-pause");
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        // The demo's remote snapshot plays the "Late night focus" playlist.
        let name = sidebar_text(&painted, "Late night focus");
        let cover = egui::pos2(name.left() - 34.0, name.center().y + 9.0);
        app.actions.clear();
        let [click, _] = double_click(cover);
        view_frame(&ctx, &mut app, click, view);
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::TogglePlay)),
            "the playing playlist's cover pauses"
        );
        assert!(
            played_contexts(&app).is_empty(),
            "the playing playlist must not be started over"
        );
        app.backend.shutdown();
    }

    /// A paused context keeps the play glyph, and pressing it resumes where
    /// the song was instead of starting the context over.
    #[test]
    fn clicking_the_cover_of_the_paused_playlist_resumes() {
        let (ctx, mut app) = accessible_app("sidebar-cover-resume");
        // The demo's remote snapshot plays "Late night focus"; pause it.
        app.remote.as_mut().unwrap().state.is_playing = false;
        let view = crate::ui::sidebar::show;
        view_frame(&ctx, &mut app, vec![], view);
        let painted = view_frame(&ctx, &mut app, vec![], view);
        let name = sidebar_text(&painted, "Late night focus");
        let cover = egui::pos2(name.left() - 34.0, name.center().y + 9.0);
        app.actions.clear();
        let [click, _] = double_click(cover);
        view_frame(&ctx, &mut app, click, view);
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::TogglePlay)),
            "the paused playlist's cover resumes"
        );
        assert!(
            played_contexts(&app).is_empty(),
            "the paused playlist must not be started over"
        );
        app.backend.shutdown();
    }

    /// The cover and title in the bottom-left player are a song source, not
    /// just links. The sidebar can therefore receive the same complete row it
    /// receives when a table song is dragged.
    #[test]
    fn dragging_the_now_playing_song_supplies_a_playlist_row() {
        let (ctx, mut app) = ui_fixture("now-playing-drag-test");
        populate(&mut app);
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }

        let start = egui::pos2(40.0, 755.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );

        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the bottom-left song should create a song payload");
        assert_eq!(payload.items.len(), 1);
        assert_eq!(payload.items[0].uri(), "spotify:track:trk0");
        assert_eq!(payload.from, None, "this is an add, not a playlist move");

        egui::DragAndDrop::clear_payload(&ctx);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        app.backend.shutdown();
    }

    /// Dropping a dragged song on the queue button in the player bar queues
    /// it, the same as the "Add to queue" menu item.
    #[test]
    fn dropping_a_dragged_song_on_the_queue_button_queues_it() {
        let (ctx, mut app) = accessible_app("queue-button-drop");
        let source_uri = app
            .queue
            .get()
            .unwrap()
            .currently_playing
            .clone()
            .unwrap()
            .uri()
            .to_string();

        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let button = accessible_node(&tree, "Queue", egui::accesskit::Role::Button);
        let bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == button)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        let end = egui::pos2(
            (bounds.x0 + bounds.x1) as f32 / 2.0,
            (bounds.y0 + bounds.y1) as f32 / 2.0,
        );

        // Drag the now-playing song from the bottom-left player, same
        // starting point as the equivalent playlist-insert test.
        let start = egui::pos2(40.0, 755.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        assert_eq!(payload.items[0].uri(), source_uri);

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(app.manual_queue, vec![source_uri]);
        assert!(
            app.toasts
                .iter()
                .any(|toast| toast.message == "1 song added to queue"),
            "{:?}",
            app.toasts
        );
        app.backend.shutdown();
    }

    /// Dropping a dragged song anywhere on the open queue list (side panel
    /// or full page) queues it. The queue has no positional drop slots, so
    /// any point in the list works, not just the toggle button.
    #[test]
    fn dropping_a_dragged_song_on_the_open_queue_list_queues_it() {
        let (ctx, mut app) = accessible_app("queue-list-drop");
        app.show_queue_panel = true;
        let source_uri = app
            .queue
            .get()
            .unwrap()
            .currently_playing
            .clone()
            .unwrap()
            .uri()
            .to_string();
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }

        // A point well inside the queue side panel's body, clear of its
        // close/save buttons and tab chips.
        let end = egui::pos2(1100.0, 300.0);

        let start = egui::pos2(40.0, 755.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        assert_eq!(payload.items[0].uri(), source_uri);

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(app.manual_queue, vec![source_uri]);
        assert!(
            app.toasts
                .iter()
                .any(|toast| toast.message == "1 song added to queue"),
            "{:?}",
            app.toasts
        );
        app.backend.shutdown();
    }

    /// Seeds three manually queued songs at the front of "Playing next",
    /// named "Queued 0".."Queued 2", for the queue-reorder tests below.
    /// Also makes the local player the active target, the only case where
    /// the queue can be reordered or inserted into positionally.
    fn seed_queued_songs(app: &mut App) -> Vec<String> {
        app.local_ready = true;
        app.local.track = Some(crate::player::LocalTrack {
            uri: app.now_playing().unwrap().uri,
            ..Default::default()
        });
        app.local.playback = crate::player::Playback::Paused;
        let songs: Vec<Track> = (0..3)
            .map(|index| {
                let mut t = track(index);
                t.uri = format!("spotify:track:queued{index}");
                t.id = Some(format!("queued{index}"));
                t.name = format!("Queued {index}");
                t
            })
            .collect();
        if let Loadable::Loaded(queue) = &mut app.queue {
            for (offset, song) in songs.iter().enumerate() {
                queue.queue.insert(offset, PlayableItem::from(song.clone()));
            }
        }
        let uris: Vec<String> = songs.iter().map(|song| song.uri.clone()).collect();
        app.manual_queue = uris.clone();
        uris
    }

    /// Dragging a song already in "Playing next" and dropping it elsewhere
    /// in the queue moves it there instead of adding a duplicate.
    #[test]
    fn dragging_a_queued_row_within_the_queue_reorders_it() {
        let (ctx, mut app) = accessible_app("queue-reorder");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                })
                .unwrap_or_else(|| panic!("missing row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let start_row = row_rect("Queued 0");
        let start = egui::pos2(start_row.left() + 80.0, start_row.center().y);
        // Dropped past the last queued row: moves to the end of "Playing next".
        let last_row = row_rect("Queued 2");
        let end = egui::pos2(last_row.left() + 130.0, last_row.bottom() - 1.0);

        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
        );
        let payload =
            egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");
        assert_eq!(
            payload.from,
            Some(("queue".to_string(), 0)),
            "the queue row must tag itself as the move source"
        );

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(
            app.manual_queue,
            vec![uris[1].clone(), uris[2].clone(), uris[0].clone()],
            "moved, not duplicated"
        );
        app.backend.shutdown();
    }

    /// Right-clicking a song under Playing next offers to take it out of
    /// the queue, and doing so removes that row; a Next up row, which
    /// plays from the context, offers no such entry (#721).
    #[test]
    fn a_queued_rows_menu_removes_it_from_the_queue() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("queue-remove");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        // The queue panel's own row: some of its songs are also on the
        // page behind it, and the panel opens against the right edge.
        let row_center = |tree: &egui::accesskit::TreeUpdate, name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                        && node
                            .bounds()
                            .is_some_and(|bounds| bounds.x0 >= 900.0 && bounds.y1 <= 800.0)
                })
                .unwrap_or_else(|| panic!("missing queue row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::pos2(
                ((bounds.x0 + bounds.x1) / 2.0) as f32,
                ((bounds.y0 + bounds.y1) / 2.0) as f32,
            )
        };
        let has_remove = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Remove from queue"))
        };

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let next_up = row_center(&tree, "Otomo");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(next_up, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        accessible_node(&tree, "Add to queue", Role::Button);
        assert!(!has_remove(&tree), "a Next up row cannot be removed");
        accessible_frame(
            &ctx,
            &mut app,
            vec![keyboard(egui::Key::Escape, egui::Modifiers::NONE)],
        );

        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let queued = row_center(&tree, "Queued 1");
        accessible_frame(
            &ctx,
            &mut app,
            pointer_click(queued, egui::PointerButton::Secondary),
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let remove = accessible_node(&tree, "Remove from queue", Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                remove,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        assert_eq!(app.manual_queue, [uris[0].clone(), uris[2].clone()]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree.nodes.iter().any(|(_, node)| node
                .label()
                .is_some_and(|text| text.starts_with("Play Queued 1,"))),
            "the removed row leaves the queue at once"
        );
        app.backend.shutdown();
    }

    /// If the playing song advances (consuming the front queued row) while a
    /// queued row is mid-drag, the drop must still act on the song that was
    /// actually picked up, not on whatever now sits at the drag's recorded
    /// start index.
    #[test]
    fn dragging_a_queued_row_while_next_advances_moves_the_dragged_song() {
        let (ctx, mut app) = accessible_app("queue-reorder-mid-drag-advance");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                })
                .unwrap_or_else(|| panic!("missing row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        // "Queued 1" is dragged; row 0's slot is the drop target, captured
        // now so the drop still lands there once row 0 shifts up.
        let start_row = row_rect("Queued 1");
        let start = egui::pos2(start_row.left() + 80.0, start_row.center().y);
        let front_slot = row_rect("Queued 0");
        let end = egui::pos2(front_slot.left() + 130.0, front_slot.top() + 1.0);

        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
        );
        let payload =
            egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");
        assert_eq!(
            payload.from,
            Some(("queue".to_string(), 1)),
            "the queue row must tag itself as the move source"
        );

        // "Next" fires mid-drag: the front queued row is consumed and every
        // later row's index shifts down by one, so index 1 (the recorded
        // drag source) now names "Queued 2" instead of the dragged song.
        app.manual_queue.remove(0);
        if let Loadable::Loaded(queue) = &mut app.queue {
            queue.queue.remove(0);
        }

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        // The dragged song ("Queued 1") had already shifted to the front on
        // its own; dropping it back on the front slot is a no-op. Trusting
        // the stale index 1 would instead have moved "Queued 2" (the wrong
        // song) to the front.
        assert_eq!(
            app.manual_queue,
            vec![uris[1].clone(), uris[2].clone()],
            "the dragged song stays put instead of the wrong row moving"
        );
        app.backend.shutdown();
    }

    /// "Next up" plays from the current context, not from a list Spotifast
    /// can rewrite, so it is never a drop target: dropping a queued row on
    /// it must not move or insert anything, even though the row sits inside
    /// the same scrollable list as "Playing next".
    #[test]
    fn dropping_a_queued_row_on_next_up_does_nothing() {
        let (ctx, mut app) = accessible_app("queue-reorder-next-up-not-a-target");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        // "Otomo" is also a demo library track shown elsewhere on the page
        // behind the queue side panel, so match on the queue panel's own
        // on-screen column (it opens flush against the right edge) rather
        // than the first node with a matching label.
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                        && node
                            .bounds()
                            .is_some_and(|bounds| bounds.x0 >= 900.0 && bounds.y1 <= 800.0)
                })
                .unwrap_or_else(|| panic!("missing on-screen queue row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        let start_row = row_rect("Queued 0");
        let start = egui::pos2(start_row.left() + 80.0, start_row.center().y);
        // "Otomo" is the first row of "Next up", from the default demo
        // queue past the three manually queued rows seeded above.
        let next_up_row = row_rect("Otomo");
        // The "Next up" heading sits just below Playing next's last row.
        let heading = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Next up") || node.value() == Some("Next up"))
            .and_then(|(_, node)| node.bounds())
            .expect("the Next up heading");
        let heading = egui::Rect::from_min_max(
            egui::pos2(heading.x0 as f32, heading.y0 as f32),
            egui::pos2(heading.x1 as f32, heading.y1 as f32),
        );

        for end in [
            egui::pos2(next_up_row.left() + 130.0, next_up_row.center().y),
            egui::pos2(heading.left() + 130.0, heading.center().y),
            egui::pos2(heading.left() + 130.0, heading.top() + 1.0),
        ] {
            frame_events(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(start),
                    egui::Event::PointerButton {
                        pos: start,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
            );
            egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");

            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            frame_events(&ctx, &mut app, vec![]);

            assert_eq!(
                app.manual_queue, uris,
                "Next up is never a drop target: nothing moves or gets inserted (dropped at {end:?})"
            );
        }
        app.backend.shutdown();
    }

    /// Holding a dragged queue row at the bottom edge of the open queue
    /// scrolls it, as the playlist table does, so a row can be moved past
    /// the rows that fit on screen.
    #[test]
    fn dragging_a_queued_row_scrolls_a_long_playing_next() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("queue-drag-scroll");
        app.show_queue_panel = true;
        seed_queued_songs(&mut app);
        let songs: Vec<Track> = (3..40)
            .map(|index| {
                let mut t = track(index);
                t.uri = format!("spotify:track:queued{index}");
                t.id = Some(format!("queued{index}"));
                t.name = format!("Queued {index}");
                t
            })
            .collect();
        if let Loadable::Loaded(queue) = &mut app.queue {
            for (offset, song) in songs.iter().enumerate() {
                queue
                    .queue
                    .insert(3 + offset, PlayableItem::from(song.clone()));
            }
        }
        app.manual_queue
            .extend(songs.iter().map(|song| song.uri.clone()));
        let uris = app.manual_queue.clone();
        let on_screen = |tree: &egui::accesskit::TreeUpdate, name: &str| {
            let prefix = format!("Play {name},");
            tree.nodes.iter().find_map(|(_, node)| {
                (node.role() == Role::Button
                    && node.label().is_some_and(|text| text.starts_with(&prefix)))
                .then(|| node.bounds())
                .flatten()
                .filter(|bounds| bounds.x0 >= 900.0)
            })
        };
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            on_screen(&tree, "Queued 39").is_none(),
            "the last queued row starts out of view"
        );
        let first = on_screen(&tree, "Queued 0").expect("the first queued row is shown");
        let start = egui::pos2(first.x0 as f32 + 80.0, ((first.y0 + first.y1) / 2.0) as f32);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
        );
        egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("a reorderable queue row drags");
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(egui::pos2(
                start.x,
                800.0 - crate::theme::PLAYER_BAR_HEIGHT - 14.0,
            ))],
        );
        for _ in 0..400 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            on_screen(&tree, "Queued 39").is_some(),
            "holding the drag at the bottom edge scrolls Playing next into view"
        );
        assert_eq!(
            app.manual_queue, uris,
            "scrolling alone must not reorder rows"
        );
        egui::DragAndDrop::clear_payload(&ctx);
        app.backend.shutdown();
    }

    /// With nothing manually queued yet, every row the open queue shows
    /// belongs to "Next up", so the panel offers no drop target at all:
    /// neither a Next up row nor its heading takes a dragged song. The
    /// player bar's Queue button still does.
    #[test]
    fn dropping_a_song_on_next_up_with_an_empty_playing_next_does_nothing() {
        use egui::accesskit::Role;
        let (ctx, mut app) = accessible_app("queue-empty-playing-next-not-a-target");
        app.show_queue_panel = true;
        // Make the local player the active target, like `seed_queued_songs`,
        // but leave "Playing next" empty.
        app.local_ready = true;
        app.local.track = Some(crate::player::LocalTrack {
            uri: app.now_playing().unwrap().uri,
            ..Default::default()
        });
        app.local.playback = crate::player::Playback::Paused;
        assert!(app.manual_queue.is_empty());
        assert!(app.queue_locally_reorderable());

        let source_uri = app
            .queue
            .get()
            .unwrap()
            .currently_playing
            .clone()
            .unwrap()
            .uri()
            .to_string();

        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let bounds_of = |id: egui::accesskit::NodeId| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(node, _)| *node == id)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        // "Otomo" is the first row of the default demo queue's "Next up".
        // It is also a demo library track shown elsewhere on the page
        // behind the queue side panel, so match on the queue panel's own
        // on-screen column (it opens flush against the right edge) rather
        // than the first node with a matching label.
        let row = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::Button
                    && node
                        .label()
                        .is_some_and(|text| text.starts_with("Play Otomo,"))
                    && node
                        .bounds()
                        .is_some_and(|bounds| bounds.x0 >= 900.0 && bounds.y1 <= 800.0)
            })
            .unwrap_or_else(|| panic!("missing on-screen queue row Otomo"))
            .0;
        let row = bounds_of(row);
        let heading = tree
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Next up") || node.value() == Some("Next up"))
            .expect("the Next up heading")
            .0;
        let heading = bounds_of(heading);
        // The player bar's Queue button, not the queue panel's Queue tab.
        let button = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == Role::Button
                    && node.label() == Some("Queue")
                    && node.bounds().is_some_and(|bounds| {
                        bounds.y0 >= f64::from(800.0 - crate::theme::PLAYER_BAR_HEIGHT)
                    })
            })
            .expect("the player bar's Queue button")
            .0;
        let button = bounds_of(button);

        let drag_to = |app: &mut App, end: egui::Pos2| {
            let start = egui::pos2(40.0, 755.0);
            frame_events(
                &ctx,
                app,
                vec![
                    egui::Event::PointerMoved(start),
                    egui::Event::PointerButton {
                        pos: start,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            frame_events(
                &ctx,
                app,
                vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
            );
            let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
                .expect("dragging the now-playing song should create a payload");
            assert_eq!(payload.items[0].uri(), source_uri);
            frame_events(&ctx, app, vec![egui::Event::PointerMoved(end)]);
            frame_events(
                &ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            frame_events(&ctx, app, vec![]);
        };

        for end in [
            egui::pos2(row.left() + 130.0, row.center().y),
            egui::pos2(row.left() + 130.0, row.top() + 2.0),
            heading.center(),
            egui::pos2(heading.left() + 130.0, heading.top() - 2.0),
        ] {
            drag_to(&mut app, end);
            assert!(
                app.manual_queue.is_empty(),
                "Next up is never a drop target, even when Playing next has no rows of its own (dropped at {end:?})"
            );
        }

        drag_to(&mut app, button.center());
        assert_eq!(
            app.manual_queue,
            vec![source_uri],
            "the Queue button still queues the dropped song"
        );
        app.backend.shutdown();
    }

    /// Dropping a song from elsewhere at a specific row in "Playing next"
    /// inserts it there instead of always appending at the end.
    #[test]
    fn dropping_a_new_song_at_a_queue_position_inserts_it_there() {
        let (ctx, mut app) = accessible_app("queue-insert-position");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let row_rect = |name: &str| {
            let prefix = format!("Play {name},");
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == egui::accesskit::Role::Button
                        && node.label().is_some_and(|text| text.starts_with(&prefix))
                })
                .unwrap_or_else(|| panic!("missing row {name}"))
                .1
                .bounds()
                .unwrap();
            egui::Rect::from_min_max(
                egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
            )
        };
        // Drop on top of "Queued 1": inserts before it.
        let target_row = row_rect("Queued 1");
        let end = egui::pos2(target_row.left() + 130.0, target_row.top() + 1.0);

        let start = egui::pos2(40.0, 755.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        let dropped_uri = payload.items[0].uri().to_string();

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(
            app.manual_queue,
            vec![
                uris[0].clone(),
                dropped_uri,
                uris[1].clone(),
                uris[2].clone(),
            ],
        );
        app.backend.shutdown();
    }

    /// Without local playback active, neither the Web API nor librespot can
    /// reorder or insert into the live queue, so a drop still just appends,
    /// exactly like before this position-aware behavior existed.
    #[test]
    fn dropping_on_the_queue_without_local_playback_still_just_appends() {
        let (ctx, mut app) = accessible_app("queue-remote-fallback");
        app.show_queue_panel = true;
        let uris = seed_queued_songs(&mut app);
        app.local_ready = false;
        assert!(!app.queue_locally_reorderable());
        for _ in 0..3 {
            frame_events(&ctx, &mut app, vec![]);
        }
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let bounds = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Button
                    && node
                        .label()
                        .is_some_and(|text| text.starts_with("Play Queued 0,"))
            })
            .unwrap()
            .1
            .bounds()
            .unwrap();
        // Drop right on the first queued row; without local playback this
        // still appends at the end, ignoring the row it landed on.
        let end = egui::pos2(bounds.x0 as f32 + 130.0, bounds.y0 as f32 + 2.0);

        let start = egui::pos2(40.0, 755.0);
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerMoved(start + egui::vec2(20.0, -10.0))],
        );
        let payload = egui::DragAndDrop::payload::<DragTrack>(&ctx)
            .expect("dragging the now-playing song should create a payload");
        assert_eq!(payload.from, None, "not reorderable, so not tagged as one");
        let dropped_uri = payload.items[0].uri().to_string();

        frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
        frame_events(
            &ctx,
            &mut app,
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );

        assert_eq!(
            app.manual_queue,
            vec![
                uris[0].clone(),
                uris[1].clone(),
                uris[2].clone(),
                dropped_uri
            ],
        );
        app.backend.shutdown();
    }

    /// Pins are pins: dropping a pinned row at the top of the block
    /// reorders the pins themselves, and the rest of the shelf stays in
    /// its automatic order.
    #[test]
    fn dragging_within_the_pinned_block_reorders_it() {
        let (ctx, mut app) = ui_fixture("reorder-test");
        populate(&mut app);
        app.settings.pinned_contexts =
            vec!["spotify:playlist:pl2".into(), "spotify:playlist:pl4".into()];
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }

        // Sweep from the top: the first slot inside the list drops the
        // dragged row above Liked Songs. Where the list begins
        // depends on the loaded fonts, so the sweep does not hardcode it.
        let mut dropped = false;
        for step in 0..40 {
            let pos = egui::pos2(120.0, 100.0 + step as f32 * 10.0);
            egui::DragAndDrop::set_payload(
                &ctx,
                DragEntry {
                    uri: "spotify:playlist:pl4".into(),
                    title: "Release Radar".into(),
                    image: None,
                },
            );
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            egui::DragAndDrop::clear_payload(&ctx);
            if app.settings.pinned_contexts.first().map(String::as_str)
                == Some("spotify:playlist:pl4")
            {
                dropped = true;
                break;
            }
        }
        assert!(dropped, "no sweep position landed in the pinned block");
        assert_eq!(
            app.settings.pinned_contexts,
            vec![
                "spotify:playlist:pl4".to_string(),
                crate::settings::LIKED_SONGS_KEY.to_string(),
                "spotify:playlist:pl2".to_string(),
            ],
        );
        assert!(app.settings.sidebar_order.is_empty());
        app.backend.shutdown();
    }

    /// Reordering unpinned playlists creates a custom sidebar order.
    #[test]
    fn dropping_between_unpinned_playlists_creates_the_custom_order() {
        let (ctx, mut app) = ui_fixture("unpinned-test");
        populate(&mut app);
        assert!(app.settings.pinned_contexts.is_empty());
        assert!(app.settings.sidebar_order.is_empty());
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }

        // Sweep from the top; the first slot inside the list is the one
        // right under Liked Songs, between what were the first two
        // unpinned playlists.
        let mut dropped = false;
        for step in 0..40 {
            let pos = egui::pos2(120.0, 100.0 + step as f32 * 10.0);
            egui::DragAndDrop::set_payload(
                &ctx,
                DragEntry {
                    uri: "spotify:playlist:pl4".into(),
                    title: "Release Radar".into(),
                    image: None,
                },
            );
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            egui::DragAndDrop::clear_payload(&ctx);
            if !app.settings.sidebar_order.is_empty() {
                dropped = true;
                break;
            }
        }
        assert!(dropped, "no sweep position landed below Liked Songs");
        let expected: Vec<String> = [0, 4]
            .into_iter()
            .chain((1..PLAYLISTS.len()).filter(|index| *index != 4))
            .map(|index| format!("spotify:playlist:pl{index}"))
            .collect();
        assert_eq!(app.settings.sidebar_order, expected);
        assert_eq!(
            app.settings.library_pins(),
            [crate::settings::LIKED_SONGS_KEY]
        );
        app.backend.shutdown();
    }

    #[test]
    fn dragging_liked_songs_moves_it_and_its_menu_can_pin_it_again() {
        use crate::settings::LIKED_SONGS_KEY;
        use egui::accesskit::Role;
        for compact in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("liked-drag-{compact}"));
            app.settings.sidebar_compact = compact;
            app.rootlist.clear();
            app.settings.pinned_contexts = vec!["spotify:playlist:pl2".into()];
            app.settings.sidebar_order = (0..PLAYLISTS.len())
                .filter(|index| *index != 2)
                .map(|index| format!("spotify:playlist:pl{index}"))
                .collect();
            let row = |tree: &egui::accesskit::TreeUpdate, label: &str| {
                let bounds = tree
                    .nodes
                    .iter()
                    .find(|(_, node)| {
                        node.role() == Role::Button
                            && node.label() == Some(label)
                            && node.bounds().is_some_and(|bounds| bounds.x0 < 250.0)
                    })
                    .unwrap_or_else(|| panic!("missing sidebar row {label}"))
                    .1
                    .bounds()
                    .unwrap();
                egui::Rect::from_min_max(
                    egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                    egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                )
            };
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let source = row(&tree, "Liked Songs").center();
            let target = row(&tree, "Late night focus");
            let target = egui::pos2(source.x, target.top() + 1.0);
            accessible_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(source),
                    egui::Event::PointerButton {
                        pos: source,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(source + egui::vec2(12.0, 0.0))],
            );
            assert_eq!(
                egui::DragAndDrop::payload::<DragEntry>(&ctx).unwrap().uri,
                LIKED_SONGS_KEY
            );
            accessible_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(target)]);
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert!(!app.settings.liked_songs_pinned);
            assert_eq!(
                &app.settings.sidebar_order[..3],
                [
                    "spotify:playlist:pl0",
                    LIKED_SONGS_KEY,
                    "spotify:playlist:pl1"
                ]
            );
            let expected = app.settings.sidebar_order.clone();
            let path = app.dirs.config.join("liked-placement.json");
            app.settings.save(&path);
            app.settings = Settings::load(&path);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            assert_eq!(app.settings.sidebar_order, expected);
            assert!(row(&tree, "Discover Weekly").top() < row(&tree, "Liked Songs").top());
            assert!(row(&tree, "Liked Songs").top() < row(&tree, "Late night focus").top());
            let source = row(&tree, "Liked Songs").center();
            accessible_frame(
                &ctx,
                &mut app,
                pointer_click(source, egui::PointerButton::Secondary),
            );
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let pin = accessible_node(&tree, "Pin to top", Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(pin, egui::accesskit::Action::Click, None)],
            );
            assert_eq!(
                app.settings.library_pins(),
                ["spotify:playlist:pl2", LIKED_SONGS_KEY]
            );
            assert!(
                !app.settings
                    .sidebar_order
                    .iter()
                    .any(|key| key == LIKED_SONGS_KEY)
            );
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let source = row(&tree, "Liked Songs").center();
            accessible_frame(
                &ctx,
                &mut app,
                pointer_click(source, egui::PointerButton::Secondary),
            );
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let unpin = accessible_node(&tree, "Unpin", Role::Button);
            accessible_frame(
                &ctx,
                &mut app,
                vec![accessible_action(
                    unpin,
                    egui::accesskit::Action::Click,
                    None,
                )],
            );
            assert!(!app.settings.liked_songs_pinned);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let target = row(&tree, "Liked Songs").center();
            app.saved.insert("spotify:track:trk0".into(), false);
            let source = egui::pos2(40.0, 755.0);
            accessible_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(source),
                    egui::Event::PointerButton {
                        pos: source,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(source + egui::vec2(16.0, 0.0))],
            );
            assert_eq!(
                egui::DragAndDrop::payload::<DragTrack>(&ctx).unwrap().items[0].uri(),
                "spotify:track:trk0"
            );
            accessible_frame(&ctx, &mut app, vec![egui::Event::PointerMoved(target)]);
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert_eq!(
                app.is_saved("spotify:track:trk0"),
                Some(true),
                "dropping a song on the relocated row still saves it"
            );
            assert!(app.backend.take_playlist_add_requests().is_empty());
            app.backend.shutdown();
        }
    }

    #[test]
    fn queue_and_player_drags_insert_at_the_chosen_playlist_position() {
        for from_queue in [false, true] {
            for compact in [false, true] {
                for position in [0, 1, 4] {
                    let (ctx, mut app) =
                        accessible_app(&format!("insert-drag-{from_queue}-{compact}-{position}"));
                    app.settings.tracklist_compact = compact;
                    app.show_queue_panel = from_queue;
                    app.open(Page::Playlist("pl1".into()));
                    let items = &mut app.playlist_pages.get_mut("pl1").unwrap().items;
                    items.items.truncate(4);
                    for (index, row) in items.items.iter_mut().enumerate() {
                        if let Some(PlayableItem::Track(track)) = &mut row.item {
                            let track = std::sync::Arc::make_mut(track);
                            track.uri = format!("spotify:track:destination{index}");
                            track.id = Some(format!("destination{index}"));
                            track.name = format!("Destination {index}");
                        }
                    }
                    items.total = Some(4);
                    items.next_offset = None;
                    items.revision += 1;
                    let queue_before: Vec<_> = app
                        .queue
                        .get()
                        .unwrap()
                        .queue
                        .iter()
                        .map(|item| item.uri().to_string())
                        .collect();
                    let manual_before = app.manual_queue.clone();
                    let playing_before = app.current_track_uri();
                    let source_item = if from_queue {
                        app.queue.get().unwrap().queue[0].clone()
                    } else {
                        app.queue.get().unwrap().currently_playing.clone().unwrap()
                    };
                    accessible_frame(&ctx, &mut app, vec![]);
                    let tree = accessible_frame(&ctx, &mut app, vec![]);
                    let row_rect = |name: &str| {
                        let prefix = format!("Play {name},");
                        let bounds = tree
                            .nodes
                            .iter()
                            .find(|(_, node)| {
                                node.role() == egui::accesskit::Role::Button
                                    && node.label().is_some_and(|text| text.starts_with(&prefix))
                            })
                            .unwrap_or_else(|| panic!("missing row {name}"))
                            .1
                            .bounds()
                            .unwrap();
                        egui::Rect::from_min_max(
                            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                        )
                    };
                    let start = if from_queue {
                        let row = row_rect(source_item.name());
                        egui::pos2(row.left() + 80.0, row.center().y)
                    } else {
                        egui::pos2(40.0, 755.0)
                    };
                    let row = row_rect(&format!("Destination {}", position.min(3)));
                    let end = egui::pos2(
                        row.left() + 130.0,
                        if position == 4 {
                            row.bottom() - 1.0
                        } else {
                            row.top() + 1.0
                        },
                    );
                    frame_events(
                        &ctx,
                        &mut app,
                        vec![
                            egui::Event::PointerMoved(start),
                            egui::Event::PointerButton {
                                pos: start,
                                button: egui::PointerButton::Primary,
                                pressed: true,
                                modifiers: egui::Modifiers::NONE,
                            },
                        ],
                    );
                    frame_events(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerMoved(start + egui::vec2(15.0, -10.0))],
                    );
                    let payload =
                        egui::DragAndDrop::payload::<DragTrack>(&ctx).expect("real source drag");
                    assert_eq!(payload.items[0].uri(), source_item.uri());
                    assert_eq!(payload.from, None);
                    frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(end)]);
                    frame_events(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerButton {
                            pos: end,
                            button: egui::PointerButton::Primary,
                            pressed: false,
                            modifiers: egui::Modifiers::NONE,
                        }],
                    );
                    let rows = &app.playlist_pages["pl1"].items.items;
                    assert_eq!(rows.len(), 5, "{from_queue} {compact} {position}");
                    assert_eq!(rows[position].playable().unwrap().uri(), source_item.uri());
                    let sent = app.backend.take_playlist_add_requests();
                    assert!(
                        matches!(sent.as_slice(), [crate::backend::ApiRequest::AddToPlaylist { playlist_id, position: Some(at), uris, .. }] if playlist_id == "pl1" && *at == position as u32 && uris == &[source_item.uri()])
                    );
                    assert_eq!(app.current_track_uri(), playing_before);
                    assert_eq!(app.manual_queue, manual_before);
                    assert_eq!(
                        app.queue
                            .get()
                            .unwrap()
                            .queue
                            .iter()
                            .map(|item| item.uri().to_string())
                            .collect::<Vec<_>>(),
                        queue_before
                    );
                    app.backend.shutdown();
                }
            }
        }
    }

    #[test]
    fn playlist_drop_targets_cover_empty_lists_and_preserve_editing_boundaries() {
        for mode in [
            "foreign",
            "empty",
            "multiple",
            "own-multiple",
            "readonly",
            "sorted",
            "filtered",
        ] {
            let (ctx, mut app) = accessible_app(&format!("playlist-drop-target-{mode}"));
            let mut target = track(0);
            target.name = "Drop target".into();
            target.uri = "spotify:track:destination".into();
            let rows = vec![(PlayableItem::from(target), None, None)];
            if mode == "sorted" {
                app.table_sorts.insert(
                    Page::Playlist("pl1".into()),
                    crate::model::TableSort {
                        column: crate::model::SortColumn::Title,
                        ascending: true,
                    },
                );
            }
            let draw = |app: &mut App, events, empty| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(760.0, 620.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        crate::ui::collection::table(
                            app,
                            ui,
                            crate::ui::collection::Table {
                                pagination: None,
                                items: if empty { &[] } else { &rows },
                                row_offset: if mode == "empty" { 0 } else { 100 },
                                context: crate::model::RowContext::Context {
                                    uri: "spotify:playlist:pl1".into(),
                                    editable_playlist: (mode != "readonly")
                                        .then(|| ("pl1".into(), None)),
                                },
                                show_album: false,
                                show_cover: true,
                                show_added: false,
                                show_added_by: false,
                                show_plays: false,
                                page: Page::Playlist("pl1".into()),
                                loading: false,
                                error: None,
                                can_load_more: false,
                                filter: if mode == "filtered" {
                                    "Drop target"
                                } else {
                                    ""
                                },
                                items_revision: u64::from(empty),
                                plays_shown_rows: false,
                            },
                        );
                    },
                );
                output.textures_delta.clear();
                output.platform_output.accesskit_update.unwrap()
            };
            draw(&mut app, vec![], false);
            let tree = draw(&mut app, vec![], false);
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label()
                        .is_some_and(|label| label.starts_with("Play Drop target,"))
                })
                .unwrap()
                .1
                .bounds()
                .unwrap();
            let end = egui::pos2(
                bounds.x0 as f32 + 140.0,
                if mode == "empty" {
                    400.0
                } else {
                    bounds.y0 as f32 + 2.0
                },
            );
            let dragged =
                app.queue.get().unwrap().queue[..if matches!(mode, "multiple" | "own-multiple") {
                    2
                } else {
                    1
                }]
                    .to_vec();
            let expected: Vec<_> = dragged.iter().map(|item| item.uri().to_string()).collect();
            egui::DragAndDrop::set_payload(
                &ctx,
                DragTrack {
                    title: dragged[0].name().into(),
                    image: None,
                    items: dragged,
                    from: (mode == "foreign").then(|| ("pl2".into(), 5)),
                    source_playlist: match mode {
                        "foreign" => Some("pl2".into()),
                        "own-multiple" => Some("pl1".into()),
                        _ => None,
                    },
                },
            );
            draw(
                &mut app,
                vec![
                    egui::Event::PointerMoved(end),
                    egui::Event::PointerButton {
                        pos: end,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                mode == "empty",
            );
            app.actions.clear();
            draw(
                &mut app,
                vec![egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                mode == "empty",
            );
            if matches!(mode, "foreign" | "empty" | "multiple") {
                assert!(
                    matches!(app.actions.as_slice(), [Action::InsertInPlaylist { playlist_id, position, items }] if playlist_id == "pl1" && *position == if mode == "empty" { 0 } else { 100 } && items.iter().map(PlayableItem::uri).collect::<Vec<_>>() == expected),
                    "{mode}: {:?}",
                    app.actions
                );
            } else {
                assert!(
                    !app.actions.iter().any(|action| matches!(
                        action,
                        Action::InsertInPlaylist { .. } | Action::MoveInPlaylist { .. }
                    )),
                    "{mode}"
                );
            }
            app.backend.shutdown();
        }
    }

    #[test]
    fn dragging_at_playlist_edges_reaches_rows_beyond_the_viewport() {
        for compact in [false, true] {
            for upwards in [false, true] {
                let (ctx, mut app) = accessible_app(&format!("drag-scroll-{compact}-{upwards}"));
                app.settings.tracklist_compact = compact;
                app.open(Page::Playlist("pl1".into()));
                let items = &mut app.playlist_pages.get_mut("pl1").unwrap().items.items;
                let count = items.len();
                assert!(count > 20);
                for (index, name) in [(0, "First song"), (count - 1, "Last song")] {
                    if let Some(PlayableItem::Track(track)) = &mut items[index].item {
                        let track = std::sync::Arc::make_mut(track);
                        track.name = name.into();
                    }
                }
                let from = if upwards { count - 1 } else { 0 };
                let dragged_uri = items[from].playable().unwrap().uri().to_string();
                let mut time = 0.0;
                let mut draw = |app: &mut App, events, offset: Option<f32>| {
                    time += 1.0 / 60.0;
                    let mut result = None;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(760.0, 620.0),
                            )),
                            time: Some(time),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            let mut scroll = egui::ScrollArea::vertical()
                                .id_salt("drag-scroll-playlist")
                                .auto_shrink([false, false]);
                            if let Some(offset) = offset {
                                scroll = scroll.vertical_scroll_offset(offset);
                            }
                            let shown = scroll
                                .show(ui, |ui| crate::ui::collection::playlist(app, ui, "pl1"));
                            result = Some((shown.state.clamped_offset().y, shown.inner_rect));
                        },
                    );
                    output.textures_delta.clear();
                    let (offset, viewport) = result.unwrap();
                    (
                        offset,
                        viewport,
                        output.platform_output.accesskit_update.unwrap(),
                    )
                };
                let row = |tree: &egui::accesskit::TreeUpdate, name: &str| {
                    let prefix = format!("Play {name},");
                    let bounds = tree
                        .nodes
                        .iter()
                        .find(|(_, node)| {
                            node.role() == egui::accesskit::Role::Button
                                && node.label().is_some_and(|label| label.starts_with(&prefix))
                        })
                        .unwrap_or_else(|| panic!("missing {name}"))
                        .1
                        .bounds()
                        .unwrap();
                    egui::Rect::from_min_max(
                        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                    )
                };
                draw(
                    &mut app,
                    vec![],
                    Some(if upwards { 100_000.0 } else { 0.0 }),
                );
                let (start, viewport, tree) = draw(&mut app, vec![], None);
                let source = row(&tree, if upwards { "Last song" } else { "First song" });
                let pos = egui::pos2(source.left() + 160.0, source.top() + 18.0);
                assert!(viewport.contains(pos));
                draw(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    None,
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(pos + egui::vec2(12.0, 0.0))],
                    None,
                );
                assert!(
                    egui::DragAndDrop::has_payload_of_type::<DragTrack>(&ctx),
                    "the row must start a real drag"
                );
                let edge = egui::pos2(
                    pos.x,
                    if upwards {
                        viewport.top() + 2.0
                    } else {
                        viewport.bottom() - 2.0
                    },
                );
                draw(&mut app, vec![egui::Event::PointerMoved(edge)], None);
                for _ in 0..30 {
                    draw(&mut app, vec![], None);
                }
                let (moved, _, _) = draw(&mut app, vec![], None);
                assert!(
                    if upwards {
                        start - moved > 200.0
                    } else {
                        moved - start > 200.0
                    },
                    "holding a stationary pointer at an edge must scroll"
                );
                draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(viewport.center())],
                    None,
                );
                let (paused, _, _) = draw(&mut app, vec![], None);
                for _ in 0..10 {
                    draw(&mut app, vec![], None);
                }
                let (still, _, _) = draw(&mut app, vec![], None);
                assert_eq!(paused, still, "leaving the edge stops scrolling");
                draw(&mut app, vec![egui::Event::PointerMoved(edge)], None);
                for _ in 0..300 {
                    draw(&mut app, vec![], None);
                }
                let (_, _, tree) = draw(&mut app, vec![], None);
                let target = row(&tree, if upwards { "First song" } else { "Last song" });
                let pos = egui::pos2(
                    pos.x,
                    if upwards {
                        target.top() + 1.0
                    } else {
                        target.bottom() - 1.0
                    },
                );
                draw(&mut app, vec![egui::Event::PointerMoved(pos)], None);
                app.actions.clear();
                draw(
                    &mut app,
                    vec![egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    None,
                );
                assert!(
                    matches!(app.actions.as_slice(), [Action::MoveInPlaylist { playlist_id, from: actual_from, to }] if playlist_id == "pl1" && *actual_from == from as u32 && *to == if upwards { 0 } else { count as u32 })
                );
                for action in std::mem::take(&mut app.actions) {
                    app.apply(action, &ctx);
                }
                let items = &app.playlist_pages["pl1"].items.items;
                assert_eq!(
                    items[if upwards { 0 } else { count - 1 }]
                        .playable()
                        .unwrap()
                        .uri(),
                    dragged_uri
                );
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn dragging_a_library_entry_scrolls_to_offscreen_playlists() {
        use egui::accesskit::Role;
        for compact in [false, true] {
            let (ctx, mut app) = accessible_app(&format!("sidebar-drag-scroll-{compact}"));
            app.settings.sidebar_compact = compact;
            // Keep the last playlist at the bottom, even with saved albums and artists.
            ctx.data_mut(|d| {
                d.insert_temp(
                    egui::Id::unique("sidebar-filter-opt"),
                    Some(crate::settings::LibraryShelf::Playlists),
                )
            });
            app.rootlist.clear();
            app.settings.pinned_contexts.clear();
            let playlists: Vec<_> = (0..60)
                .map(|index| {
                    let mut playlist = playlist(1);
                    playlist.id = format!("target{index}");
                    playlist.uri = format!("spotify:playlist:target{index}");
                    playlist.name = format!("Target {index}");
                    playlist
                })
                .collect();
            app.settings.sidebar_order = playlists
                .iter()
                .map(|playlist| playlist.uri.clone())
                .collect();
            app.library.playlists = Loadable::Loaded(playlists);
            let original = app.settings.sidebar_order.clone();
            accessible_frame(&ctx, &mut app, vec![]);
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            let first = accessible_node(&tree, "Target 0", Role::Button);
            let bounds = tree
                .nodes
                .iter()
                .find(|(id, _)| *id == first)
                .unwrap()
                .1
                .bounds()
                .unwrap();
            let pos = egui::pos2(100.0, ((bounds.y0 + bounds.y1) / 2.0) as f32);
            accessible_frame(
                &ctx,
                &mut app,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(pos + egui::vec2(12.0, 0.0))],
            );
            assert!(egui::DragAndDrop::has_payload_of_type::<DragEntry>(&ctx));
            accessible_frame(
                &ctx,
                &mut app,
                vec![egui::Event::PointerMoved(egui::pos2(
                    112.0,
                    egui::containers::panel::PanelState::load(
                        &ctx,
                        crate::ui::root_panel_id("sidebar"),
                    )
                    .unwrap()
                    .outer_rect
                    .bottom()
                        - 14.0,
                ))],
            );
            for _ in 0..400 {
                accessible_frame(&ctx, &mut app, vec![]);
            }
            let tree = accessible_frame(&ctx, &mut app, vec![]);
            accessible_node(&tree, "Target 59", Role::Button);
            assert_eq!(
                app.settings.sidebar_order, original,
                "scrolling alone must not reorder entries"
            );
            egui::DragAndDrop::clear_payload(&ctx);
            app.backend.shutdown();
        }
    }

    /// Dragging a row within an owned playlist's table moves it through
    /// the same MoveInPlaylist action the menu's move items use: the slot
    /// is Spotify's insert-before, which the handler mirrors locally
    /// before asking the server.
    #[test]
    fn dragging_a_row_within_a_playlist_reorders_it() {
        let (ctx, mut app) = ui_fixture("move-test");
        populate(&mut app);
        app.open(Page::Playlist("pl1".into()));
        for _ in 0..3 {
            frame(&ctx, &mut app);
        }
        let order = |app: &App| -> Vec<String> {
            app.playlist_pages["pl1"]
                .items
                .items
                .iter()
                .filter_map(|item| item.playable().map(|playable| playable.uri().to_string()))
                .collect()
        };
        let original = order(&app);
        let from = 5usize;
        let held = |from: usize, uri: &str| DragTrack {
            title: "Closer".into(),
            image: None,
            items: vec![PlayableItem::from(Track {
                uri: uri.to_string(),
                name: "Closer".into(),
                ..Default::default()
            })],
            from: Some(("pl1".into(), from as u32)),
            source_playlist: Some("pl1".into()),
        };

        // Sweep the held row down the page; above the table nothing
        // bites, and the first slot inside it lands the row above its old
        // place. Where the table begins depends on the loaded fonts, so
        // the sweep does not hardcode it.
        let mut landed = None;
        for step in 0..45 {
            let pos = egui::pos2(700.0, 120.0 + step as f32 * 15.0);
            egui::DragAndDrop::set_payload(&ctx, held(from, &original[from]));
            frame_events(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)]);
            frame_events(
                &ctx,
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            egui::DragAndDrop::clear_payload(&ctx);
            if app.playlist_busy {
                landed = Some(pos);
                break;
            }
        }
        let landed = landed.expect("no sweep position landed inside the table");
        let drop_at = |ctx: &egui::Context, app: &mut App, payload: DragTrack| {
            egui::DragAndDrop::set_payload(ctx, payload);
            frame_events(ctx, app, vec![egui::Event::PointerMoved(landed)]);
            frame_events(
                ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos: landed,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            egui::DragAndDrop::clear_payload(ctx);
        };
        // The handler mirrored the move locally: the dragged row moved
        // up, everything else kept its order.
        let now = order(&app);
        let to = now
            .iter()
            .position(|uri| *uri == original[from])
            .expect("the dragged row vanished");
        assert!(to < from, "the row should have moved up, not to {to}");
        let mut expected = original.clone();
        let moved = expected.remove(from);
        expected.insert(to, moved);
        assert_eq!(now, expected);

        // Dropping the row on the same slot again moves nothing: the slot
        // is insert-before, so a row's own edges are a no-op. A slot sent
        // one row out would move it here.
        app.playlist_busy = false;
        drop_at(&ctx, &mut app, held(to, &expected[to]));
        assert!(!app.playlist_busy, "a row dropped on its own slot moved");
        assert_eq!(order(&app), expected);

        // A sorted view refuses the move: positions on screen no longer
        // match the server's.
        app.table_sorts.insert(
            Page::Playlist("pl1".into()),
            TableSort {
                column: SortColumn::Title,
                ascending: true,
            },
        );
        frame(&ctx, &mut app);
        drop_at(&ctx, &mut app, held(to, &expected[to]));
        assert!(!app.playlist_busy, "a sorted view accepted a move");
        assert_eq!(order(&app), expected);
        app.backend.shutdown();
    }

    #[test]
    fn sorted_playlist_view_keeps_remove_but_not_moves() {
        let (ctx, mut app) = accessible_app("sorted-remove-menu");
        app.backend.set_offline(true);
        let item = PlayableItem::from(track(0));
        let uri = item.uri().to_string();
        let editable = Some(("pl1".to_string(), None));
        let unsorted = RowContext::Context {
            uri: "spotify:playlist:pl1".into(),
            editable_playlist: editable.clone(),
        };
        let sorted = RowContext::View {
            uris: Arc::from([uri.clone()]),
            context_uri: "spotify:playlist:pl1".into(),
            editable_playlist: editable.clone(),
        };
        let paint = |ctx: &egui::Context,
                     app: &mut App,
                     item: &PlayableItem,
                     context: &RowContext,
                     events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::open_menu(ui, |ui| {
                        crate::ui::widgets::item_menu(ui, app, item, Some(context), Some(1))
                    });
                },
            );
            output.textures_delta.clear();
            menu_text(&output)
        };
        // The unsorted menu offers positional moves and removal. A menu's
        // first frame only measures it.
        paint(&ctx, &mut app, &item, &unsorted, vec![]);
        let painted = paint(&ctx, &mut app, &item, &unsorted, vec![]);
        for label in ["Move up", "Move down", "Remove from this playlist"] {
            assert!(
                painted.iter().any(|(text, _)| text == label),
                "unsorted menu is missing {label}"
            );
        }
        // A sorted view keeps the URI-based removal but drops the
        // positional moves: screen positions no longer match the server's.
        let painted = paint(&ctx, &mut app, &item, &sorted, vec![]);
        assert!(
            painted
                .iter()
                .any(|(text, _)| text == "Remove from this playlist"),
            "sorted menu lost its removal"
        );
        for label in ["Move up", "Move down"] {
            assert!(
                !painted.iter().any(|(text, _)| text == label),
                "sorted menu must not offer {label}"
            );
        }
        // Clicking the sorted removal removes that song by URI.
        let remove = painted
            .iter()
            .find(|(text, _)| text == "Remove from this playlist")
            .unwrap()
            .1
            .center();
        app.actions.clear();
        paint(
            &ctx,
            &mut app,
            &item,
            &sorted,
            pointer_click(remove, egui::PointerButton::Primary),
        );
        assert!(
            matches!(app.actions.as_slice(), [Action::RemoveFromPlaylist { playlist_id, uris, .. }] if playlist_id == "pl1" && uris == std::slice::from_ref(&uri))
        );
        // A view without edit rights offers no removal at all.
        let readonly = RowContext::View {
            uris: Arc::from([uri.clone()]),
            context_uri: "spotify:playlist:pl1".into(),
            editable_playlist: None,
        };
        // The click closed the menu: open it again, measured first.
        egui::Popup::open_id(&ctx, egui::Id::unique("spotifast-test-menu"));
        paint(&ctx, &mut app, &item, &readonly, vec![]);
        let painted = paint(&ctx, &mut app, &item, &readonly, vec![]);
        assert!(
            painted.iter().any(|(text, _)| text == "Save to Liked Songs"
                || text == "Remove from Liked Songs"),
            "the read-only menu is drawn"
        );
        assert!(
            !painted
                .iter()
                .any(|(text, _)| text == "Remove from this playlist"),
            "a read-only view must not offer removal"
        );
        // The multi-select menu removes the whole selection by URI too.
        let songs = vec![PlayableItem::from(track(0)), PlayableItem::from(track(1))];
        let frame = |ctx: &egui::Context,
                     app: &mut App,
                     songs: &[PlayableItem],
                     events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(760.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    crate::ui::widgets::open_menu(ui, |ui| {
                        crate::ui::widgets::picked_menu(
                            ui,
                            app,
                            songs,
                            &[],
                            Some(&("pl1".to_string(), None)),
                        );
                    });
                },
            );
            output.textures_delta.clear();
            menu_text(&output)
        };
        frame(&ctx, &mut app, &songs, vec![]);
        let text = frame(&ctx, &mut app, &songs, vec![]);
        let remove = text
            .iter()
            .find(|(text, _)| text == "Remove from this playlist")
            .expect("multi-select menu lost its removal")
            .1
            .center();
        app.actions.clear();
        frame(
            &ctx,
            &mut app,
            &songs,
            pointer_click(remove, egui::PointerButton::Primary),
        );
        let expected: Vec<String> = songs.iter().map(|song| song.uri().to_string()).collect();
        assert!(
            matches!(app.actions.as_slice(), [Action::RemoveFromPlaylist { playlist_id, uris, .. }] if playlist_id == "pl1" && *uris == expected)
        );
        app.backend.shutdown();
    }

    /// The custom order is a setting like any other: it survives the trip
    /// through the settings file, and older files without it stay in the
    /// automatic order.
    #[test]
    fn custom_sidebar_order_round_trips_through_settings() {
        let settings = Settings {
            sidebar_order: vec![
                "spotify:playlist:pl4".to_string(),
                "spotify:playlist:pl0".to_string(),
            ],
            ..Settings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.sidebar_order, settings.sidebar_order);
        let older: Settings = serde_json::from_str("{}").unwrap();
        assert!(older.sidebar_order.is_empty());
    }

    /// Clicking the search icon in the library header reveals and focuses
    /// the sidebar search field.
    #[test]
    fn clicking_search_in_library_shelf_focuses_search_field() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let (ctx, mut app, _) = attached_app("sidebar-search-focus-test", ctx);
        populate(&mut app);

        // Use the button's actual bounds: the header can gain controls
        // without changing which button this pointer test exercises.
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let search = accessible_node(&tree, "Search Your Library", egui::accesskit::Role::Button);
        let bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == search)
            .and_then(|(_, node)| node.bounds())
            .expect("Search Your Library bounds");
        let search_pos = egui::pos2(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );

        // Click on the search button in the Library shelf header.
        frame_events(
            &ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(search_pos),
                egui::Event::PointerButton {
                    pos: search_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: search_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );

        // Advance one frame so the focused widget processes events.
        frame(&ctx, &mut app);

        // Verify the search field is shown and has keyboard focus.
        let search_id = egui::Id::unique("sidebar-search");
        let has_focus = ctx.memory(|m| m.has_focus(search_id));
        assert!(
            has_focus,
            "sidebar-search must have keyboard focus after clicking the search icon"
        );

        app.backend.shutdown();
    }

    /// The badges at the right end of the top bar sit in a right-to-left
    /// layout, which does not wrap and does not clip: anything that does not
    /// fit marches left over the search field. Draw the real bar and check
    /// that it never does.
    #[test]
    fn the_top_bar_badges_never_cover_the_search_field() {
        use crate::updates::{DownloadState, Installation, Kind, Prepared};
        use egui::accesskit::{Action as AccessibleAction, Role};
        // `widgets::search_field` insets its text this far from the pill's
        // right edge, so the pill reaches past the rect the field reports.
        const FIELD_RIGHT_INSET: f32 = 30.0;
        let (ctx, mut app) = accessible_app("topbar-badges");
        app.open(Page::Playlist("pl1".into()));
        for panel in [None, Some("queue"), Some("lyrics")] {
            app.show_queue_panel = panel == Some("queue");
            app.show_lyrics_panel = panel == Some("lyrics");
            for (label, state) in [
                (None, DownloadState::Idle),
                (Some("Update to 9.9.9"), DownloadState::Idle),
                (
                    Some("Downloading update…"),
                    DownloadState::Downloading {
                        received: 1,
                        total: 2,
                    },
                ),
                (
                    Some("Update ready"),
                    DownloadState::Ready(Box::new(Prepared::sample(
                        Installation {
                            executable: "/test/spotifast".into(),
                            kind: Kind::Portable,
                        },
                        "9.9.9",
                    ))),
                ),
            ] {
                app.update_download = state;
                app.update = label.map(|_| crate::updates::Release {
                    version: "9.9.9".into(),
                    url: "https://example.invalid/releases".into(),
                    published_at: None,
                });
                // Keep the original 760-point coverage without a right panel,
                // and the reported 1080-point size with one. Full-height panel
                // placement at 760 points is checked independently below.
                let widths: &[f32] = if panel.is_some() {
                    &[1080.0, 1120.0, 1200.0, 1280.0, 1440.0, 1600.0, 1920.0]
                } else {
                    &[
                        760.0, 800.0, 860.0, 900.0, 1000.0, 1080.0, 1200.0, 1280.0, 1440.0, 1600.0,
                        1920.0,
                    ]
                };
                for &width in widths {
                    let narrowest = width == widths[0];
                    let mut draw = || {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 620.0),
                                )),
                                ..Default::default()
                            },
                            |ui| app.frame_ui(ui),
                        );
                        output.textures_delta.clear();
                        output
                            .platform_output
                            .accesskit_update
                            .expect("screen-reader tree")
                    };
                    // The first frame settles the new window size.
                    draw();
                    let tree = draw();
                    let badge = |label: &str| {
                        tree.nodes
                            .iter()
                            .find(|(_, node)| {
                                node.role() == Role::Button
                                    && node.label().is_some_and(|name| name.starts_with(label))
                            })
                            .and_then(|(_, node)| node.bounds())
                    };
                    let field = ctx
                        .read_response(egui::Id::unique("global-search"))
                        .expect("the search field")
                        .rect
                        .right()
                        + FIELD_RIGHT_INSET;
                    // Collapsed to an icon a badge keeps its label for a screen
                    // reader, so it is found at every width.
                    let device = badge("Playing on").expect("the device badge");
                    let search = ctx
                        .read_response(egui::Id::unique("global-search"))
                        .unwrap();
                    assert!(
                        device.y0 >= f64::from(search.rect.bottom()),
                        "Connect footer overlaps search at {width}"
                    );
                    if let Some(label) = label {
                        let release = badge(label).expect("the update badge").x0 as f32;
                        assert!(
                            release >= field,
                            "the update badge covers {} px of the search field at {width} px",
                            field - release
                        );
                        if narrowest {
                            let button = accessible_node(&tree, label, Role::Button);
                            let mut output = ctx.run_ui(
                                egui::RawInput {
                                    screen_rect: Some(egui::Rect::from_min_size(
                                        egui::Pos2::ZERO,
                                        egui::vec2(width, 620.0),
                                    )),
                                    events: vec![accessible_action(
                                        button,
                                        AccessibleAction::Click,
                                        None,
                                    )],
                                    ..Default::default()
                                },
                                |ui| app.frame_ui(ui),
                            );
                            output.textures_delta.clear();
                            assert!(
                                app.show_update,
                                "the collapsed {label} badge must open the updater"
                            );
                            app.show_update = false;
                        }
                    }
                }
            }
        }
        app.backend.shutdown();
    }
    /// The device popup lists this computer's audio outputs on request,
    /// by name, and writes the chosen one's id to `audio_device`; System
    /// default clears it (#963).
    #[test]
    fn the_device_popup_chooses_this_computers_audio_output() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("audio-outputs");
        app.show_devices = true;
        app.settings.audio_device = None;
        app.output_devices = Loadable::Loaded(demo_outputs()[..2].to_vec());
        let click = |ctx: &egui::Context, app: &mut App, label: &str| {
            let tree = accessible_frame(ctx, app, vec![]);
            let node = accessible_node(&tree, label, Role::Button);
            accessible_frame(
                ctx,
                app,
                vec![accessible_action(node, AccessibleAction::Click, None)],
            );
        };
        let listed = |ctx: &egui::Context, app: &mut App, label: &str| {
            accessible_frame(ctx, app, vec![])
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some(label))
        };
        let voicemeeter = "VoiceMeeter Input (VB-Audio VoiceMeeter VAIO)";
        accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !listed(&ctx, &mut app, voicemeeter),
            "listed only on request"
        );
        click(&ctx, &mut app, "Audio output");
        assert!(listed(&ctx, &mut app, "System default"));
        assert!(
            app.output_devices.get().is_some(),
            "an earlier list stays while it is read again"
        );
        click(&ctx, &mut app, voicemeeter);
        accessible_frame(&ctx, &mut app, vec![]);
        let voicemeeter_id = demo_outputs()[1].id.as_str().to_string();
        assert_eq!(app.settings.audio_device, Some(voicemeeter_id.clone()));
        assert!(listed(&ctx, &mut app, voicemeeter), "shown by its name");
        assert!(!listed(&ctx, &mut app, &voicemeeter_id));
        click(&ctx, &mut app, "System default");
        accessible_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.settings.audio_device, None);
        app.backend.shutdown();
    }

    /// A name an older build saved shows as that device, chosen, and gives
    /// way to its id once playback opened on it; a name no output has, such
    /// as an ALSA one from before PipeWire's host, stays listed as saved.
    #[test]
    fn an_old_saved_output_name_shows_and_becomes_its_id() {
        let (ctx, mut app) = accessible_app("audio-outputs");
        app.show_devices = true;
        app.output_devices = Loadable::Loaded(demo_outputs());
        let speakers = demo_outputs()[0].clone();
        app.settings.audio_device = Some(speakers.name.clone());
        accessible_frame(&ctx, &mut app, vec![]);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let node = accessible_node(&tree, "Audio output", egui::accesskit::Role::Button);
        accessible_frame(
            &ctx,
            &mut app,
            vec![accessible_action(
                node,
                egui::accesskit::Action::Click,
                None,
            )],
        );
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        let rows = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(speakers.name.as_str()))
            .count();
        assert_eq!(
            rows, 1,
            "the saved name is the listed device, not a row of its own"
        );

        // Another choice made meanwhile is kept.
        app.settings.audio_device = Some("other".into());
        app.on_audio_device_found(&speakers.name, speakers.id.as_str().into());
        assert_eq!(app.settings.audio_device.as_deref(), Some("other"));
        app.settings.audio_device = Some(speakers.name.clone());
        app.on_audio_device_found(&speakers.name, speakers.id.as_str().into());
        assert_eq!(
            app.settings.audio_device.as_deref(),
            Some(speakers.id.as_str())
        );

        app.settings.audio_device = Some("PipeWire Sound Server".into());
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("PipeWire Sound Server"))
        );
        app.backend.shutdown();
    }

    /// Clicking a page's header cover shows Spotify's largest artwork, and a
    /// click on it, a click beside it, or Esc closes it (#586). Liked Songs'
    /// drawn cover has nothing to enlarge.
    #[test]
    fn clicking_a_header_cover_enlarges_it_until_any_click_or_escape() {
        use egui::accesskit::{Action as AccessibleAction, Role};
        let (ctx, mut app) = accessible_app("cover-art");
        let open = |ctx: &egui::Context, app: &mut App| {
            let tree = accessible_frame(ctx, app, vec![]);
            let cover = accessible_node(&tree, "Enlarge cover", Role::Button);
            accessible_frame(
                ctx,
                app,
                vec![accessible_action(cover, AccessibleAction::Click, None)],
            );
            let Some(Dialog::CoverArt { url, title, .. }) = &app.dialog else {
                panic!("the cover opens enlarged: {:?}", app.dialog);
            };
            assert!(url.ends_with("/640/640"), "the largest artwork: {url}");
            assert_eq!(title, "Late night focus");
            // The modal's first frame only measures it.
            accessible_frame(ctx, app, vec![]);
            accessible_frame(ctx, app, vec![])
        };
        app.open(Page::Playlist("pl1".into()));
        accessible_frame(&ctx, &mut app, vec![]);
        let centre = egui::pos2(640.0, 400.0);
        for close in [
            pointer_click(centre, egui::PointerButton::Primary),
            pointer_click(egui::pos2(8.0, 8.0), egui::PointerButton::Primary),
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ] {
            let tree = open(&ctx, &mut app);
            accessible_node(&tree, "Late night focus", Role::Image);
            accessible_frame(&ctx, &mut app, close);
            accessible_frame(&ctx, &mut app, vec![]);
            assert!(app.dialog.is_none(), "it closes");
            assert_eq!(app.page(), &Page::Playlist("pl1".into()), "on its page");
        }
        app.open(Page::LikedSongs);
        let tree = accessible_frame(&ctx, &mut app, vec![]);
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Enlarge cover")),
            "Liked Songs has no artwork to enlarge"
        );
        app.backend.shutdown();
    }

    #[test]
    fn saved_toggles_stay_green_while_hovered() {
        // alb0 is saved, its first song is liked, and so is the song in
        // the player bar, so all three save toggles show their on state.
        type Pick = fn(&egui::accesskit::Rect) -> bool;
        let targets: [(&str, &str, Pick); 4] = [
            ("album header", "Remove from Your Library", |_| true),
            ("song row", "Remove from Liked Songs", |b| {
                b.y1 < 700.0 && b.x1 < 980.0
            }),
            ("now playing", "Remove from Liked Songs", |b| {
                b.y1 < 700.0 && b.x0 >= 980.0
            }),
            ("player bar", "Add to playlist", |b| b.y0 > 700.0),
        ];
        for theme in ["dark", "light"] {
            for (place, label, pick) in targets {
                let (ctx, mut app) = accessible_app(&format!("saved-hover-{theme}"));
                app.open(Page::Album("alb0".into()));
                app.settings.theme = if theme == "light" {
                    crate::settings::ThemeChoice::Light
                } else {
                    crate::settings::ThemeChoice::Dark
                };
                app.actions.push(Action::SettingsChanged);
                let mut frame = |events| {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(1280.0, 800.0),
                            )),
                            events,
                            ..Default::default()
                        },
                        |ui| app.frame_ui(ui),
                    );
                    output.textures_delta.clear();
                    output
                };
                frame(vec![]);
                let tree = frame(vec![])
                    .platform_output
                    .accesskit_update
                    .expect("screen-reader tree");
                let bounds = tree
                    .nodes
                    .iter()
                    .filter(|(_, node)| {
                        node.label() == Some(label) && node.role() == egui::accesskit::Role::Button
                    })
                    .filter_map(|(_, node)| node.bounds())
                    .find(pick)
                    .unwrap_or_else(|| panic!("missing {place} {label:?}"));
                let centre = egui::pos2(
                    (bounds.x0 + bounds.x1) as f32 / 2.0,
                    (bounds.y0 + bounds.y1) as f32 / 2.0,
                );
                frame(vec![egui::Event::PointerMoved(centre)]);
                let output = frame(vec![egui::Event::PointerMoved(centre)]);
                // Icons are textured rects tinted by their fill.
                let tints: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::Shape::Rect(rect)
                            if rect.brush.is_some() && rect.rect.contains(centre) =>
                        {
                            Some(rect.fill)
                        }
                        _ => None,
                    })
                    .collect();
                assert!(
                    tints.contains(&app.palette.accent_hover),
                    "a hovered {place} button in {theme} must still look saved: {tints:?}"
                );
                assert!(!tints.contains(&app.palette.text), "{place} in {theme}");
                app.backend.shutdown();
            }
        }
    }

    #[test]
    fn side_panels_keep_their_full_height_beside_the_page_toolbar() {
        for theme in ["dark", "light"] {
            let (ctx, mut app) = accessible_app(&format!("full-height-panels-{theme}"));
            app.open(Page::Playlist("pl1".into()));
            app.settings.theme = if theme == "light" {
                crate::settings::ThemeChoice::Light
            } else {
                crate::settings::ThemeChoice::Dark
            };
            app.actions.push(Action::SettingsChanged);
            for panel in ["queue", "lyrics"] {
                app.show_queue_panel = panel == "queue";
                app.show_lyrics_panel = panel == "lyrics";
                for width in [760.0, 1080.0, 1600.0] {
                    for _ in 0..3 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 800.0),
                                )),
                                ..Default::default()
                            },
                            |ui| app.frame_ui(ui),
                        );
                        output.textures_delta.clear();
                    }
                    let rect = |name: &str| {
                        egui::containers::panel::PanelState::load(
                            &ctx,
                            crate::ui::root_panel_id(name),
                        )
                        .expect("the panel was drawn")
                        .outer_rect
                    };
                    let side = rect(&format!("{panel}-panel"));
                    let library = rect("sidebar");
                    let player = rect("player-bar");
                    assert_eq!(side.top(), library.top(), "{panel} at {width} in {theme}");
                    assert_eq!(
                        side.top(),
                        rect("global-topbar").bottom(),
                        "{panel} must start below the window toolbar"
                    );
                    assert_eq!(side.bottom(), player.top());
                    let search = ctx
                        .read_response(egui::Id::unique("global-search"))
                        .unwrap();
                    assert!(side.top() >= search.rect.bottom());
                }
            }
            app.backend.shutdown();
        }
    }

    /// #644: Go to song radio from a list names the radio after the song
    /// even when the song was never played or seen on a radio, instead of
    /// opening a page titled just "Radio" with no cover.
    #[test]
    fn song_radio_from_liked_songs_is_named_after_the_song() {
        let (ctx, mut app) = accessible_app("liked-song-radio");
        let view = crate::ui::collection::liked;
        let song = app
            .library
            .liked
            .items
            .last()
            .expect("a liked song")
            .track
            .as_ref()
            .clone();
        let seed = song.uri.clone();
        // Only songs that played or came back from a radio are cached.
        app.track_cache.clear();
        view_frame(&ctx, &mut app, vec![], view);
        let text = view_frame(&ctx, &mut app, vec![], view);
        let row = text
            .iter()
            .rev()
            .find(|(text, _)| text == &song.name)
            .unwrap_or_else(|| panic!("{} in Liked Songs", song.name))
            .1
            .center();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(row, egui::PointerButton::Secondary),
            view,
        );
        let text = view_frame(&ctx, &mut app, vec![], view);
        let radio = text
            .iter()
            .find(|(text, _)| text == "Go to song radio")
            .expect("the song's menu")
            .1
            .center();
        app.actions.clear();
        view_frame(
            &ctx,
            &mut app,
            pointer_click(radio, egui::PointerButton::Primary),
            view,
        );
        let actions = std::mem::take(&mut app.actions);
        assert!(
            matches!(actions.as_slice(), [Action::OpenSongRadio { uri, .. }] if uri == &seed),
            "the menu opens the song's radio: {actions:?}"
        );
        assert!(
            app.track_cache.is_empty(),
            "the menu leaves the cache to the action, applied after drawing"
        );
        for action in actions {
            app.apply(action, &ctx);
        }
        assert_eq!(app.page(), &Page::Radio(seed.clone()));
        assert_eq!(
            app.radio_name(&seed),
            Some(format!("{} Radio", song.name)),
            "the radio is named after the song"
        );
        assert_eq!(
            app.radio_pages[&seed].name,
            Some(format!("{} Radio", song.name)),
            "the page keeps the name"
        );
        app.backend.shutdown();
    }

    /// A song already cached from an album's song list, which comes without
    /// the album, takes the row's album for the radio's cover, while what
    /// the cache already knows is kept.
    #[test]
    fn song_radio_takes_the_rows_album_art_for_a_cached_song() {
        let (ctx, mut app) = accessible_app("song-radio-album-art");
        let song = app
            .library
            .liked
            .items
            .last()
            .expect("a liked song")
            .track
            .as_ref()
            .clone();
        assert!(
            song.album.as_ref().is_some_and(|a| !a.images.is_empty()),
            "the demo's liked song has album art"
        );
        let seed = song.uri.clone();
        let id = crate::util::uri_id(&seed).expect("a track id").to_owned();
        let mut cached = song.clone();
        cached.album = None;
        cached.name = "Cached name".into();
        app.track_cache.clear();
        app.track_cache.insert(id.clone(), cached);
        app.apply(
            Action::OpenSongRadio {
                uri: seed.clone(),
                track: Box::new(song.clone()),
            },
            &ctx,
        );
        assert_eq!(app.page(), &Page::Radio(seed.clone()));
        assert_eq!(
            app.radio_images(&seed),
            song.album.as_ref().unwrap().images,
            "the cover comes from the row's album"
        );
        assert_eq!(
            app.track_cache[&id].name, "Cached name",
            "the cached song is kept"
        );
        app.backend.shutdown();
    }

    /// Discography placeholders fill the old grid, including any space
    /// reserved for pagination, without relying on an outer minimum height.
    #[test]
    fn discography_placeholders_fill_the_previous_grid_height() {
        use crate::ui::widgets;

        let (ctx, mut app) = accessible_app("discography-placeholder-height");
        for light in [false, true] {
            ctx.set_theme(if light {
                egui::Theme::Light
            } else {
                egui::Theme::Dark
            });
            for width in [760.0, 1280.0] {
                for count in [1, 8, 20] {
                    for footer in [0.0, 32.0] {
                        let mut loaded_height = 0.0;
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 6000.0),
                                )),
                                ..Default::default()
                            },
                            |ui| {
                                ui.set_width(width - 298.0);
                                loaded_height = ui
                                    .scope(|ui| {
                                        widgets::grid(ui, |ui| {
                                            for index in 0..count {
                                                let album = super::album(index);
                                                widgets::card(
                                                    ui,
                                                    &app,
                                                    None,
                                                    &album.name,
                                                    "2026 • Album",
                                                    widgets::CardCover::square(false),
                                                );
                                            }
                                        });
                                        ui.add_space(footer);
                                    })
                                    .response
                                    .rect
                                    .height();
                            },
                        );
                        output.textures_delta.clear();
                        let palette = app.palette;
                        let locale = app.locale;
                        let mut skeleton_height = 0.0;
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 6000.0),
                                )),
                                ..Default::default()
                            },
                            |ui| {
                                ui.set_width(width - 298.0);
                                skeleton_height = ui
                                    .scope(|ui| {
                                        widgets::grid(ui, |ui| {
                                            widgets::skeleton_cards_filling(
                                                ui,
                                                &palette,
                                                locale,
                                                count,
                                                false,
                                                loaded_height,
                                            );
                                        });
                                    })
                                    .response
                                    .rect
                                    .height();
                            },
                        );
                        output.textures_delta.clear();
                        assert!(
                            (skeleton_height - loaded_height).abs() <= 1.0,
                            "{width}px, light={light}, {count} cards, footer={footer}: \
                             loaded {loaded_height}, skeletons {skeleton_height}"
                        );
                    }
                }
            }
        }
        app.backend.shutdown();
    }

    /// Choosing a discography category for the first time must not move the
    /// page: placeholders replace the old category and reserve its height
    /// until the selected category arrives.
    #[test]
    fn a_discography_category_keeps_the_page_scrolled_while_it_loads() {
        for width in [760.0, 1280.0] {
            for light in [false, true] {
                check_discography_category_scroll(width, light);
            }
        }
    }

    /// Exercises the category change at one window width and theme.
    fn check_discography_category_scroll(width: f32, light: bool) {
        use egui::accesskit::Role;

        let (ctx, mut app) = accessible_app("discography-filter-scroll");
        app.settings.theme = if light {
            crate::settings::ThemeChoice::Light
        } else {
            crate::settings::ThemeChoice::Dark
        };
        app.artist_pages
            .get_mut("art0")
            .unwrap()
            .view
            .expanded_releases = true;
        // More than six placeholders can fill: preserving the old height
        // must work for a long discography too.
        let releases: Vec<_> = (0..20)
            .map(|index| {
                let mut album = super::album(index);
                album.name = format!("Previous release {index}");
                album
            })
            .collect();
        let mut list = PagedList::default();
        list.absorb(0, super::page(releases));
        app.artist_pages
            .get_mut("art0")
            .unwrap()
            .albums
            .insert(DiscographyFilter::All.groups().to_string(), list);
        let page = Page::Artist("art0".into());
        app.open(page.clone());
        let singles = DiscographyFilter::Singles.label(app.locale).into_owned();
        let screen = egui::vec2(width, 900.0);
        let mut time = 0.0;
        let mut draw = |app: &mut App, events: Vec<egui::Event>| {
            time += 1.0 / 60.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| app.frame_ui(ui),
            );
            output.textures_delta.clear();
            let offset = app.page_scroll.offset();
            let tree = output.platform_output.accesskit_update.unwrap();
            (offset, tree)
        };
        for _ in 0..4 {
            draw(&mut app, Vec::new());
        }
        let wheel = |notches: f32| {
            vec![
                egui::Event::PointerMoved(egui::pos2(550.0, 400.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, -notches),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                    source: egui::MouseWheelSource::Unknown,
                },
            ]
        };
        let chip_bounds = |tree: &egui::accesskit::TreeUpdate| {
            tree.nodes
                .iter()
                .find(|(_, node)| {
                    node.role() == Role::Button && node.label() == Some(singles.as_str())
                })
                .and_then(|(_, node)| node.bounds())
        };
        // egui smooths a wheel notch over a few frames, so let the page come
        // to rest after each one before reading the chip's position.
        macro_rules! settle {
            () => {{
                let mut last = f32::NAN;
                let mut still = 0;
                let mut offset = 0.0;
                for _ in 0..120 {
                    offset = draw(&mut app, Vec::new()).0;
                    if (offset - last).abs() < 0.01 {
                        still += 1;
                    } else {
                        still = 0;
                    }
                    last = offset;
                    if still >= 3 {
                        break;
                    }
                }
                offset
            }};
        }
        let mut at = None;
        let mut before = 0.0;
        let mut direction = 1.0;
        for _ in 0..20 {
            let (offset, tree) = draw(&mut app, Vec::new());
            let Some(bounds) = chip_bounds(&tree) else {
                draw(&mut app, wheel(direction));
                settle!();
                continue;
            };
            // AccessKit reports full layout bounds even for chips behind
            // the sticky artist header. Target the first unobscured rows.
            let visible_top = f64::from(crate::theme::top_bar_height()) + 80.0;
            if bounds.y0 >= visible_top && bounds.y1 <= visible_top + 140.0 {
                before = offset;
                at = Some(egui::pos2(
                    ((bounds.x0 + bounds.x1) / 2.0) as f32,
                    ((bounds.y0 + bounds.y1) / 2.0) as f32,
                ));
                break;
            }
            direction = if bounds.y0 < visible_top { -1.0 } else { 1.0 };
            draw(&mut app, wheel(direction));
            settle!();
        }
        let at = at.unwrap_or_else(|| panic!("no visible {singles:?} chip"));
        draw(
            &mut app,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        let after = settle!();
        assert_eq!(
            app.artist_pages["art0"].filter,
            DiscographyFilter::Singles,
            "the click must select the chip"
        );
        assert!(
            (after - before).abs() <= 1.0,
            "selecting {singles:?} moved the page from {before} to {after}"
        );

        let (_, tree) = draw(&mut app, Vec::new());
        let loading = crate::i18n::gettext(app.locale, "Loading…");
        assert!(
            tree.nodes.iter().any(|(_, node)| {
                node.label() == Some(loading.as_ref()) || node.value() == Some(loading.as_ref())
            }),
            "the selected category shows loading placeholders"
        );
        assert!(
            tree.nodes.iter().all(|(_, node)| {
                !node
                    .label()
                    .is_some_and(|label| label.starts_with("Previous release "))
            }),
            "the previous category's cards must disappear while loading"
        );

        // The answer arrives with as many cards as the list it replaces, so
        // taking its place must leave the reader where they were.
        let mut list = PagedList::default();
        list.absorb(
            0,
            super::page(
                (0..20)
                    .map(|index| {
                        let mut album = super::album(index);
                        album.name = format!("Selected single {index}");
                        album.album_type = Some("single".into());
                        album
                    })
                    .collect(),
            ),
        );
        app.artist_pages
            .get_mut("art0")
            .unwrap()
            .albums
            .insert(DiscographyFilter::Singles.groups().to_string(), list);
        let loaded = settle!();
        assert_eq!(
            app.artist_pages["art0"].filter,
            DiscographyFilter::Singles,
            "the loaded category remains selected"
        );
        assert!(
            (loaded - before).abs() <= 1.0,
            "loading {singles:?} moved the page from {before} to {loaded}"
        );
        let (_, tree) = draw(&mut app, Vec::new());
        assert!(
            tree.nodes.iter().any(|(_, node)| {
                node.label()
                    .is_some_and(|label| label.starts_with("Selected single "))
            }),
            "the selected category replaces the placeholders"
        );
        app.backend.shutdown();
    }
}
