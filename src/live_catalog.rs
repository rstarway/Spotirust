//! Opt-in checks of catalog and profile metadata. No player or Connect device is started.
//! Keep credentials, raw responses and account details out of diagnostics.
use super::*;
use crate::{
    api::{ApiClient, ApiSource},
    credentials::{Grant, Slot, Store},
    paths::AppDirs,
};

#[tokio::test]
#[ignore = "requires an installed, signed-in playback session and network access"]
async fn live_catalog() {
    assert_eq!(std::env::var("SPOTIRUST_LIVE_CATALOG").as_deref(), Ok("1"));
    tokio::time::timeout(std::time::Duration::from_secs(75), compare())
        .await
        .expect("catalog check timed out");
}
#[tokio::test]
#[ignore = "requires a signed-in session and permission to read the listener's profile lists"]
async fn live_profile_connections() {
    assert_eq!(
        std::env::var("SPOTIRUST_LIVE_CONNECTIONS").as_deref(),
        Ok("1")
    );
    tokio::time::timeout(std::time::Duration::from_secs(40), async {
        let session = playback_session().await;
        for kind in [ConnectionKind::Followers, ConnectionKind::Following] {
            let rows = profile_connections(&session, &session.username(), kind)
                .await
                .expect("profile list unavailable");
            let mut seen = std::collections::HashSet::new();
            for row in rows {
                assert!(matches!(
                    crate::model::Page::from_uri(&row.uri),
                    Some(crate::model::Page::User(_) | crate::model::Page::Artist(_))
                ));
                assert!(!row.name.is_empty() && seen.insert(row.uri));
            }
        }
        session.shutdown();
    })
    .await
    .expect("profile check timed out");
}

/// Exercise the installed listener's actual data without refreshing a Web
/// grant or printing account identifiers, playlist names or response bodies.
#[tokio::test]
#[ignore = "requires permission to read the installed listener's profile and library"]
async fn live_own_profile() {
    use crate::model::{Library, Loadable};

    let expected = std::env::var("SPOTIRUST_LIVE_PROFILE").unwrap_or_default();
    assert!(matches!(
        expected.as_str(),
        "inspect" | "empty" | "populated" | "preview" | "catalog"
    ));
    tokio::time::timeout(std::time::Duration::from_secs(45), async {
        let session = playback_session().await;
        let owner = session.username();
        if expected == "catalog" {
            session.shutdown();
            let result = check_profile_catalog(&owner).await;
            println!("Profile catalog outcome: {result}");
            assert!(
                matches!(result, "public-cards" | "no-visible-cards" | "more-pages"),
                "an active Web grant is required"
            );
            return;
        }
        let overview = profile_overview(&session, &owner, PUBLIC_SHELF_LIMIT)
            .await
            .expect("profile overview unavailable");
        let outcome = match overview {
            ProfileOverview::Shelf(shelf) => {
                let mut seen = std::collections::HashSet::new();
                for row in &shelf.items {
                    assert!(row.owner.id.as_deref() == Some(owner.as_str()));
                    assert!(row.public == Some(true) && seen.insert(&row.id));
                }
                if !shelf.items.is_empty() {
                    "populated"
                } else if shelf.total == Some(0) {
                    "empty"
                } else {
                    "unconfirmed"
                }
            }
            ProfileOverview::Metadata(_) => {
                // No owner-name requests. Only use fields from the library itself.
                let Ok(pages) = rootlist(&session).await else {
                    panic!("library unavailable")
                };
                let Ok(rows) = library_rows(&pages) else {
                    panic!("library metadata unavailable")
                };
                let owned = |p: &&Playlist| p.owner.id.as_deref() == Some(owner.as_str());
                let no_cards = if rows.iter().filter(owned).any(|p| p.public.is_none()) {
                    "unknown-visibility"
                } else if rows.iter().filter(owned).any(|p| p.public == Some(true)) {
                    "unusable-public-rows"
                } else {
                    "no-known-public-rows"
                };
                let library = Library {
                    playlists: Loadable::Loaded(rows),
                    ..Default::default()
                };
                let cards = crate::ui::collection::library_profile_preview(&library, &owner);
                let mut seen = std::collections::HashSet::new();
                assert!(cards.len() <= 12);
                for card in &cards {
                    assert!(card.owner.id.as_deref() == Some(owner.as_str()));
                    assert!(card.public == Some(true) && seen.insert(&card.id));
                    assert!(card.uri.strip_prefix("spotify:playlist:") == Some(card.id.as_str()));
                }
                if cards.is_empty() {
                    no_cards
                } else {
                    "preview"
                }
            }
        };
        session.shutdown();
        println!("Profile outcome: {outcome}");
        if expected != "inspect" {
            assert_eq!(outcome, expected);
        }
    })
    .await
    .expect("own profile check timed out");
}

/// Check the exact catalog fallback even when the session supplied a shelf.
/// Use a single access token and never refresh the running client's Web grant.
async fn check_profile_catalog(listener: &str) -> &'static str {
    use crate::api::{AccountId, TokenProvider};

    let store = Store::new(AppDirs::installed());
    let mut selected = None;
    for (slot, source) in [
        (Slot::Personal, ApiSource::Personal),
        (Slot::Shared, ApiSource::Shared),
    ] {
        let Ok(data) = store.lease(slot).load().await else {
            panic!("Web grant storage unavailable");
        };
        if let Some(Grant::Web(grant)) = data.grant {
            if grant.needs_refresh() {
                return "requires-renewal";
            }
            selected = Some((source, grant.access_token));
            break;
        }
    }
    let Some((source, token)) = selected else {
        return "missing-grant";
    };
    let client = ApiClient::new(
        crate::http::plain_client(),
        Default::default(),
        10,
        50,
        source,
    );
    client.set_token_provider(Some(TokenProvider::Fixed(token.into())));
    let Ok(user) = client.me().await else {
        panic!("could not verify the Web account");
    };
    assert!(user.id == listener, "session and Web account differ");
    let account = AccountId::new(user.id);
    let mut offset = 0;
    for _ in 0..3 {
        let Ok(page) = client
            .profile_playlists(listener, Some(&account), offset)
            .await
        else {
            panic!("profile catalog unavailable");
        };
        let mut seen = std::collections::HashSet::new();
        for row in &page.items {
            assert!(row.owner.id.as_deref() == Some(listener));
            assert!(row.public == Some(true) && seen.insert(&row.id));
            assert!(row.uri.strip_prefix("spotify:playlist:") == Some(row.id.as_str()));
        }
        if !page.items.is_empty() {
            return "public-cards";
        }
        let Some(next) = page.next_offset() else {
            return "no-visible-cards";
        };
        assert!(next > offset);
        offset = next;
    }
    "more-pages"
}

async fn playback_session() -> Session {
    let store = Store::new(AppDirs::installed());
    let Ok(data) = store.lease(Slot::Playback).load().await else {
        panic!("could not open installed playback session")
    };
    let Some(Grant::Playback(grant)) = data.grant else {
        panic!("playback session unavailable")
    };
    let session = Session::new(librespot_core::SessionConfig::default(), None);
    if session.connect(grant, false).await.is_err() {
        panic!("session connection failed")
    }
    session
}

#[tokio::test]
#[ignore = "requires an installed session and permission to inspect public track metadata"]
async fn live_credits() {
    assert_eq!(std::env::var("SPOTIRUST_LIVE_CREDITS").as_deref(), Ok("1"));
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        let session = playback_session().await;
        for uri in [
            "spotify:track:7o2CTH4ctstm8TNelqjb51",
            "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
        ] {
            let Some(rows) = crate::credits::read(&session, uri).await else {
                panic!("credits unavailable")
            };
            let roles = rows
                .iter()
                .flat_map(|r| &r.roles)
                .collect::<std::collections::BTreeSet<_>>();
            println!(
                "contributors={} roles={} linked={}",
                rows.len(),
                roles.len(),
                rows.iter().filter(|c| c.artist.id.is_some()).count()
            );
            assert!(rows.iter().any(|r| r.artist.id.is_some()));
            assert!(rows.iter().any(|r| r.roles.len() > 1));
            for expected in ["Main Artist", "Guitar", "Composer"] {
                assert!(
                    roles.iter().any(|r| r.as_str() == expected),
                    "missing {expected}"
                );
            }
        }
        session.shutdown();
    })
    .await
    .expect("credit lookup timed out");
}

async fn compare() {
    let session = playback_session().await;
    let client = ApiClient::new(
        crate::http::plain_client(),
        Default::default(),
        10,
        50,
        ApiSource::Personal,
    );
    let mut statuses = std::collections::HashSet::new();
    for id in [
        "4Z8W4fKeB5YxbusRsdQVPb",
        "00FQb4jTyendYWaN8pK0wa",
        "36D5Q9mEMWafac3iuDcpb4",
        "6Xb4ezwoAQC4516kI89nWz",
    ] {
        let uri = format!("spotify:artist:{id}");
        let Ok(login) = session.login5().auth_token().await else {
            panic!("session authorization failed")
        };
        let Ok(token) = session.spclient().client_token().await else {
            panic!("client authorization failed")
        };
        let Ok(body) = client
            .artist_overview(&session.username(), &uri, &login.access_token, &token)
            .await
        else {
            panic!("artist overview unavailable")
        };
        let artist = &body["data"]["artistUnion"];
        let expected = artist
            .pointer("/discography/popularReleasesAlbums/items")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|v| v["uri"].as_str())
            .take(10)
            .collect::<Vec<_>>();
        let badge = artist
            .pointer("/onPlatformReputationTrait/verification/isVerified")
            .and_then(|v| v.as_bool());
        let Ok(meta) = page_metadata(&session, &client, &uri).await else {
            panic!("metadata unavailable")
        };
        let ranks = meta
            .artist_profile
            .ranked_releases
            .iter()
            .map(|r| r.uri.as_str())
            .collect::<Vec<_>>();
        let Ok(fallback) =
            artist_albums(&session, &client, id, "album,single,compilation", 0).await
        else {
            panic!("catalog missing")
        };
        let list = &fallback.page.items;
        println!(
            "artist {id} verification={badge:?} ranked={} fallback={} preview={}",
            ranks.len(),
            list.len(),
            fallback.preview
        );
        println!(
            "header={} counts={} biography={}",
            meta.header_image.is_some(),
            meta.play_counts.len(),
            meta.artist_profile.biography.is_some()
        );
        println!(
            "gallery_photos={} world_rank={} shop_items={}",
            meta.artist_profile.gallery.len(),
            meta.artist_profile.world_rank.is_some(),
            meta.artist_profile.merch.len(),
        );
        println!(
            "cities={} artist_pick={} followers={}",
            meta.artist_profile.top_cities.len(),
            meta.artist_profile.pick.is_some(),
            meta.artist_profile.followers.is_some()
        );
        let profile = &meta.artist_profile;
        println!(
            "featured={} curated={} discovered={}",
            profile.featured.rows.len(),
            profile.curated.rows.len(),
            profile.discovered.rows.len()
        );
        for (section, shelf) in [
            ("/profile/playlistsV2", &profile.curated),
            ("/relatedContent/featuringV2", &profile.featured),
            ("/relatedContent/discoveredOnV2", &profile.discovered),
        ] {
            // Compare totals against the same snapshot. The second overview
            // read for the player can change while the test is running.
            let source = artist.pointer(section).unwrap_or(&serde_json::Value::Null);
            let parsed = artist_playlists(source);
            let expected_total = source["totalCount"]
                .as_u64()
                .filter(|&n| n <= u32::MAX as u64 && n >= parsed.rows.len() as u64);
            assert_eq!(parsed.total.map(u64::from), expected_total);
            // Report the presence of paging hints only. Never log cursors,
            // response bodies or playlist owners.
            let extra_fields = source.as_object().map_or(0, |obj| {
                obj.keys()
                    .filter(|k| !matches!(k.as_str(), "items" | "totalCount" | "__typename"))
                    .count()
            });
            let has_paging = [
                "pageInfo",
                "pagingInfo",
                "next",
                "cursor",
                "nextPageToken",
                "continuation",
            ]
            .iter()
            .any(|&field| !source[field].is_null());
            let rows = source["items"].as_array().into_iter().flatten();
            let available = rows
                .filter_map(|row| {
                    let item = &row["data"];
                    (item["__typename"] == "Playlist").then_some(item["uri"].as_str()?)
                })
                .collect::<std::collections::HashSet<_>>();
            let cards = &shelf.rows;
            let with_owner = cards.iter().filter(|row| row.owner_id.is_some()).count();
            println!(
                "{section} cards={} total={expected_total:?} owner_links={with_owner} paging={has_paging} extra_fields={extra_fields}",
                parsed.rows.len()
            );
            assert!(cards.len() <= MAX_ARTIST_PLAYLISTS);
            if let Some(total) = shelf.total {
                assert!(total as usize >= cards.len());
            }
            assert!(
                cards
                    .iter()
                    .all(|card| available.contains(card.uri.as_str()))
            );
            if !available.is_empty() {
                assert!(!cards.is_empty(), "missing cards in {section}");
            }
            // Sample one card per section without retaining listener details.
            if id == "4Z8W4fKeB5YxbusRsdQVPb"
                && let Some(card) = cards.first()
            {
                let key = card.uri.strip_prefix("spotify:playlist:").unwrap();
                let Ok(header) = playlist(&session, key).await else {
                    panic!("playlist header unavailable for {section}")
                };
                assert!(header.id == key && header.uri == card.uri);
                let owner = header.owner.profile_id().expect("playlist has no owner");
                if let Some(expected) = &card.owner_id {
                    assert!(owner == *expected, "owner mismatch in {section}");
                }
                let result = profile_overview(&session, &owner, PUBLIC_SHELF_LIMIT).await;
                println!(
                    "{section} owner resolved, public shelf available={}",
                    matches!(result, Some(ProfileOverview::Shelf(_)))
                );
            }
        }
        let concerts = &meta.artist_profile.concerts;
        println!("upcoming_concerts={}", concerts.len());
        assert!(
            concerts.len() <= 6
                && concerts
                    .windows(2)
                    .all(|pair| pair[0].start <= pair[1].start)
        );
        if let Some(pick) = &meta.artist_profile.pick {
            let item = &artist["profile"]["pinnedItem"];
            let uri = if pick.playlist {
                "spotify:playlist:"
            } else {
                "spotify:album:"
            };
            assert!(item["uri"].as_str() == Some(format!("{uri}{}", pick.id).as_str()));
        }
        if let Some(value) = badge {
            statuses.insert(value);
        }
        assert_eq!(meta.artist_profile.verified, badge.unwrap_or(false));
        assert_eq!(ranks, expected);
        assert!(!ranks.is_empty() && !list.is_empty());
        assert!(
            list.windows(2)
                .all(|w| w[0].release_date >= w[1].release_date)
        );
        assert_eq!(
            list.len(),
            list.iter()
                .map(|r| &r.id)
                .collect::<std::collections::HashSet<_>>()
                .len()
        );
        let song = artist
            .pointer("/discography/topTracks/items/0/track/uri")
            .and_then(|v| v.as_str())
            .and_then(|v| v.strip_prefix("spotify:track:"))
            .expect("missing top song")
            .to_owned();
        assert!(
            meta.play_counts
                .contains_key(&format!("spotify:track:{song}"))
        );
        if id == "4Z8W4fKeB5YxbusRsdQVPb" {
            assert!(meta.header_image.is_some());
        }
        let expected_badge = badge.expect("verification field missing");
        tokio::task::spawn_blocking(move || {
            crate::app::tests::check_artist_badge_lifecycle(id, &song, expected_badge, meta);
        })
        .await
        .expect("badge lifecycle failed");
        println!("PASS paused track before connection, after metadata and after account reset");
    }
    assert_eq!(
        statuses.len(),
        2,
        "need both verified and unverified artists"
    );
    let first = public_playlists(&session, "spotify")
        .await
        .expect("editorial profile missing");
    let next = public_playlist_prefix(&session, "spotify", 200)
        .await
        .expect("larger public shelf missing");
    let mut profile = crate::model::ProfilePage::default();
    assert!(first.profile.followers.is_some() && first.profile.following.is_some());
    let before = first.items.len();
    profile.playlists.items = first.items;
    profile.append_catalog(Page::whole(next.items));
    let rows = &profile.playlists.items;
    println!(
        "editorial profile {before} -> {} unique public playlists",
        rows.len()
    );
    assert!(rows.len() > before && rows.len() > 100);
    assert!(
        rows.iter()
            .all(|p| p.owner.id.as_deref() == Some("spotify") && p.public == Some(true))
    );
    assert_eq!(
        rows.len(),
        rows.iter()
            .map(|p| &p.id)
            .collect::<std::collections::HashSet<_>>()
            .len()
    );
    for id in ["37i9dQZF1DXcBWIGoYBM5M", "37i9dQZF1DX0XUsuxWHRQd"] {
        let Ok(p) = playlist(&session, id).await else {
            panic!("editorial playlist unavailable")
        };
        let banner = p.banner_image().expect("expected editorial artwork");
        assert_ne!(p.cover_image(300), Some(banner.url.as_str()));
        println!("playlist {id} has a separate desktop banner");
    }
    session.shutdown();
}

#[tokio::test]
#[ignore = "requires an installed, signed-in playback session and network access"]
async fn live_album_editions() {
    assert_eq!(std::env::var("SPOTIRUST_LIVE_CATALOG").as_deref(), Ok("1"));
    let session = playback_session().await;
    let client = ApiClient::new(
        crate::http::plain_client(),
        Default::default(),
        10,
        50,
        ApiSource::Personal,
    );
    for groups in ["album", "album,single,compilation"] {
        let releases = artist_albums(&session, &client, "6Xb4ezwoAQC4516kI89nWz", groups, 0)
            .await
            .expect("Imogen Heap catalog");
        let rows = &releases.page.items;
        assert!(
            rows.windows(2)
                .all(|pair| pair[0].release_date >= pair[1].release_date)
        );
        for (id, year) in [
            ("4NiX4gmqhQFgx8f8f7wMLB", "2025"),
            ("4PW6LxD3niinad33mgPJPX", "2005"),
            ("5DuihGAcuJdwyktx3EmncM", "2005"),
        ] {
            let mut matches = rows.iter().filter(|a| a.id == id);
            let album = matches.next().expect("expected album edition");
            assert!(matches.next().is_none());
            assert_eq!(album.year(), Some(year));
            assert!(!album.images.is_empty());
            println!("{groups} {year} {} {:?}", album.name, album.total_tracks);
        }
    }
    session.shutdown();
}
