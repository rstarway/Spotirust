//! Catalogue reads over the streaming session, shaped as the Web API answers
//! them. The session speaks the protocol Spotify's own clients use, which has
//! no per-app quota, so a playlist someone else owns opens without waiting on
//! the shared app's rate limit.

use std::collections::{BTreeSet, HashMap};

use base64::Engine as _;
use librespot_core::{FileId, Session, SpotifyUri, error::ErrorKind, spotify_id::SpotifyId};
use librespot_metadata::artist::{Artist as SessionArtist, CountryTopTracks};
use librespot_metadata::image::Images;
use librespot_metadata::playlist::attribute::PlaylistAttributes;
use librespot_metadata::playlist::item::PlaylistItem as SessionRow;
use librespot_metadata::{
    Album as SessionAlbum, Episode as SessionEpisode, Playlist as SessionPlaylist,
    Track as SessionTrack,
};
use librespot_protocol::extended_metadata::{
    BatchedEntityRequest, BatchedExtensionResponse, EntityRequest, ExtensionQuery,
};
use librespot_protocol::extension_kind::ExtensionKind;
use librespot_protocol::playlist4_external::{Item, ListItems, MetaItem, SelectedListContent};
use protobuf::{EnumOrUnknown, Message as _};

use crate::api::ApiError;
use crate::api::models::{
    Album, Artist, ArtistRef, Episode, Image, Owner, Page, PlayableItem, Playlist, PlaylistItem,
    Show, Track, TrackCount, UserRef,
};

const IMAGE_HOST: &str = "https://i.scdn.co/image/";

/// Related artist cards from Spotify's session-backed Pathfinder request.
pub async fn related_artists(
    session: &Session,
    web: &crate::api::ApiClient,
    id: &str,
) -> Result<Vec<Artist>, Failure> {
    let login = session.login5().auth_token().await?;
    let client_token = session.spclient().client_token().await?;
    let query = serde_json::json!({
        "operationName": "queryArtistRelated",
        "variables": {"uri": format!("spotify:artist:{id}")},
        "extensions": {"persistedQuery": {
            "version": 1,
            "sha256Hash": "3d031d6cb22a2aa7c8d203d49b49df731f58b1e2799cc38d9876d58771aa66f3"
        }}
    });
    let body = web
        .partner_request(&login.access_token, &client_token, &query)
        .await
        .map_err(|error| Failure::Retry(error.into()))?;
    related_artist_headers(&body)
}

fn related_artist_headers(body: &serde_json::Value) -> Result<Vec<Artist>, Failure> {
    let entries = body
        .pointer("/data/artistUnion/relatedContent/relatedArtists/items")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            Failure::Retry(anyhow::anyhow!("Spotify related artists are unavailable"))
        })?;
    let mut found = Vec::new();
    for data in entries {
        let Some(uri) = data.get("uri").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let Ok(SpotifyUri::Artist { id }) = SpotifyUri::from_uri(uri) else {
            continue;
        };
        let id = id.to_base62();
        let Some(name) = data
            .pointer("/profile/name")
            .and_then(serde_json::Value::as_str)
            .filter(|name| !name.trim().is_empty())
        else {
            continue;
        };
        let images = data
            .pointer("/visuals/avatarImage/sources")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|source| {
                Some(Image {
                    url: source.get("url")?.as_str()?.to_string(),
                    width: source
                        .get("width")
                        .and_then(serde_json::Value::as_u64)
                        .and_then(|size| u32::try_from(size).ok()),
                    height: source
                        .get("height")
                        .and_then(serde_json::Value::as_u64)
                        .and_then(|size| u32::try_from(size).ok()),
                })
            })
            .collect();
        found.push(Artist {
            id,
            uri: uri.to_string(),
            name: name.to_string(),
            images,
            ..Default::default()
        });
    }
    if !entries.is_empty() && found.is_empty() {
        return Err(Failure::Retry(anyhow::anyhow!(
            "Spotify related artist cards could not be decoded"
        )));
    }
    Ok(found)
}

/// Artist discography (albums, singles/EPs, compilations) read from Pathfinder
/// `queryArtistOverview`, avoiding Web API Development Mode quota limits.
pub async fn artist_albums(
    session: &Session,
    web: &crate::api::ApiClient,
    id: &str,
    groups: &str,
    offset: u32,
) -> Result<ArtistReleases, Failure> {
    if offset > 0 {
        return Err(Failure::Retry(anyhow::anyhow!(
            "artist overview has no cursor"
        )));
    }
    let uri = format!("spotify:artist:{id}");
    let login = session
        .login5()
        .auth_token()
        .await
        .map_err(|e| Failure::Retry(e.into()))?;
    let client_token = session
        .spclient()
        .client_token()
        .await
        .map_err(|e| Failure::Retry(e.into()))?;
    let body = web
        .artist_overview(
            &session.username(),
            &uri,
            &login.access_token,
            &client_token,
        )
        .await
        .map_err(|e| Failure::Retry(e.into()))?;

    let mut releases = parse_artist_releases(&body, id, groups)?;
    // The overview can report a complete group count while exposing only one
    // edition per group. A missing or slow secondary lookup must not discard it.
    if !releases.page.items.is_empty() && groups != "appears_on" {
        let extra = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            other_editions(session, id, &releases.page.items),
        )
        .await;
        if let Ok(Ok(extra)) = extra
            && !extra.is_empty()
        {
            let mut rows = releases.page.items;
            rows.extend(extra);
            rows.sort_by(|a, b| b.release_date.cmp(&a.release_date));
            releases.page = Page::whole(rows);
        }
    }
    Ok(releases)
}

const MAX_EXTRA_EDITIONS: usize = 40;

async fn other_editions(
    session: &Session,
    id: &str,
    rows: &[Album],
) -> Result<Vec<Album>, Failure> {
    use librespot_metadata::Metadata as _;
    let uri = SpotifyUri::Artist {
        id: SpotifyId::from_base62(id)?,
    };
    let artist = SessionArtist::get(session, &uri).await?;
    if artist.id != uri {
        return Ok(Vec::new());
    }
    let wanted = edition_ids(
        rows,
        [
            ("album", &artist.albums),
            ("single", &artist.singles),
            ("compilation", &artist.compilations),
        ],
    );
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let request = album_request(wanted.keys().cloned());
    let response = session.spclient().get_extended_metadata(request).await?;
    Ok(edition_cards(id, wanted, response))
}

/// Only expand a group anchored by a release in this artist's selected
/// category. Group order is market dependent, so never assume the first
/// member is the one the overview already supplied.
fn edition_ids<'a>(
    rows: &[Album],
    groups: impl IntoIterator<Item = (&'static str, &'a librespot_metadata::artist::AlbumGroups)>,
) -> std::collections::BTreeMap<String, &'static str> {
    let known: HashMap<_, _> = rows
        .iter()
        .map(|a| (a.uri.as_str(), a.album_group.as_deref()))
        .collect();
    let mut wanted = std::collections::BTreeMap::new();
    for (kind, groups) in groups {
        for group in groups.iter().filter(|group| group.len() > 1) {
            if !group
                .iter()
                .any(|u| known.get(u.to_uri().as_str()) == Some(&Some(kind)))
            {
                continue;
            }
            for uri in group.iter().map(SpotifyUri::to_uri) {
                if !known.contains_key(uri.as_str()) {
                    wanted.insert(uri, kind);
                    if wanted.len() == MAX_EXTRA_EDITIONS {
                        return wanted;
                    }
                }
            }
        }
    }
    wanted
}

fn edition_cards(
    artist_id: &str,
    mut wanted: std::collections::BTreeMap<String, &'static str>,
    response: BatchedExtensionResponse,
) -> Vec<Album> {
    let mut cards = Vec::new();
    for array in response.extended_metadata {
        if array.extension_kind.enum_value() != Ok(ExtensionKind::ALBUM_V4)
            || !matches!(array.header.provider_error_status, 0 | 200)
        {
            continue;
        }
        for data in array.extension_data {
            if !matches!(data.header.status_code, 0 | 200) || !wanted.contains_key(&data.entity_uri)
            {
                continue;
            }
            let Some(message) = data.extension_data.as_ref().and_then(|bytes| {
                librespot_protocol::metadata::Album::parse_from_bytes(&bytes.value).ok()
            }) else {
                continue;
            };
            if message.name().trim().is_empty()
                || !message.restriction.is_empty()
                || message.date.year() <= 0
            {
                continue;
            }
            let Ok(details) = SessionAlbum::try_from(&message) else {
                continue;
            };
            if details.id.to_uri() != data.entity_uri
                || !details.artists.iter().any(|a| a.id.to_id() == artist_id)
            {
                continue;
            }
            let count = details.tracks().count();
            let mut card = album(details);
            let Some(kind) = wanted.remove(&card.uri) else {
                continue;
            };
            card.album_group = Some(kind.into());
            card.album_type = Some(
                if message.type_() == librespot_protocol::metadata::album::Type::EP {
                    "ep"
                } else {
                    kind
                }
                .into(),
            );
            let date = &message.date;
            card.release_date = Some(if date.month() > 0 && date.day() > 0 {
                format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
            } else {
                date.year().to_string()
            });
            card.total_tracks = u32::try_from(count).ok().filter(|n| *n > 0);
            cards.push(card);
        }
    }
    cards
}

#[derive(Debug)]
pub struct ArtistReleases {
    pub page: Page<Album>,
    pub preview: bool,
}

fn overview_album(
    rel: &serde_json::Value,
    id: &str,
    artist_name: &str,
    group_name: &str,
) -> Option<Album> {
    let rel_uri = rel.get("uri")?.as_str()?;
    let rel_id = rel_uri
        .strip_prefix("spotify:album:")
        .filter(|v| crate::link::is_id(v))?;
    let name = rel.get("name")?.as_str().filter(|v| !v.trim().is_empty())?;
    let album_type = rel
        .get("type")
        .and_then(serde_json::Value::as_str)
        .map(|t| t.to_ascii_lowercase())
        .unwrap_or_else(|| group_name.to_string());
    let release_date = rel
        .pointer("/date/isoString")
        .and_then(serde_json::Value::as_str)
        .map(|s| s.split('T').next().unwrap_or(s).to_string())
        .or_else(|| {
            rel.pointer("/date/year")
                .and_then(serde_json::Value::as_u64)
                .map(|y| y.to_string())
        });
    let images: Vec<Image> = rel
        .pointer("/coverArt/sources")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|src| {
            Some(Image {
                url: src.get("url")?.as_str()?.to_string(),
                width: src
                    .get("width")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok()),
                height: src
                    .get("height")
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok()),
            })
        })
        .collect();
    let total_tracks = rel
        .pointer("/tracks/totalCount")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0);
    Some(Album {
        id: rel_id.to_string(),
        uri: rel_uri.to_string(),
        name: name.to_string(),
        album_type: (!album_type.is_empty()).then_some(album_type),
        album_group: (!group_name.is_empty()).then(|| group_name.to_string()),
        release_date,
        total_tracks: Some(total_tracks),
        artists: vec![ArtistRef {
            id: Some(id.to_string()),
            uri: Some(format!("spotify:artist:{id}")),
            name: artist_name.to_owned(),
        }],
        images,
        ..Default::default()
    })
}

/// Keep Spotify's order. Date-sorted catalog pages are a separate view.
fn ranked_releases(artist: &serde_json::Value, id: &str) -> std::sync::Arc<[Album]> {
    let name = artist
        .pointer("/profile/name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    artist
        .pointer("/discography/popularReleasesAlbums/items")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|release| {
            let kind = release
                .get("type")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let group = if kind.eq_ignore_ascii_case("ep") {
                "single"
            } else {
                ""
            };
            let album = overview_album(release, id, name, group)?;
            seen.insert(album.id.clone()).then_some(album)
        })
        .take(10)
        .collect()
}

fn parse_artist_releases(
    body: &serde_json::Value,
    id: &str,
    groups: &str,
) -> Result<ArtistReleases, Failure> {
    let artist_name = body
        .pointer("/data/artistUnion/profile/name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let mut preview = false;
    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for group_name in groups.split(',') {
        let path = match group_name {
            "album" => "/data/artistUnion/discography/albums",
            "single" => "/data/artistUnion/discography/singles",
            "compilation" => "/data/artistUnion/discography/compilations",
            "appears_on" => "/data/artistUnion/relatedContent/appearsOn",
            _ => continue,
        };
        let section = body.pointer(path);
        let entries = section
            .and_then(|v| v.get("items"))
            .and_then(serde_json::Value::as_array)
            .map(Vec::as_slice);
        let total = section
            .and_then(|v| v.get("totalCount"))
            .and_then(serde_json::Value::as_u64);
        preview |=
            entries.is_none() || total.is_none_or(|n| n > entries.unwrap_or_default().len() as u64);
        let entries = entries.unwrap_or_default();
        let latest = body
            .pointer("/data/artistUnion/discography/latest")
            .filter(|release| {
                release
                    .get("type")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|kind| {
                        kind.eq_ignore_ascii_case(group_name)
                            || (group_name == "single" && kind.eq_ignore_ascii_case("EP"))
                    })
            });
        for entry in entries.iter().chain(latest) {
            let releases = entry
                .pointer("/releases/items")
                .and_then(serde_json::Value::as_array);
            let releases = releases.map_or(std::slice::from_ref(entry), Vec::as_slice);
            preview |= releases.is_empty();
            for rel in releases {
                let Some(album) = overview_album(rel, id, artist_name, group_name) else {
                    preview = true;
                    continue;
                };
                if seen.insert(album.id.clone()) {
                    items.push(album);
                }
            }
        }
    }
    if preview && items.is_empty() {
        return Err(Failure::Retry(anyhow::anyhow!("missing artist releases")));
    }
    items.sort_by(|a, b| b.release_date.cmp(&a.release_date));
    Ok(ArtistReleases {
        page: Page::whole(items),
        preview,
    })
}

/// Popular tracks in the playback account's market, retaining Spotify's ranking.
pub async fn artist_top_tracks(session: &Session, id: &str) -> Result<Vec<Track>, Failure> {
    use librespot_metadata::Metadata as _;
    let uri = SpotifyUri::Artist {
        id: SpotifyId::from_base62(id)?,
    };
    let artist = SessionArtist::get(session, &uri).await?;
    let uris = artist_top_track_uris(&artist.top_tracks, &session.country()).ok_or_else(|| {
        Failure::Retry(anyhow::anyhow!(
            "artist metadata has no popular tracks for this market"
        ))
    })?;
    let found = metadata(session, uris.iter()).await?;
    resolved_artist_top_tracks(&uris, &found)
}

/// Keep a genuinely empty ranking, but retry another source if no ranked song resolved.
fn resolved_artist_top_tracks(
    uris: &[SpotifyUri],
    found: &HashMap<String, PlayableItem>,
) -> Result<Vec<Track>, Failure> {
    let tracks: Vec<Track> = uris
        .iter()
        .map(SpotifyUri::to_uri)
        .filter_map(|uri| match found.get(&uri) {
            Some(PlayableItem::Track(track)) => Some(track.as_ref().clone()),
            _ => None,
        })
        .collect();
    if tracks.is_empty() && !uris.is_empty() {
        return Err(Failure::Retry(anyhow::anyhow!(
            "no popular track details were available from the session"
        )));
    }
    Ok(tracks)
}

/// Select the account's market or the worldwide ranking, retaining its first ten URIs.
fn artist_top_track_uris(top_tracks: &CountryTopTracks, country: &str) -> Option<Vec<SpotifyUri>> {
    top_tracks
        .iter()
        .find(|top| top.country == country)
        .or_else(|| top_tracks.iter().find(|top| top.country == "ZZ"))
        .map(|top| top.tracks.iter().take(10).cloned().collect())
}

/// Why the session could not answer a read.
#[derive(Debug)]
pub enum Failure {
    /// Spotify's answer is final and the Web API would give the same, so
    /// show it rather than spend the shared quota asking again.
    Definitive(ApiError),
    /// The session could not be reached or understood; the Web API may do
    /// better.
    Retry(anyhow::Error),
}

/// Any error the session raises is a retry, unless the playlist read
/// itself was refused, which `refused` tells apart.
impl From<librespot_core::Error> for Failure {
    fn from(error: librespot_core::Error) -> Self {
        Self::Retry(error.into())
    }
}

/// How the playlist read failed: Spotify not having the playlist, or not
/// letting this account see it, is final and what the Web API would say
/// too. Only the playlist's own endpoint speaks for the playlist; any
/// other call's refusal is its own.
fn refused(error: librespot_core::Error) -> Failure {
    match error.kind {
        ErrorKind::NotFound => Failure::Definitive(ApiError::Status {
            status: 404,
            message: "Not Found".into(),
        }),
        ErrorKind::PermissionDenied => Failure::Definitive(ApiError::Status {
            status: 403,
            message: "Forbidden".into(),
        }),
        _ => error.into(),
    }
}

/// A future album's own mapping and ordered preview rows, through the same
/// playback session. An unknown row remains a non-playable placeholder.
pub async fn prerelease(
    session: &Session,
    web: &crate::api::ApiClient,
    uri: &str,
) -> anyhow::Result<crate::prerelease::Prerelease> {
    anyhow::ensure!(
        crate::link::parse(uri).as_deref() == Some(uri) && uri.starts_with("spotify:prerelease:"),
        "invalid prerelease URI"
    );
    let mut request = BatchedEntityRequest::new();
    request.entity_request.push(EntityRequest {
        entity_uri: uri.into(),
        query: vec![ExtensionQuery {
            extension_kind: EnumOrUnknown::new(ExtensionKind::PRERELEASE),
            ..Default::default()
        }],
        ..Default::default()
    });
    let response = session.spclient().get_extended_metadata(request).await?;
    let mut page = None;
    for array in &response.extended_metadata {
        if array.extension_kind.enum_value() != Ok(ExtensionKind::PRERELEASE) {
            continue;
        }
        anyhow::ensure!(
            matches!(array.header.provider_error_status, 0 | 200),
            "Spotify could not resolve this prerelease"
        );
        for data in &array.extension_data {
            if data.entity_uri != uri {
                continue;
            }
            anyhow::ensure!(
                matches!(data.header.status_code, 0 | 200),
                "Spotify prerelease answered {}",
                data.header.status_code
            );
            let bytes = &data
                .extension_data
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("empty prerelease response"))?
                .value;
            page = Some(crate::prerelease::Prerelease::decode(bytes, uri)?);
        }
    }
    let mut page = page.ok_or_else(|| anyhow::anyhow!("Spotify did not return this prerelease"))?;
    let login = session.login5().auth_token().await?;
    let client_token = session.spclient().client_token().await?;
    let mut offset = 0;
    loop {
        let query = serde_json::json!({
            "operationName":"getAlbum",
            "variables":{"uri":page.album.uri,"locale":"","offset":offset,"limit":50},
            "extensions":{"persistedQuery":{"version":1,"sha256Hash":GET_ALBUM_HASH}}
        });
        let body = web
            .partner_request(&login.access_token, &client_token, &query)
            .await?;
        let (rows, total) = page.album_preview(&body)?;
        anyhow::ensure!(
            offset == 0 || page.album.total_tracks == Some(total),
            "Spotify changed this track list while loading"
        );
        page.album.total_tracks = Some(total);
        offset += rows.len();
        page.tracks.extend(rows);
        if offset >= total as usize {
            break;
        }
        anyhow::ensure!(
            offset > 0 && offset <= 1000,
            "Spotify returned an incomplete track list"
        );
    }
    match prerelease_saved(session, &page.album.uri).await {
        Ok(saved) => page.saved = Some(saved),
        Err(_) => {
            page.save_error =
                Some("Could not check pre-save state. Open the link again to retry.".into())
        }
    }
    Ok(page)
}

/// The collection set where Spotify's apps keep the songs hidden in a
/// playlist ("Hide in this playlist"), one item per song and playlist.
const HIDDEN_SONGS: &str = "playcontextbans";

/// Every song the account hid in a playlist, as (playlist URI, song URI).
pub async fn hidden_songs(session: &Session) -> anyhow::Result<Vec<(String, String)>> {
    let mut hidden = Vec::new();
    let mut token = String::new();
    // Spotify pages the set; a page that repeats its token would loop.
    for _ in 0..20 {
        let page = session
            .spclient()
            .get_collection_page(HIDDEN_SONGS, &token, 500)
            .await?;
        hidden.extend(hidden_pairs(&page.items));
        if page.next_page_token.is_empty() || page.next_page_token == token {
            return Ok(hidden);
        }
        token = page.next_page_token;
    }
    anyhow::bail!("Spotify kept paging the hidden songs")
}

fn hidden_pairs(
    items: &[librespot_protocol::collection2v2::CollectionItem],
) -> impl Iterator<Item = (String, String)> + '_ {
    items
        .iter()
        .filter(|item| !item.is_removed)
        .filter_map(|item| {
            let context = item.context_uri.as_deref()?;
            (!context.is_empty() && !item.uri.is_empty())
                .then(|| (context.to_owned(), item.uri.clone()))
        })
}

/// Hides a song in a playlist, or shows it again, as Spotify's apps do: one
/// item of the hidden-songs set, written only when the user asks.
pub async fn set_hidden(
    session: &Session,
    playlist_uri: &str,
    track_uri: &str,
    hidden: bool,
    now: i64,
) -> anyhow::Result<()> {
    session
        .spclient()
        .write_collection(
            HIDDEN_SONGS,
            vec![hidden_item(playlist_uri, track_uri, hidden, now)],
        )
        .await?;
    Ok(())
}

fn hidden_item(
    playlist_uri: &str,
    track_uri: &str,
    hidden: bool,
    now: i64,
) -> librespot_protocol::collection2v2::CollectionItem {
    use librespot_protocol::collection2v2::{
        CollectionItem, ItemData, ItemProvider, PlayContextBansItemData, item_data,
    };
    CollectionItem {
        uri: track_uri.to_owned(),
        added_at: if hidden { now } else { 0 },
        is_removed: !hidden,
        context_uri: Some(playlist_uri.to_owned()),
        item_data: protobuf::MessageField::some(ItemData {
            data: Some(item_data::Data::PlayContextBansItemData(
                PlayContextBansItemData {
                    item_provider: ItemProvider::PROVIDER_CONTEXT.into(),
                    ..Default::default()
                },
            )),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn collection_headers() -> reqwest::header::HeaderMap {
    let mut headers = reqwest::header::HeaderMap::new();
    let value =
        reqwest::header::HeaderValue::from_static("application/vnd.collection-v2.spotify.proto");
    headers.insert(reqwest::header::CONTENT_TYPE, value.clone());
    headers.insert(reqwest::header::ACCEPT, value);
    headers
}

/// Spotify's persisted Pathfinder query for an album page.
const GET_ALBUM_HASH: &str = "b9bfabef66ed756e5e13f68a942deb60bd4125ec1f1be8cc42769dc0259b4b10";
/// Songs per album page, as Spotify's own album view asks for them.
const PLAY_COUNT_PAGE: usize = 50;
/// No album runs longer; a page that never ends stops here.
const MAX_PLAY_COUNT_ROWS: usize = 1000;

/// Optional details from the same overview as the listener count.
#[derive(Clone, Debug, Default)]
pub struct ArtistProfile {
    pub verified: bool,
    pub biography: Option<String>,
    pub gallery: std::sync::Arc<[String]>,
    pub featured: ArtistPlaylistShelf,
    pub curated: ArtistPlaylistShelf,
    pub discovered: ArtistPlaylistShelf,
    pub world_rank: Option<u32>,
    pub followers: Option<u64>,
    pub pick: Option<std::sync::Arc<ArtistPick>>,
    pub top_cities: std::sync::Arc<[ListenerCity]>,
    pub concerts: std::sync::Arc<[Concert]>,
    pub merch: std::sync::Arc<[ArtistProduct]>,
    pub ranked_releases: std::sync::Arc<[Album]>,
}

impl ArtistProfile {
    pub(crate) fn remember_playlist_owner(&mut self, uri: &str, owner: &str) {
        for shelf in [&mut self.featured, &mut self.curated, &mut self.discovered] {
            if let Some(index) = shelf.rows.iter().position(|row| row.uri == uri) {
                std::sync::Arc::make_mut(&mut shelf.rows)[index].owner_id = Some(owner.to_owned());
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Concert {
    pub id: String,
    pub start: jiff::Timestamp,
    pub date: jiff::civil::Date,
    pub city: String,
    pub venue: String,
}

fn concert(row: &serde_json::Value) -> Option<Concert> {
    let entry = &row["data"];
    if entry["__typename"].as_str()? != "ConcertV2" {
        return None;
    }
    let id = entry["uri"].as_str()?.strip_prefix("spotify:concert:")?;
    if !crate::link::is_id(id) {
        return None;
    }
    let start = entry["startDateIsoString"].as_str()?;
    // Preserve the advertised date across time zones. Compare instants
    // separately so an event disappears as soon as its start passes.
    Some(Concert {
        id: id.into(),
        start: start.parse().ok()?,
        date: start.get(..10)?.parse().ok()?,
        city: artist_label(&entry["location"]["city"], 256)?,
        venue: artist_label(&entry["location"]["name"], 512)?,
    })
}

fn upcoming_concerts(
    artist: &serde_json::Value,
    now: jiff::Timestamp,
) -> std::sync::Arc<[Concert]> {
    let Some(items) = artist["goods"]["concerts"]["items"].as_array() else {
        return Default::default();
    };
    let mut concerts: Vec<_> = items
        .iter()
        .take(32)
        .filter_map(concert)
        .filter(|event| event.start > now)
        .collect();
    concerts.sort_by_key(|event| event.start);
    let mut seen = std::collections::HashSet::new();
    concerts.retain(|event| seen.insert(event.id.clone()));
    concerts.truncate(6);
    concerts.into()
}

#[derive(Clone, Debug)]
pub struct ArtistPick {
    pub id: String,
    pub playlist: bool,
    pub title: String,
    pub image: Option<String>,
    pub comment: Option<String>,
}

fn artist_pick(artist: &serde_json::Value) -> Option<std::sync::Arc<ArtistPick>> {
    let pick = &artist["profile"]["pinnedItem"];
    let item = &pick["itemV2"]["data"];
    let uri = pick["uri"].as_str()?;
    if item["uri"].as_str()? != uri {
        return None;
    }
    let (playlist, id) = match item["__typename"].as_str()? {
        "Album" => (false, uri.strip_prefix("spotify:album:")?),
        "Playlist" => (true, uri.strip_prefix("spotify:playlist:")?),
        _ => return None,
    };
    if !crate::link::is_id(id) {
        return None;
    }
    Some(std::sync::Arc::new(ArtistPick {
        id: id.into(),
        playlist,
        title: artist_label(&item["name"], 1024)?,
        image: profile_art(&item["coverArt"], 160)
            .or_else(|| profile_art(&pick["thumbnailImage"], 160)),
        comment: artist_label(&pick["comment"], 512),
    }))
}

#[derive(Clone, Debug)]
pub struct ListenerCity {
    pub name: String,
    pub listeners: u64,
}

fn listener_cities(artist: &serde_json::Value) -> std::sync::Arc<[ListenerCity]> {
    let Some(rows) = artist["stats"]["topCities"]["items"].as_array() else {
        return Default::default();
    };
    let mut cities = Vec::new();
    for row in rows.iter().take(20) {
        let Some(listeners) = pathfinder_count(&row["numberOfListeners"]).filter(|&n| n > 0) else {
            continue;
        };
        let Some(city) = row["city"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 160 && !s.chars().any(char::is_control))
        else {
            continue;
        };
        let name = match row["country"].as_str().map(str::trim) {
            Some(country)
                if country.len() == 2 && country.bytes().all(|b| b.is_ascii_alphabetic()) =>
            {
                format!("{city}, {}", country.to_ascii_uppercase())
            }
            _ => city.to_owned(),
        };
        if !cities.iter().any(|entry: &ListenerCity| entry.name == name) {
            cities.push(ListenerCity { name, listeners });
        }
        if cities.len() == 5 {
            break;
        }
    }
    cities.into()
}

#[derive(Clone, Debug)]
pub struct ArtistProduct {
    pub name: String,
    pub price: Option<String>,
    pub image: Option<String>,
    pub url: String,
}

fn spotify_https(value: &serde_json::Value, hosts: &[&str]) -> Option<String> {
    let raw = value.as_str()?.trim();
    if raw.len() > 4096 || raw.chars().any(char::is_control) {
        return None;
    }
    let url = reqwest::Url::parse(raw).ok()?;
    (url.scheme() == "https"
        && hosts.contains(&url.host_str()?)
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() != "/")
        .then(|| url.to_string())
}

/// Prefer the smallest adequate rendition, or the largest one below target.
fn profile_art(image: &serde_json::Value, target: u64) -> Option<String> {
    image["sources"]
        .as_array()?
        .iter()
        .take(16)
        .filter_map(|source| {
            let url = spotify_https(
                &source["url"],
                &["i.scdn.co", "image-cdn-ak.spotifycdn.com"],
            )?;
            let width = source["width"].as_u64().unwrap_or_default();
            Some(((width < target, width.abs_diff(target)), url))
        })
        .min_by_key(|(key, _)| *key)
        .map(|(_, url)| url)
}

fn artist_label(value: &serde_json::Value, limit: usize) -> Option<String> {
    let raw = value.as_str()?.trim();
    if raw.len() > limit {
        return None;
    }
    let text = crate::util::strip_html(raw)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (!text.is_empty()).then_some(text)
}

fn artist_products(artist: &serde_json::Value) -> std::sync::Arc<[ArtistProduct]> {
    let mut products = Vec::new();
    if let Some(items) = artist
        .pointer("/goods/merch/items")
        .and_then(|v| v.as_array())
    {
        for item in items.iter().take(12) {
            let Some(url) = spotify_https(&item["url"], &["shop.spotify.com"]) else {
                continue;
            };
            let Some(name) = artist_label(&item["description"], 1024) else {
                continue;
            };
            if products
                .iter()
                .any(|product: &ArtistProduct| product.url == url)
            {
                continue;
            }
            products.push(ArtistProduct {
                name,
                price: artist_label(&item["price"], 96),
                image: profile_art(&item["image"], 96),
                url,
            });
            if products.len() == 3 {
                break;
            }
        }
    }
    products.into()
}

/// Overview rows have no reliable owner ID or edit permissions. Keep only
/// the display fields and the validated navigation target.
#[derive(Clone, Debug)]
pub struct ArtistPlaylist {
    pub uri: String,
    /// Only a validated Spotify user URI identifies the curator. A display name
    /// or description is not sufficient to open a profile.
    pub owner_id: Option<String>,
    pub name: String,
    pub subtitle: String,
    pub cover: Option<String>,
}

/// Bound each overview section independently. Unavailable entries and
/// duplicates do not consume display slots.
pub(crate) const MAX_ARTIST_PLAYLISTS: usize = 100;

#[derive(Clone, Debug, Default)]
pub struct ArtistPlaylistShelf {
    pub rows: std::sync::Arc<[ArtistPlaylist]>,
    pub total: Option<u32>,
}

fn artist_playlists(section: &serde_json::Value) -> ArtistPlaylistShelf {
    let Some(rows) = section["items"].as_array() else {
        return Default::default();
    };
    let mut seen = std::collections::HashSet::new();
    let cards: std::sync::Arc<[_]> = rows
        .iter()
        .take(MAX_ARTIST_PLAYLISTS * 2)
        .filter_map(|row| {
            let item = &row["data"];
            if item["__typename"] != "Playlist" {
                return None;
            }
            let uri = item["uri"].as_str()?;
            let id = uri.strip_prefix("spotify:playlist:")?;
            if !crate::link::is_id(id) || item.get("id").is_some_and(|v| v.as_str() != Some(id)) {
                return None;
            }
            let name = artist_label(&item["name"], 512)?;
            if !seen.insert(uri) {
                return None;
            }
            let owner = &item["ownerV2"]["data"];
            let owner_id = owner["uri"]
                .as_str()
                .and_then(crate::link::profile_id)
                .map(|id| id.into_owned());
            let subtitle = artist_label(&owner["name"], 256)
                .or_else(|| artist_label(&item["description"], 1024))
                .unwrap_or_default();
            let cover = item["images"]["items"].as_array().and_then(|images| {
                images
                    .iter()
                    .take(4)
                    .find_map(|image| profile_art(image, 320))
            });
            Some(ArtistPlaylist {
                uri: uri.into(),
                owner_id,
                name,
                subtitle,
                cover,
            })
        })
        .take(MAX_ARTIST_PLAYLISTS)
        .collect();
    let total = section["totalCount"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n as usize >= cards.len());
    ArtistPlaylistShelf { rows: cards, total }
}

fn artist_profile(artist: &serde_json::Value) -> ArtistProfile {
    // Registration and the legacy profile checkmark do not certify an artist.
    let verified = artist
        .pointer("/onPlatformReputationTrait/verification/isVerified")
        .and_then(serde_json::Value::as_bool)
        == Some(true);
    let biography = artist
        .pointer("/profile/biography/text")
        .and_then(serde_json::Value::as_str)
        .filter(|text| text.len() <= 64 * 1024)
        .map(crate::util::strip_html)
        .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|text| !text.is_empty())
        .map(|mut text| {
            if let Some((end, _)) = text.char_indices().nth(2048) {
                text.truncate(end);
                text.push('…');
                text.shrink_to_fit();
            }
            text
        });
    // Keep only URLs. The visible photograph shares the normal artwork cache.
    let mut gallery = Vec::new();
    if let Some(items) = artist
        .pointer("/visuals/gallery/items")
        .and_then(|v| v.as_array())
    {
        for image in items.iter().take(32) {
            if let Some(url) = profile_art(image, 1280)
                && !gallery.contains(&url)
            {
                gallery.push(url);
            }
        }
    }
    let world_rank = artist
        .pointer("/stats/worldRank")
        .and_then(pathfinder_count)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n > 0);
    ArtistProfile {
        verified,
        biography,
        gallery: gallery.into(),
        featured: artist_playlists(&artist["relatedContent"]["featuringV2"]),
        curated: artist_playlists(&artist["profile"]["playlistsV2"]),
        discovered: artist_playlists(&artist["relatedContent"]["discoveredOnV2"]),
        world_rank,
        followers: pathfinder_count(&artist["stats"]["followers"]),
        top_cities: listener_cities(artist),
        pick: artist_pick(artist),
        concerts: upcoming_concerts(artist, jiff::Timestamp::now()),
        merch: artist_products(artist),
        ..Default::default()
    }
}

/// Supplementary album or artist data returned by Spotify's Pathfinder queries.
#[derive(Debug, Default)]
pub struct PageMetadata {
    /// Songs' play counts by track URI, and an artist's monthly listeners
    /// under the artist's own URI.
    pub play_counts: HashMap<String, u64>,
    pub upcoming: Option<crate::prerelease::UpcomingRelease>,
    /// Wide landscape artist hero banner URL from Pathfinder `headerImage`.
    pub header_image: Option<String>,
    pub artist_profile: ArtistProfile,
    /// The artist profile arrived without a usable list of popular songs.
    /// An explicit empty list is authoritative.
    pub missing_top_tracks: bool,
}

/// Read song play counts and, for artists, monthly listeners and the
/// upcoming release. None of them is available through the Web API. Songs
/// without counts are left out.
pub async fn page_metadata(
    session: &Session,
    web: &crate::api::ApiClient,
    uri: &str,
) -> anyhow::Result<PageMetadata> {
    let login = session.login5().auth_token().await?;
    let client_token = session.spclient().client_token().await?;
    let mut counts = HashMap::new();
    let mut upcoming = None;
    let mut header_image = None;
    let mut profile = ArtistProfile::default();
    let mut missing_top_tracks = false;
    match crate::util::uri_kind(uri) {
        Some("album") => {
            let mut offset = 0;
            loop {
                let query = serde_json::json!({
                    "operationName": "getAlbum",
                    "variables": {
                        "uri": uri, "locale": "", "offset": offset, "limit": PLAY_COUNT_PAGE
                    },
                    "extensions": {
                        "persistedQuery": {"version": 1, "sha256Hash": GET_ALBUM_HASH}
                    }
                });
                let body = web
                    .partner_request(&login.access_token, &client_token, &query)
                    .await?;
                let page = body
                    .pointer("/data/albumUnion/tracksV2")
                    .ok_or_else(|| anyhow::anyhow!("Spotify answered without the album's songs"))?;
                let rows = play_counts_from(page, &mut counts);
                let total = page
                    .get("totalCount")
                    .and_then(|total| total.as_u64())
                    .unwrap_or(0);
                offset += rows;
                if rows == 0 || offset as u64 >= total || offset >= MAX_PLAY_COUNT_ROWS {
                    break;
                }
            }
        }
        Some("artist") => {
            let body = web
                .artist_overview(&session.username(), uri, &login.access_token, &client_token)
                .await?;
            anyhow::ensure!(
                body.get("errors").is_none_or(
                    |errors| errors.is_null() || errors.as_array().is_some_and(Vec::is_empty)
                ),
                "Spotify could not return this artist overview"
            );
            let artist = body
                .pointer("/data/artistUnion")
                .filter(|a| a.is_object())
                .ok_or_else(|| anyhow::anyhow!("missing artist overview"))?;
            profile = artist_profile(artist);
            if let Some(id) = uri.strip_prefix("spotify:artist:") {
                profile.ranked_releases = ranked_releases(artist, id);
            }
            upcoming = upcoming_release(artist);
            if let Some(top) = artist
                .pointer("/discography/topTracks")
                .filter(|list| list.get("items").is_some_and(serde_json::Value::is_array))
            {
                play_counts_from(top, &mut counts);
            } else {
                missing_top_tracks = true;
                anyhow::ensure!(
                    artist
                        .get("profile")
                        .is_some_and(serde_json::Value::is_object),
                    "Spotify answered without an artist profile or popular songs"
                );
            }
            if let Some(listeners) = monthly_listeners(&body) {
                counts.insert(uri.to_string(), listeners);
            }
            header_image = artist_header_image(&body);
        }
        _ => anyhow::bail!("Spotify counts plays only for album and artist songs"),
    }
    Ok(PageMetadata {
        play_counts: counts,
        upcoming,
        header_image,
        artist_profile: profile,
        missing_top_tracks,
    })
}

/// Wide landscape artist banner URL from Pathfinder `queryArtistOverview`.
fn artist_header_image(body: &serde_json::Value) -> Option<String> {
    let artist = body.pointer("/data/artistUnion")?;
    ["/headerImage/data/sources", "/visuals/headerImage/sources"]
        .into_iter()
        .find_map(|path| {
            artist
                .pointer(path)
                .and_then(serde_json::Value::as_array)?
                .iter()
                .filter_map(|source| {
                    let url = source.get("url")?.as_str()?.trim();
                    if !url.starts_with("https://") {
                        return None;
                    }
                    let width = source
                        .get("maxWidth")
                        .or_else(|| source.get("width"))
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0);
                    Some((width, url))
                })
                .max_by_key(|(w, _)| *w)
                .map(|(_, url)| url.to_string())
        })
}

/// An artist's upcoming release. One this app cannot read is logged and left
/// out: the play counts in the same answer still stand.
fn upcoming_release(artist: &serde_json::Value) -> Option<crate::prerelease::UpcomingRelease> {
    crate::prerelease::UpcomingRelease::from_artist(artist).unwrap_or_else(|error| {
        log::warn!("leaving out an unreadable upcoming release: {error}");
        None
    })
}

/// Adds the counts of a Pathfinder list of `{track: {uri, playcount}}`
/// rows, and says how many rows it held. Spotify sends each count as a
/// string of digits.
fn play_counts_from(list: &serde_json::Value, counts: &mut HashMap<String, u64>) -> usize {
    let rows = list
        .get("items")
        .and_then(|items| items.as_array())
        .map(Vec::as_slice)
        .unwrap_or_default();
    for row in rows {
        let Some(track) = row.get("track") else {
            continue;
        };
        let uri = track.get("uri").and_then(|uri| uri.as_str());
        let count = track.get("playcount").and_then(pathfinder_count);
        if let (Some(uri), Some(count)) = (uri, count)
            && uri.starts_with("spotify:track:")
        {
            counts.insert(uri.to_string(), count);
        }
    }
    rows.len()
}

/// An artist's monthly listeners in its `queryArtistOverview` answer.
fn monthly_listeners(body: &serde_json::Value) -> Option<u64> {
    body.pointer("/data/artistUnion/stats/monthlyListeners")
        .and_then(pathfinder_count)
}

/// A Pathfinder count, a string of digits or a number.
fn pathfinder_count(count: &serde_json::Value) -> Option<u64> {
    match count {
        serde_json::Value::String(text) => text.parse::<u64>().ok(),
        other => other.as_u64(),
    }
}

/// Whether this account has already pre-saved the album resolved from the countdown page.
pub async fn prerelease_saved(session: &Session, uri: &str) -> anyhow::Result<bool> {
    let body = crate::prerelease::contains_request(&session.username(), uri)?;
    let bytes = session
        .spclient()
        .request(
            &reqwest::Method::POST,
            "/collection/v2/contains",
            Some(collection_headers()),
            Some(&body),
        )
        .await?;
    crate::prerelease::contains_response(&bytes)
}

/// Pre-save or remove only after a user action, then confirm the collection's
/// answer. Opening a page never calls this mutation.
pub async fn set_prerelease_saved(
    session: &Session,
    http: &reqwest::Client,
    uri: &str,
    saved: bool,
) -> anyhow::Result<()> {
    let body = crate::prerelease::write_request(
        &session.username(),
        uri,
        saved,
        jiff::Timestamp::now().as_second(),
    )?;
    let endpoint = format!(
        "{}/collection/v2/write",
        session.spclient().base_url().await?
    );
    let login = session.login5().auth_token().await?;
    let client_token = session.spclient().client_token().await?;
    // SpClient retries failed requests, including writes. Only this transport
    // disables retry and redirect policies; concurrent playback keeps its own.
    write_collection(http, &endpoint, &login.access_token, &client_token, body).await?;
    anyhow::ensure!(
        prerelease_saved(session, uri).await? == saved,
        "Spotify has not confirmed the pre-save change. Open the link again to check."
    );
    Ok(())
}

async fn write_collection(
    http: &reqwest::Client,
    endpoint: &str,
    bearer: &str,
    client_token: &str,
    body: Vec<u8>,
) -> anyhow::Result<()> {
    let response = http
        .post(endpoint)
        .bearer_auth(bearer)
        .header("client-token", client_token)
        .headers(collection_headers())
        .body(body)
        .send()
        .await
        .map_err(reqwest::Error::without_url)?;
    anyhow::ensure!(
        response.status().is_success(),
        "Spotify did not accept pre-save (HTTP {}). Open the link again to check.",
        response.status().as_u16()
    );
    Ok(())
}

/// One playlist row picked for removal: its song, its position among the
/// rows the app holds, and how many copies of the song sit before it there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedRow {
    pub uri: String,
    pub position: u32,
    pub copy: u32,
}

/// Removes exactly the picked rows, so the other copies of a song a list
/// holds more than once stay, with their dates (#937). The Web API removes
/// by URI, every copy at once, and ignores positions; the playlist service
/// Spotify's own clients edit removes by index. The indices come from the
/// list as it stands now, and the change is based on that revision, so a
/// list edited meanwhile refuses it rather than losing another row. Returns
/// the new snapshot when Spotify reports it.
pub async fn remove_playlist_rows(
    session: &Session,
    id: &str,
    rows: &[RemovedRow],
) -> anyhow::Result<Option<String>> {
    const CHANGED: &str = "The playlist changed meanwhile. Check it and try again.";
    let (revision, uris) = playlist_uris(session, id).await?;
    let indices = removal_indices(&uris, rows).ok_or_else(|| anyhow::anyhow!(CHANGED))?;
    let changes = removal_changes(
        &revision,
        &session.username(),
        jiff::Timestamp::now().as_millisecond(),
        &indices,
    );
    // librespot sends a change once: it is not idempotent.
    let bytes = session
        .spclient()
        .post_playlist_changes(&SpotifyId::from_base62(id)?, &changes)
        .await
        .map_err(|error| match error.kind {
            ErrorKind::Aborted => anyhow::anyhow!(CHANGED),
            _ => anyhow::anyhow!("Spotify did not remove the song: {error}"),
        })?;
    Ok(SelectedListContent::parse_from_bytes(&bytes)
        .ok()
        .map(|answer| answer.revision().to_vec())
        .filter(|revision| !revision.is_empty())
        .map(|revision| snapshot(&revision)))
}

/// The list's revision and every row's URI, read page by page from the
/// same revision.
async fn playlist_uris(session: &Session, id: &str) -> anyhow::Result<(Vec<u8>, Vec<String>)> {
    const PAGE: u32 = 1000;
    let failed = |failure: Failure| match failure {
        Failure::Definitive(error) => anyhow::anyhow!("{error}"),
        Failure::Retry(error) => error,
    };
    let mut revision = None;
    let mut uris = Vec::new();
    loop {
        let from = uris.len() as u32;
        let list = window(session, id, from, PAGE).await.map_err(failed)?;
        match &revision {
            None => revision = Some(list.revision.clone()),
            Some(first) => anyhow::ensure!(
                *first == list.revision,
                "The playlist changed meanwhile. Check it and try again."
            ),
        }
        let page = rows(&list, from, PAGE);
        uris.extend(page.iter().map(|row| row.id.to_uri()));
        if page.is_empty() || uris.len() as u32 >= total(&list) {
            break;
        }
    }
    Ok((revision.unwrap_or_default(), uris))
}

/// Where each picked row sits in `uris`, the list as Spotify holds it: at
/// its own position when that row holds its song, as when every row before
/// it is one both sources count, or else the same copy of the song counted
/// from the start. `None` when a row is not there any more, so nothing is
/// removed on a guess. Highest index first, so each removal leaves the
/// indices of the next ones in place.
fn removal_indices(uris: &[String], rows: &[RemovedRow]) -> Option<Vec<(u32, String)>> {
    let mut indices = rows
        .iter()
        .map(|row| {
            let at = row.position as usize;
            let index = if uris.get(at) == Some(&row.uri) {
                at
            } else {
                uris.iter()
                    .enumerate()
                    .filter(|(_, uri)| **uri == row.uri)
                    .nth(row.copy as usize)?
                    .0
            };
            Some((u32::try_from(index).ok()?, row.uri.clone()))
        })
        .collect::<Option<Vec<_>>>()?;
    indices.sort_by_key(|(index, _)| std::cmp::Reverse(*index));
    indices.dedup_by_key(|(index, _)| *index);
    Some(indices)
}

/// One change that removes each `(index, uri)` row on its own, highest
/// index first. Naming the row's song lets Spotify refuse a row that does
/// not hold it; `items_as_key` stays unset, since it would remove every
/// copy of the song instead of the row.
fn removal_changes(
    revision: &[u8],
    user: &str,
    timestamp_ms: i64,
    indices: &[(u32, String)],
) -> librespot_protocol::playlist4_external::ListChanges {
    use librespot_protocol::playlist4_external::{ChangeInfo, Delta, ListChanges, Op, Rem, op};
    let ops = indices
        .iter()
        .map(|(index, uri)| {
            let mut item = Item::new();
            item.set_uri(uri.clone());
            let mut rem = Rem::new();
            rem.set_from_index(*index as i32);
            rem.set_length(1);
            rem.items.push(item);
            let mut op = Op::new();
            op.set_kind(op::Kind::REM);
            op.rem = protobuf::MessageField::some(rem);
            op
        })
        .collect();
    let mut info = ChangeInfo::new();
    info.set_user(user.to_string());
    info.set_timestamp(timestamp_ms);
    let mut delta = Delta::new();
    delta.ops = ops;
    delta.info = protobuf::MessageField::some(info);
    let mut changes = ListChanges::new();
    changes.set_base_revision(revision.to_vec());
    changes.deltas.push(delta);
    changes
}

/// A playlist's header: name, owner, cover, and snapshot.
pub async fn playlist(session: &Session, id: &str) -> Result<Playlist, Failure> {
    let list = window(session, id, 0, 0).await?;
    let mut playlist = header(id, &list);
    // `Playlist::owner_name` reads a missing name as Spotify's for its own
    // lists and as the id for anyone else's, until the app finds the name
    // where the Web API gave it: the account's own, or the library list.
    if let Some(owner) = playlist.owner.id.clone().filter(|owner| owner != "spotify") {
        playlist.owner.display_name = user_profile(session, &owner)
            .await
            .and_then(|profile| profile.name);
    }
    Ok(playlist)
}

/// One page of a playlist's rows, as the Web API pages them.
pub async fn items(
    session: &Session,
    id: &str,
    offset: u32,
    limit: u32,
) -> Result<Page<PlaylistItem>, Failure> {
    rows_page(session, id, offset, limit, true).await
}

/// One page of a playlist's rows with who added them and when, but no
/// song details: what the app samples a long list's tail for.
pub async fn sample(
    session: &Session,
    id: &str,
    offset: u32,
    limit: u32,
) -> Result<Page<PlaylistItem>, Failure> {
    rows_page(session, id, offset, limit, false).await
}

async fn rows_page(
    session: &Session,
    id: &str,
    offset: u32,
    limit: u32,
    details: bool,
) -> Result<Page<PlaylistItem>, Failure> {
    let list = window(session, id, offset, limit).await?;
    let rows = rows(&list, offset, limit);
    let total = total(&list);
    complete(rows.len(), offset, limit, total)?;
    let playables = if details {
        metadata(session, rows.iter().map(|row| &row.id)).await?
    } else {
        HashMap::new()
    };
    let items = rows.iter().map(|row| item(row, &playables)).collect();
    Ok(page(items, total, offset, limit))
}

/// A window Spotify cut short of the rows that remain is refused rather
/// than paged past, since the next page would start after rows nobody was
/// shown.
fn complete(count: usize, offset: u32, limit: u32, total: u32) -> Result<(), Failure> {
    if (count as u32) < limit && offset.saturating_add(count as u32) < total {
        return Err(Failure::Retry(anyhow::anyhow!(
            "window at {offset} answered {count} rows of {total}"
        )));
    }
    Ok(())
}

/// The rows at `offset`, at most `limit` of them; see [`range`].
fn rows(list: &SessionPlaylist, offset: u32, limit: u32) -> &[SessionRow] {
    let contents = &list.contents;
    &contents.items[range(contents.items.len(), contents.position, offset, limit)]
}

/// A page as the Web API shapes one; `next` is only ever tested for
/// presence, and is there while rows remain beyond this page.
fn page(items: Vec<PlaylistItem>, total: u32, offset: u32, limit: u32) -> Page<PlaylistItem> {
    let next = (offset.saturating_add(items.len() as u32) < total).then(String::new);
    Page {
        items,
        total,
        limit,
        offset,
        next,
    }
}

/// The account's rootlist, page by page in Spotify's order: one request per
/// 500 rows, each row decorated with its playlist's name, cover, owner,
/// length, and what the account may do to it.
pub async fn rootlist(session: &Session) -> anyhow::Result<Vec<ListItems>> {
    let mut pages = Vec::new();
    let mut from = 0usize;
    loop {
        let bytes = session
            .spclient()
            .get_rootlist(from, Some(ROOTLIST_PAGE))
            .await
            .map_err(|error| anyhow::anyhow!("rootlist: {error}"))?;
        let Some((contents, more)) =
            rootlist_answer_page(SelectedListContent::parse_from_bytes(&bytes)?, from)?
        else {
            break;
        };
        let count = contents.items.len();
        pages.push(contents);
        if !more {
            break;
        }
        from += count;
    }
    Ok(pages)
}

const ROOTLIST_PAGE: usize = 500;

/// One rootlist answer read at `from`: its page, and whether rows follow
/// it; `None` when the list ends before `from`. An answer that leaves rows
/// out while saying some remain, either with no page where the list's
/// length says rows are or with an empty page marked as cut short, is an
/// error, so the read is retried rather than taken as the whole list.
fn rootlist_answer_page(
    response: SelectedListContent,
    from: usize,
) -> anyhow::Result<Option<(ListItems, bool)>> {
    let length = response
        .has_length()
        .then(|| usize::try_from(response.length()).unwrap_or_default());
    let Some(contents) = response.contents.into_option() else {
        if let Some(length) = length.filter(|length| *length > from) {
            anyhow::bail!("rootlist answered no rows at {from} of {length}");
        }
        return Ok(None);
    };
    let truncated = contents.truncated();
    if truncated && contents.items.is_empty() {
        anyhow::bail!("rootlist answered an empty page at {from} marked as cut short");
    }
    Ok(Some((contents, truncated)))
}

/// The account's playlist library, as the Web API's list of the account's
/// playlists gives it: every playlist it saved or follows, Spotify's own
/// among them, in the order Spotify keeps them, read from the rootlist
/// without the shared app's quota (#698, #816). The rootlist names each
/// owner by id only, so their display names come from their profiles, as
/// for a playlist header read here; a name that does not arrive in time
/// leaves the id showing, as the header read does.
pub async fn library(session: &Session) -> Result<Vec<Playlist>, Failure> {
    let pages = rootlist(session).await.map_err(Failure::Retry)?;
    let mut playlists = library_rows(&pages)?;
    let names = owner_names(session, &playlists).await;
    for playlist in &mut playlists {
        if let Some(name) = playlist.owner.id.as_ref().and_then(|id| names.get(id)) {
            playlist.owner.display_name = Some(name.clone());
        }
    }
    Ok(playlists)
}

/// How long the library waits for its owners' names before showing ids.
const OWNER_NAMES_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
/// Profile reads in flight at once, and owners asked about at most.
const OWNER_NAMES_AT_ONCE: usize = 4;
const OWNER_NAMES_MAX: usize = 100;

/// The display names of the owners of `playlists`, Spotify's own aside,
/// read from their profiles a few at a time within [`OWNER_NAMES_WAIT`].
async fn owner_names(session: &Session, playlists: &[Playlist]) -> HashMap<String, String> {
    let owners: BTreeSet<String> = playlists
        .iter()
        .filter_map(|playlist| playlist.owner.id.clone())
        .filter(|owner| owner != "spotify")
        .take(OWNER_NAMES_MAX)
        .collect();
    let mut names = HashMap::new();
    let slots = std::sync::Arc::new(tokio::sync::Semaphore::new(OWNER_NAMES_AT_ONCE));
    let mut reads = tokio::task::JoinSet::new();
    for owner in owners {
        let session = session.clone();
        let slots = slots.clone();
        reads.spawn(async move {
            let _slot = slots.acquire_owned().await.ok()?;
            let name = user_profile(&session, &owner).await?.name?;
            Some((owner, name))
        });
    }
    let _ = tokio::time::timeout(OWNER_NAMES_WAIT, async {
        while let Some(read) = reads.join_next().await {
            if let Ok(Some((owner, name))) = read {
                names.insert(owner, name);
            }
        }
    })
    .await;
    names
}

/// The playlists among the rootlist's rows. A page whose rows came without
/// the details Spotify decorates them with would list nameless playlists,
/// so it is a retry, for the Web API to answer instead.
fn library_rows(pages: &[ListItems]) -> Result<Vec<Playlist>, Failure> {
    let mut playlists = Vec::new();
    for page in pages {
        if page.meta_items.len() != page.items.len() {
            return Err(Failure::Retry(anyhow::anyhow!(
                "rootlist page answered {} rows with {} details",
                page.items.len(),
                page.meta_items.len()
            )));
        }
        for (item, meta) in page.items.iter().zip(&page.meta_items) {
            if let Some(playlist) = library_row(item, meta) {
                playlists.push(playlist);
            }
        }
    }
    Ok(playlists)
}

/// One playlist row of the rootlist; `None` for a folder marker, and for a
/// playlist Spotify says is gone or hidden from this account, which the
/// Web API leaves out of the list too.
fn library_row(item: &Item, meta: &MetaItem) -> Option<Playlist> {
    let id = item.uri().strip_prefix("spotify:playlist:")?;
    if !matches!(meta.status_code(), 0 | 200) {
        return None;
    }
    let attributes = PlaylistAttributes::try_from(&*meta.attributes).ok()?;
    let owner = non_empty(meta.owner_username());
    Some(Playlist {
        id: id.to_string(),
        uri: item.uri().to_string(),
        description: non_empty(&attributes.description),
        images: playlist_images(&attributes),
        owner: Owner {
            uri: owner.as_ref().map(|owner| format!("spotify:user:{owner}")),
            id: owner,
            display_name: None,
        },
        public: item
            .attributes
            .as_ref()
            .filter(|attributes| attributes.has_public())
            .map(|attributes| attributes.public()),
        collaborative: attributes.is_collaborative,
        snapshot_id: meta.has_revision().then(|| snapshot(meta.revision())),
        items_count: meta.has_length().then(|| TrackCount {
            total: u32::try_from(meta.length()).unwrap_or_default(),
        }),
        name: attributes.name,
        ..Default::default()
    })
}

/// The songs of Spotify's radio `station`, with a song seed first and the
/// rest in Spotify's order, their details from one batched request. Spotify
/// mixes a station afresh each time it is resolved, so the list returned
/// here is the one to play.
pub async fn station(session: &Session, station: &str) -> anyhow::Result<Vec<Track>> {
    let context = session.spclient().get_context(station).await?;
    let uris = station_uris(station, &context)?;
    let tolerated: BTreeSet<String> = track_seed(station)
        .map(|seed| seed.to_uri())
        .into_iter()
        .collect();
    let found = metadata_tolerating(session, uris.iter(), &tolerated)
        .await
        .map_err(|failure| match failure {
            Failure::Definitive(error) => anyhow::anyhow!("{error}"),
            Failure::Retry(error) => error,
        })?;
    Ok(resolved_station(&uris, &found))
}

/// The station's songs, with its song seed first, or an error when Spotify
/// resolved no songs at all.
fn station_uris(
    station: &str,
    context: &librespot_protocol::context::Context,
) -> anyhow::Result<Vec<SpotifyUri>> {
    let uris = station_songs(context);
    anyhow::ensure!(!uris.is_empty(), "Spotify has no songs for this radio");
    Ok(seed_first(station, uris))
}

/// A station seeded by a song starts with that song, exactly once, followed
/// by its other songs in Spotify's order. Other kinds of station keep the
/// order Spotify returned.
pub(crate) fn seed_first(station: &str, uris: Vec<SpotifyUri>) -> Vec<SpotifyUri> {
    let Some(seed) = track_seed(station) else {
        return uris;
    };
    let seed_uri = seed.to_uri();
    let mut ordered = Vec::with_capacity(uris.len() + 1);
    ordered.push(seed);
    ordered.extend(uris.into_iter().filter(|uri| uri.to_uri() != seed_uri));
    ordered
}

/// The song a station is seeded by, when the seed is a song Spotify can name.
fn track_seed(station: &str) -> Option<SpotifyUri> {
    let seed = crate::util::station_seed(station)?;
    match SpotifyUri::from_uri(&seed).ok()? {
        seed @ SpotifyUri::Track { .. } => Some(seed),
        _ => None,
    }
}

/// The station's usable songs in resolved order. A song Spotify has no
/// details for, such as a seed which is gone or withheld, is left out.
fn resolved_station(uris: &[SpotifyUri], found: &HashMap<String, PlayableItem>) -> Vec<Track> {
    uris.iter()
        .map(SpotifyUri::to_uri)
        .filter_map(|uri| match found.get(&uri) {
            Some(PlayableItem::Track(track)) => Some(track.as_ref().clone()),
            _ => None,
        })
        .collect()
}

/// Each song of a resolved station once, named by URI or by raw id.
fn station_songs(context: &librespot_protocol::context::Context) -> Vec<SpotifyUri> {
    let mut seen = BTreeSet::new();
    context
        .pages
        .iter()
        .flat_map(|page| &page.tracks)
        .filter_map(
            |track| match track.uri.as_deref().filter(|uri| !uri.is_empty()) {
                Some(uri) => SpotifyUri::from_uri(uri).ok(),
                None => SpotifyId::from_raw(track.gid.as_deref()?)
                    .ok()
                    .map(|id| SpotifyUri::Track { id }),
            },
        )
        .filter(|uri| matches!(uri, SpotifyUri::Track { .. }))
        .filter(|uri| seen.insert(uri.to_uri()))
        .collect()
}

/// Only explicit answers count. Missing or unreadable shows stay visible
/// and can be checked again when the library is refreshed.
pub async fn show_kinds(
    session: &Session,
    uris: &[String],
) -> anyhow::Result<HashMap<String, bool>> {
    let request = show_request(uris);
    if request.entity_request.is_empty() {
        return Ok(HashMap::new());
    }
    let response = session.spclient().get_extended_metadata(request).await?;
    Ok(show_kinds_in(&response))
}

fn show_request(uris: &[String]) -> BatchedEntityRequest {
    let mut request = BatchedEntityRequest::new();
    for uri in uris.iter().filter(|uri| uri.starts_with("spotify:show:")) {
        request.entity_request.push(EntityRequest {
            entity_uri: uri.clone(),
            query: vec![ExtensionQuery {
                extension_kind: EnumOrUnknown::new(ExtensionKind::SHOW_V4),
                ..Default::default()
            }],
            ..Default::default()
        });
    }
    request
}

fn show_kinds_in(response: &BatchedExtensionResponse) -> HashMap<String, bool> {
    let mut kinds = HashMap::new();
    for array in &response.extended_metadata {
        if array.extension_kind.enum_value() != Ok(ExtensionKind::SHOW_V4) {
            continue;
        }
        for data in &array.extension_data {
            if !matches!(data.header.status_code, 0 | 200) {
                continue;
            }
            let is_audiobook = data
                .extension_data
                .as_ref()
                .and_then(|any| {
                    librespot_protocol::metadata::Show::parse_from_bytes(&any.value).ok()
                })
                .and_then(|show| show.is_audiobook);
            if let Some(flag) = is_audiobook {
                kinds.insert(data.entity_uri.clone(), flag);
            }
        }
    }
    kinds
}

/// Public fields are independent. Missing counts must stay unknown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserProfile {
    pub name: Option<String>,
    pub image_url: Option<String>,
    pub followers: Option<u64>,
    pub following: Option<u64>,
}

/// The profile behind a user id, from the view Spotify's own clients read;
/// `None` when nothing answers.
pub async fn user_profile(session: &Session, user_id: &str) -> Option<UserProfile> {
    let bytes = session
        .spclient()
        .get_user_profile(&crate::link::encoded_user_id(user_id), Some(0), Some(0))
        .await
        .ok()?;
    let json: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    matching_profile(&json, user_id)
}

fn matching_profile(body: &serde_json::Value, id: &str) -> Option<UserProfile> {
    body.as_object()?;
    if let Some(uri) = body.get("uri")
        && percent_encoding::percent_decode_str(uri.as_str()?.strip_prefix("spotify:user:")?)
            .decode_utf8()
            .ok()?
            != id
    {
        return None;
    }
    Some(profile_from_json(body))
}

pub(crate) const PUBLIC_SHELF_LIMIT: u32 = 100;
/// Requests return a prefix rather than a cursor. Bound both transfer size
/// and how many prefixes a visitor can request before using the catalog.
pub(crate) const MAX_PUBLIC_SHELF: u32 = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionKind {
    Followers,
    Following,
}

#[derive(Clone, Debug)]
pub struct ProfileConnection {
    pub uri: String,
    pub name: String,
    pub image_url: Option<String>,
    pub followers: Option<u64>,
}

pub(crate) async fn profile_connections(
    session: &Session,
    id: &str,
    kind: ConnectionKind,
) -> Option<Vec<ProfileConnection>> {
    if !crate::link::user_id(id) {
        return None;
    }
    let id = crate::link::encoded_user_id(id);
    let response = match kind {
        ConnectionKind::Followers => session.spclient().get_user_followers(&id).await,
        ConnectionKind::Following => session.spclient().get_user_following(&id).await,
    }
    .ok()?;
    parse_connections(&serde_json::from_slice(&response).ok()?)
}

fn parse_connections(body: &serde_json::Value) -> Option<Vec<ProfileConnection>> {
    let profiles = body["profiles"].as_array()?;
    let mut seen = std::collections::HashSet::new();
    let mut result = Vec::new();
    // The session has no pagination for these lists. Bound retained names
    // and avatars and never derive the header's count from this preview.
    for row in profiles.iter().take(1000) {
        let Some(raw) = row["uri"].as_str() else {
            continue;
        };
        let uri = if let Some(id) = crate::link::profile_id(raw) {
            format!("spotify:user:{id}")
        } else if raw
            .strip_prefix("spotify:artist:")
            .is_some_and(crate::link::is_id)
        {
            raw.to_owned()
        } else {
            continue;
        };
        let Some(name) = row["name"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if !seen.insert(uri.clone()) {
            continue;
        }
        result.push(ProfileConnection {
            uri,
            name: name.to_owned(),
            image_url: spotify_https(
                &row["image_url"],
                &["i.scdn.co", "image-cdn-ak.spotifycdn.com"],
            ),
            followers: row["followers_count"].as_u64(),
        });
    }
    (profiles.is_empty() || !result.is_empty()).then_some(result)
}

pub struct PublicShelf {
    pub capped: bool,
    pub profile: UserProfile,
    pub items: Vec<Playlist>,
    pub total: Option<u32>,
}

/// Only the public shelf, never the owner's private library. This endpoint
/// accepts a larger limit but may omit rows or change the advertised total.
pub async fn public_playlists(session: &Session, id: &str) -> Option<PublicShelf> {
    public_playlist_prefix(session, id, PUBLIC_SHELF_LIMIT).await
}

pub(crate) async fn public_playlist_prefix(
    session: &Session,
    id: &str,
    limit: u32,
) -> Option<PublicShelf> {
    match profile_overview(session, id, limit).await? {
        ProfileOverview::Shelf(page) => Some(page),
        ProfileOverview::Metadata(_) => None,
    }
}

/// A valid profile can omit its playlist list entirely. Keep the header
/// available while the catalog supplies the playlists separately.
pub(crate) enum ProfileOverview {
    Shelf(PublicShelf),
    Metadata(UserProfile),
}

pub(crate) async fn profile_overview(
    session: &Session,
    id: &str,
    limit: u32,
) -> Option<ProfileOverview> {
    if !crate::link::user_id(id) || !(PUBLIC_SHELF_LIMIT..=MAX_PUBLIC_SHELF).contains(&limit) {
        return None;
    }
    let bytes = session
        .spclient()
        .get_user_profile(&crate::link::encoded_user_id(id), Some(limit), Some(0))
        .await
        .ok()?;
    let body = serde_json::from_slice(&bytes).ok()?;
    parse_profile_overview(&body, id, limit)
}

fn parse_profile_overview(
    body: &serde_json::Value,
    id: &str,
    limit: u32,
) -> Option<ProfileOverview> {
    let profile = matching_profile(body, id)?;
    Some(match parse_public_prefix(body, &profile, id, limit) {
        Some((items, total, capped)) => ProfileOverview::Shelf(PublicShelf {
            profile,
            items,
            total,
            capped,
        }),
        None => ProfileOverview::Metadata(profile),
    })
}

#[cfg(test)]
fn parse_public_playlists(body: &serde_json::Value, id: &str) -> Option<PublicShelf> {
    match parse_profile_overview(body, id, PUBLIC_SHELF_LIMIT)? {
        ProfileOverview::Shelf(page) => Some(page),
        ProfileOverview::Metadata(_) => None,
    }
}

fn parse_public_prefix(
    body: &serde_json::Value,
    profile: &UserProfile,
    id: &str,
    limit: u32,
) -> Option<(Vec<Playlist>, Option<u32>, bool)> {
    let rows = match body.get("public_playlists") {
        Some(serde_json::Value::Array(rows)) => rows.as_slice(),
        None | Some(serde_json::Value::Null)
            if body["total_public_playlists_count"].as_u64() == Some(0) =>
        {
            &[]
        }
        _ => return None,
    };
    let mut seen = std::collections::HashSet::new();
    let mut items = Vec::new();
    for row in rows.iter().take(limit as usize) {
        if let Some(owner) = row.get("owner_uri")
            && owner
                .as_str()
                .and_then(|uri| uri.strip_prefix("spotify:user:"))
                .and_then(|value| {
                    percent_encoding::percent_decode_str(value)
                        .decode_utf8()
                        .ok()
                })
                .as_deref()
                != Some(id)
        {
            continue;
        }
        let Some(uri) = row["uri"].as_str().and_then(crate::link::navigation_target) else {
            continue;
        };
        let Some(key) = uri.strip_prefix("spotify:playlist:") else {
            continue;
        };
        let Some(name) = row["name"].as_str().filter(|n| !n.trim().is_empty()) else {
            continue;
        };
        // The public shelf normally omits visibility. If present, an explicit
        // flag must agree before the row can become a public card.
        if row
            .get("public")
            .is_some_and(|flag| flag.as_bool() != Some(true))
            || !seen.insert(key.to_owned())
        {
            continue;
        }
        let images = spotify_https(
            &row["image_url"],
            &["i.scdn.co", "image-cdn-ak.spotifycdn.com"],
        )
        .map(|url| Image {
            url,
            ..Default::default()
        })
        .into_iter()
        .collect();
        items.push(Playlist {
            id: key.into(),
            uri,
            name: name.into(),
            images,
            public: Some(true),
            owner: Owner {
                id: Some(id.into()),
                display_name: profile.name.clone(),
                ..Default::default()
            },
            ..Default::default()
        });
    }
    let reported = body["total_public_playlists_count"].as_u64();
    // An empty array without a count is as inconclusive as a missing array.
    // Keep the header and let the existing account-scoped catalog read decide.
    if items.is_empty() && (!rows.is_empty() || reported != Some(0)) {
        return None;
    }
    let total = reported
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n as usize >= items.len());
    Some((items, total, rows.len() >= limit as usize))
}

/// Keep explicit zeroes while ignoring malformed or missing counts.
fn profile_from_json(json: &serde_json::Value) -> UserProfile {
    let text = |key: &str| {
        json.get(key)
            .and_then(|value| value.as_str())
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string)
    };
    UserProfile {
        name: text("name"),
        image_url: text("image_url"),
        followers: json["followers_count"].as_u64(),
        following: json["following_count"].as_u64(),
    }
}

/// What one friend is listening to, or last played, with names to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriendActivity {
    pub user_uri: String,
    pub user_name: String,
    pub image_url: Option<String>,
    /// Milliseconds since the epoch.
    pub timestamp_ms: i64,
    /// Whether the friend is playing the song right now. Only the live feed
    /// says so; the older buddy list never does.
    pub playing: bool,
    pub track_uri: String,
    pub track_name: String,
    pub artist_uri: Option<String>,
    pub artist_name: String,
    pub album_uri: Option<String>,
    pub cover_url: Option<String>,
    pub context_uri: Option<String>,
    pub context_name: Option<String>,
}

/// How many entries to ask the live feed for.
const LISTENING_ACTIVITY_LIMIT: u32 = 100;

/// Names that rarely change, kept between polls so each refresh asks only
/// for the songs. Only answers are kept: a read that failed is asked again
/// on the next refresh.
#[derive(Default)]
pub struct FriendNames {
    profiles: HashMap<String, UserProfile>,
    playlists: HashMap<String, String>,
}

/// How many name reads run at once on a first load.
const NAME_READS: usize = 6;

/// A person's or a playlist's name, read for the panel; `None` when the
/// read failed.
enum NameRead {
    Profile(String, Option<UserProfile>),
    Playlist(String, Option<String>),
}

/// The playlist id a context names, if it is a playlist.
fn playlist_id(uri: &str) -> Option<String> {
    uri.contains(":playlist:")
        .then(|| uri.rsplit(':').next().unwrap_or_default().to_string())
}

/// Reads the names the cache lacks, a few at a time, without holding it.
async fn read_names(session: &Session, users: Vec<String>, lists: Vec<String>) -> Vec<NameRead> {
    let limit = std::sync::Arc::new(tokio::sync::Semaphore::new(NAME_READS));
    let mut reads = tokio::task::JoinSet::new();
    for id in users {
        let (session, limit) = (session.clone(), limit.clone());
        reads.spawn(async move {
            let _turn = limit.acquire_owned().await;
            let profile = user_profile(&session, &id).await;
            NameRead::Profile(id, profile)
        });
    }
    for id in lists {
        let (session, limit) = (session.clone(), limit.clone());
        reads.spawn(async move {
            let _turn = limit.acquire_owned().await;
            let name = playlist(&session, &id).await.ok().map(|list| list.name);
            NameRead::Playlist(id, name)
        });
    }
    let mut done = Vec::new();
    while let Some(read) = reads.join_next().await {
        if let Ok(read) = read {
            done.push(read);
        }
    }
    done
}

/// One friend's latest entry in the live feed, before the song and the
/// person have names.
#[derive(Clone, Debug, PartialEq, Eq)]
struct LiveActivity {
    user_uri: String,
    track_uri: String,
    context_uri: Option<String>,
    playing: bool,
    timestamp_ms: i64,
}

/// What friends are listening to, newest first, as Spotify's own Listening
/// Activity shows it, read with the session's own token. There is no Web
/// API for it. When the live feed does not answer, the older buddy list
/// stands in.
pub async fn friend_activity(
    session: &Session,
    names: &tokio::sync::Mutex<FriendNames>,
) -> anyhow::Result<Vec<FriendActivity>> {
    let live = match live_activity(session).await {
        Ok(live) => live,
        Err(error) => {
            log::warn!("listening activity feed unavailable, using the buddy list: {error:#}");
            return buddy_list(session).await;
        }
    };
    let uris: Vec<SpotifyUri> = live
        .iter()
        .filter_map(|entry| SpotifyUri::from_uri(&entry.track_uri).ok())
        .collect();
    let tracks = metadata(session, uris.iter())
        .await
        .map_err(|failure| match failure {
            Failure::Definitive(error) => anyhow::anyhow!("{error:?}"),
            Failure::Retry(error) => error,
        })?;
    let (users, lists) = {
        let names = names.lock().await;
        let users: BTreeSet<String> = live
            .iter()
            .filter_map(|entry| crate::link::profile_id(&entry.user_uri))
            .filter(|id| !names.profiles.contains_key(id.as_ref()))
            .map(|id| id.into_owned())
            .collect();
        let lists: BTreeSet<String> = live
            .iter()
            .filter_map(|entry| entry.context_uri.as_deref().and_then(playlist_id))
            .filter(|id| !names.playlists.contains_key(id))
            .collect();
        (users.into_iter().collect(), lists.into_iter().collect())
    };
    let read = read_names(session, users, lists).await;
    let mut names = names.lock().await;
    for read in read {
        match read {
            NameRead::Profile(id, Some(profile)) => {
                names.profiles.insert(id, profile);
            }
            NameRead::Playlist(id, Some(name)) => {
                names.playlists.insert(id, name);
            }
            NameRead::Profile(_, None) | NameRead::Playlist(_, None) => {}
        }
    }
    let mut friends = Vec::with_capacity(live.len());
    for entry in live {
        let Some(PlayableItem::Track(track)) = tracks.get(&entry.track_uri) else {
            continue;
        };
        let id = crate::link::profile_id(&entry.user_uri);
        let profile = id.as_deref().and_then(|id| names.profiles.get(id));
        let user_name = profile
            .and_then(|profile| profile.name.clone())
            .unwrap_or_else(|| id.map_or_else(|| entry.user_uri.clone(), |id| id.into_owned()));
        let image_url = profile.and_then(|profile| profile.image_url.clone());
        let album = track.album.as_ref().filter(|album| !album.uri.is_empty());
        let artist = track.artists.first();
        // Without a context Spotify names the song's album, as its own
        // panel does.
        let context_uri = entry
            .context_uri
            .or_else(|| album.map(|album| album.uri.clone()));
        let context_name = match context_uri.as_deref() {
            Some(uri) if uri.contains(":playlist:") => {
                playlist_id(uri).and_then(|id| names.playlists.get(&id).cloned())
            }
            // A song played on its own names itself as where it plays from.
            Some(uri) if uri == entry.track_uri => Some(track.name.clone()),
            Some(uri) => album
                .filter(|album| album.uri == uri)
                .map(|album| album.name.clone())
                .or_else(|| {
                    track
                        .artists
                        .iter()
                        .find(|artist| artist.uri.as_deref() == Some(uri))
                        .map(|artist| artist.name.clone())
                }),
            None => None,
        };
        friends.push(FriendActivity {
            user_uri: entry.user_uri,
            user_name,
            image_url,
            timestamp_ms: entry.timestamp_ms,
            playing: entry.playing,
            track_uri: entry.track_uri,
            track_name: track.name.clone(),
            artist_uri: artist
                .and_then(|artist| artist.uri.clone())
                .filter(|uri| !uri.is_empty()),
            artist_name: artist.map(|artist| artist.name.clone()).unwrap_or_default(),
            album_uri: album
                .map(|album| album.uri.clone())
                .filter(|uri| !uri.is_empty()),
            cover_url: album
                .and_then(|album| crate::api::models::pick_image(&album.images, 128))
                .map(str::to_string),
            context_uri,
            context_name,
        });
    }
    Ok(friends)
}

/// The feed behind Spotify's Listening Activity panel. It lists the same
/// people the desktop app shows, with the song playing now, where the older
/// buddy list reports a song only once it has finished.
async fn live_activity(session: &Session) -> anyhow::Result<Vec<LiveActivity>> {
    let bytes = session
        .spclient()
        .get_listening_activity(LISTENING_ACTIVITY_LIMIT)
        .await?;
    let json: serde_json::Value = serde_json::from_slice(&bytes)?;
    live_from_json(&json)
}

/// Reads the live feed: each friend's latest song, newest first. Entries
/// that are not a person playing a song are passed over; an answer without
/// its list fails, rather than pass for nobody listening.
fn live_from_json(json: &serde_json::Value) -> anyhow::Result<Vec<LiveActivity>> {
    let entities = json
        .get("entities")
        .and_then(|entities| entities.as_array())
        .ok_or_else(|| anyhow::anyhow!("listening activity answered without entities"))?;
    let mut latest: HashMap<String, LiveActivity> = HashMap::new();
    for item in entities {
        let Some(entity) = item.get("userEntity").or_else(|| item.get("followEntity")) else {
            continue;
        };
        let Some(user_uri) = entity
            .get("uri")
            .and_then(|uri| uri.as_str())
            .filter(|uri| uri.starts_with("spotify:user:"))
        else {
            continue;
        };
        let Some(activity) = entity.get("activity") else {
            continue;
        };
        let Some(track_uri) = activity
            .get("entityUri")
            .and_then(|uri| uri.as_str())
            .filter(|uri| uri.starts_with("spotify:track:"))
        else {
            continue;
        };
        let Some(timestamp_ms) = activity
            .get("timestamp")
            .and_then(|time| time.as_str())
            .and_then(|time| time.parse::<jiff::Timestamp>().ok())
            .map(|time| time.as_millisecond())
        else {
            continue;
        };
        let context_uri = activity
            .get("contextUri")
            .and_then(|uri| uri.as_str())
            .map(live_context)
            .filter(|uri| !uri.is_empty());
        let entry = LiveActivity {
            user_uri: user_uri.to_string(),
            track_uri: track_uri.to_string(),
            context_uri,
            playing: activity
                .get("isPlaying")
                .and_then(|playing| playing.as_bool())
                .unwrap_or(false),
            timestamp_ms,
        };
        if latest
            .get(user_uri)
            .is_none_or(|known| known.timestamp_ms < timestamp_ms)
        {
            latest.insert(user_uri.to_string(), entry);
        }
    }
    let mut live: Vec<LiveActivity> = latest.into_values().collect();
    live.sort_by_key(|entry| std::cmp::Reverse(entry.timestamp_ms));
    Ok(live)
}

/// The live feed names play from an artist's Popular songs as a list of its
/// own; that is the artist.
fn live_context(uri: &str) -> String {
    uri.strip_prefix("spotify:list:popular-release-segments-main-roles:artist_")
        .map(|id| format!("spotify:artist:{id}"))
        .unwrap_or_else(|| uri.to_string())
}

/// The older buddy list Spotify's desktop app read before the live feed.
async fn buddy_list(session: &Session) -> anyhow::Result<Vec<FriendActivity>> {
    let bytes = session.spclient().get_buddylist().await?;
    let json: serde_json::Value = serde_json::from_slice(&bytes)?;
    Ok(friends_from_json(&json))
}

/// Reads the buddy list answer, most recent first, skipping friends whose
/// entry lacks a user or a track.
fn friends_from_json(json: &serde_json::Value) -> Vec<FriendActivity> {
    let text = |value: &serde_json::Value, key: &str| {
        value
            .get(key)
            .and_then(|value| value.as_str())
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    let mut friends: Vec<FriendActivity> = json
        .get("friends")
        .and_then(|friends| friends.as_array())
        .into_iter()
        .flatten()
        .filter_map(|friend| {
            let user = friend.get("user")?;
            let track = friend.get("track")?;
            let context = track.get("context");
            let artist = track.get("artist");
            Some(FriendActivity {
                user_uri: text(user, "uri")?,
                user_name: text(user, "name").or_else(|| text(user, "uri"))?,
                image_url: text(user, "imageUrl"),
                timestamp_ms: friend.get("timestamp")?.as_i64()?,
                playing: false,
                track_uri: text(track, "uri")?,
                track_name: text(track, "name")?,
                artist_uri: artist.and_then(|artist| text(artist, "uri")),
                artist_name: artist
                    .and_then(|artist| text(artist, "name"))
                    .unwrap_or_default(),
                album_uri: track.get("album").and_then(|album| text(album, "uri")),
                cover_url: text(track, "imageUrl"),
                context_uri: context.and_then(|context| text(context, "uri")),
                context_name: context.and_then(|context| text(context, "name")),
            })
        })
        .collect();
    friends.sort_by_key(|friend| std::cmp::Reverse(friend.timestamp_ms));
    friends
}

/// The list's header and the `length` rows from `from`; none for the header
/// alone.
async fn window(
    session: &Session,
    id: &str,
    from: u32,
    length: u32,
) -> Result<SessionPlaylist, Failure> {
    let uri = SpotifyUri::Playlist {
        id: SpotifyId::from_base62(id)?,
        user: None,
    };
    SessionPlaylist::get_range(session, &uri, from as usize, length as usize)
        .await
        .map_err(refused)
}

/// The owner's user id, which the session decorates onto the playlist's URI.
fn owner_of(list: &SessionPlaylist) -> &str {
    match &list.id {
        SpotifyUri::Playlist {
            user: Some(user), ..
        } => user,
        _ => "",
    }
}

/// How many rows the whole list holds.
fn total(list: &SessionPlaylist) -> u32 {
    u32::try_from(list.length).unwrap_or_default()
}

fn header(id: &str, list: &SessionPlaylist) -> Playlist {
    let attributes = &list.attributes;
    let owner = non_empty(owner_of(list));
    Playlist {
        id: id.to_string(),
        name: attributes.name.clone(),
        uri: format!("spotify:playlist:{id}"),
        description: non_empty(&attributes.description),
        images: playlist_images(attributes),
        desktop_header: playlist_desktop_header(attributes),
        owner: Owner {
            uri: owner.as_ref().map(|owner| format!("spotify:user:{owner}")),
            id: owner,
            display_name: None,
        },
        collaborative: attributes.is_collaborative,
        snapshot_id: Some(snapshot(&list.revision)),
        items_count: Some(TrackCount { total: total(list) }),
        ..Default::default()
    }
}

/// The Web API's snapshot id is the playlist revision in base64, so a
/// header read here matches one read there, and the disk cache with both.
fn snapshot(revision: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD_NO_PAD.encode(revision)
}

/// This dedicated field is the desktop hero, even when the session
/// omits dimensions. Never infer a landscape image from a cover size.
fn playlist_desktop_header(attributes: &PlaylistAttributes) -> Option<Image> {
    let url = attributes
        .format_attributes
        .get("header_image_url_desktop")?;
    Playlist::valid_desktop_header(url).then(|| Image {
        url: url.clone(),
        ..Default::default()
    })
}

/// The cover, from the sized pictures when the list carries them, else the
/// one picture every list has.
fn playlist_images(attributes: &PlaylistAttributes) -> Vec<Image> {
    let sized: Vec<Image> = attributes
        .picture_sizes
        .iter()
        .filter_map(|picture| {
            Some(Image {
                url: image_url(&picture.url)?,
                width: match picture.target_name.as_str() {
                    "small" => Some(60),
                    "default" => Some(300),
                    "large" => Some(640),
                    _ => None,
                },
                height: None,
            })
        })
        .collect();
    if !sized.is_empty() {
        return sized;
    }
    if attributes.picture.is_empty() {
        return Vec::new();
    }
    vec![Image {
        url: format!("{IMAGE_HOST}{}", FileId::from_raw(&attributes.picture)),
        width: None,
        height: None,
    }]
}

/// A picture reference as the list gives it: a web address, or an image
/// URI naming a file on Spotify's image host.
fn image_url(reference: &str) -> Option<String> {
    if reference.starts_with("https://") || reference.starts_with("http://") {
        return Some(reference.to_string());
    }
    reference
        .strip_prefix("spotify:image:")
        .map(|hex| format!("{IMAGE_HOST}{hex}"))
}

/// The rows at `offset`, at most `limit` of them, within rows that start at
/// `position`: the `from` asked for, or zero should Spotify send the whole
/// list.
fn range(len: usize, position: i32, offset: u32, limit: u32) -> std::ops::Range<usize> {
    let position = u32::try_from(position).unwrap_or_default();
    let start = (offset.saturating_sub(position) as usize).min(len);
    let end = start.saturating_add(limit as usize).min(len);
    start..end
}

fn non_empty(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_string())
}

/// A row as the Web API gives it. The same song can sit in a list twice,
/// so its details are looked up, not taken. A local file has no details
/// to look up; its URI carries what the Web API would have said of it.
fn item(row: &SessionRow, playables: &HashMap<String, PlayableItem>) -> PlaylistItem {
    let uri = row.id.to_uri();
    PlaylistItem {
        added_at: iso8601(row.attributes.timestamp.as_timestamp_ms()),
        added_by: non_empty(&row.attributes.added_by).map(|id| UserRef { id: Some(id) }),
        is_local: matches!(row.id, SpotifyUri::Local { .. }),
        item: playables
            .get(&uri)
            .cloned()
            .or_else(|| local_track(&row.id, uri)),
        ..Default::default()
    }
}

/// A local file as a track, from the only description Spotify holds of
/// it: the artist, album, title, and length written into its URI. Rows for
/// local files must stay in the list, or every row after them moves.
fn local_track(id: &SpotifyUri, uri: String) -> Option<PlayableItem> {
    let SpotifyUri::Local {
        artist,
        album_title,
        track_title,
        duration,
    } = id
    else {
        return None;
    };
    let mut track = Track {
        uri,
        name: track_title.clone(),
        duration_ms: u32::try_from(duration.as_millis()).unwrap_or(u32::MAX),
        artists: non_empty(artist)
            .map(|name| ArtistRef {
                name,
                ..Default::default()
            })
            .into_iter()
            .collect(),
        album: non_empty(album_title).map(|name| Album {
            name,
            ..Default::default()
        }),
        is_local: true,
        ..Default::default()
    };
    normalize_local_track_labels(&mut track);
    Some(PlayableItem::from(track))
}

/// Repair URI-derived labels, including old cached ones. Compare with the raw
/// component first so custom names and already-decoded labels stay unchanged.
pub(crate) fn normalize_local_track_labels(track: &mut Track) {
    if !track.uri.starts_with("spotify:local:") {
        return;
    }
    let Ok(SpotifyUri::Local {
        artist,
        album_title,
        track_title,
        ..
    }) = SpotifyUri::from_uri(&track.uri)
    else {
        return;
    };
    let decode = |name: &mut String, encoded: &str| {
        if name != encoded || !encoded.contains(['+', '%']) {
            return;
        }
        // Replace spaces before unescaping, so %2B stays a literal plus.
        let spaced = encoded.replace('+', " ");
        if let Ok(decoded) = percent_encoding::percent_decode_str(&spaced).decode_utf8() {
            *name = decoded.into_owned();
        }
    };
    decode(&mut track.name, &track_title);
    if let [artist_ref] = track.artists.as_mut_slice() {
        decode(&mut artist_ref.name, &artist);
    }
    if let Some(album) = &mut track.album {
        decode(&mut album.name, &album_title);
    }
}

/// Track and episode details for the given URIs, in one batched request.
/// A URI Spotify says it has no item for is absent, as the Web API leaves
/// such a row's item empty. An answer Spotify could not give, or one this
/// cannot read, fails the page rather than pass for rows without songs.
async fn metadata(
    session: &Session,
    uris: impl Iterator<Item = &SpotifyUri>,
) -> Result<HashMap<String, PlayableItem>, Failure> {
    metadata_tolerating(session, uris, &BTreeSet::new()).await
}

/// As `metadata`, but a URI in `tolerated` may be left unanswered, refused,
/// or carry unreadable details without failing the whole batch. A provider
/// error over the batch still fails it.
async fn metadata_tolerating(
    session: &Session,
    uris: impl Iterator<Item = &SpotifyUri>,
    tolerated: &BTreeSet<String>,
) -> Result<HashMap<String, PlayableItem>, Failure> {
    let (request, asked) = batch(uris);
    if asked.is_empty() {
        return Ok(HashMap::new());
    }
    let response = session.spclient().get_extended_metadata(request).await?;
    answers_tolerating(&asked, tolerated, response)
}

/// Song details looked up for queues, by URI. Bounded: a long session
/// starts over rather than grow without end.
static DETAILS: std::sync::Mutex<Option<HashMap<String, PlayableItem>>> =
    std::sync::Mutex::new(None);
const DETAILS_LIMIT: usize = 2000;

/// Whether an item is only a URI: Soloist sends its later queue entries
/// without names or lengths.
fn bare(item: &PlayableItem) -> bool {
    match item {
        PlayableItem::Track(track) => track.name.is_empty(),
        PlayableItem::Episode(episode) => episode.name.is_empty(),
    }
}

/// Fills in the details of queue entries that came as bare URIs, from the
/// cache or one batched metadata read. What cannot be read stays as it was.
pub async fn fill_details(session: &Session, queue: &mut crate::api::models::Queue) {
    let mut found: HashMap<String, PlayableItem> = HashMap::new();
    let mut missing = Vec::new();
    {
        let cache = DETAILS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for item in queue.currently_playing.iter().chain(&queue.queue) {
            if !bare(item) || found.contains_key(item.uri()) {
                continue;
            }
            match cache.as_ref().and_then(|cache| cache.get(item.uri())) {
                Some(details) => {
                    found.insert(item.uri().to_string(), details.clone());
                }
                None => missing.extend(SpotifyUri::from_uri(item.uri()).ok()),
            }
        }
    }
    if !missing.is_empty() {
        let tolerated = missing.iter().map(SpotifyUri::to_uri).collect();
        match metadata_tolerating(session, missing.iter(), &tolerated).await {
            Ok(read) => {
                let mut cache = DETAILS
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let cache = cache.get_or_insert_with(HashMap::new);
                if cache.len() + read.len() > DETAILS_LIMIT {
                    cache.clear();
                }
                for (uri, details) in read {
                    cache.insert(uri.clone(), details.clone());
                    found.insert(uri, details);
                }
            }
            Err(error) => log::debug!("queue details unavailable: {error:?}"),
        }
    }
    for item in queue
        .currently_playing
        .iter_mut()
        .chain(queue.queue.iter_mut())
    {
        if bare(item)
            && let Some(details) = found.get(item.uri())
        {
            *item = details.clone();
        }
    }
}

fn album_request(uris: impl Iterator<Item = String>) -> BatchedEntityRequest {
    let mut request = BatchedEntityRequest::new();
    for entity_uri in uris {
        request.entity_request.push(EntityRequest {
            entity_uri,
            query: vec![ExtensionQuery {
                extension_kind: EnumOrUnknown::new(ExtensionKind::ALBUM_V4),
                ..Default::default()
            }],
            ..Default::default()
        });
    }
    request
}

/// Every song of `albums`, album by album in the order given and each in its
/// own order, with the album as the list knows it. Two metadata batches: one
/// for the albums' track lists, one for the songs.
pub async fn album_tracks(session: &Session, albums: &[Album]) -> Result<Vec<Track>, Failure> {
    let request = album_request(albums.iter().map(|a| a.uri.clone()));
    if request.entity_request.is_empty() {
        return Ok(Vec::new());
    }
    let response = session.spclient().get_extended_metadata(request).await?;
    let lists = album_track_lists(&response)?;
    let uris: Vec<SpotifyUri> = albums
        .iter()
        .flat_map(|album| lists.get(&album.uri).into_iter().flatten())
        .cloned()
        .collect();
    let found = metadata(session, uris.iter()).await?;
    let mut tracks = Vec::new();
    for album in albums {
        for uri in lists.get(&album.uri).into_iter().flatten() {
            if let Some(PlayableItem::Track(track)) = found.get(&uri.to_uri()) {
                let mut track = track.as_ref().clone();
                track.album = Some(Album {
                    tracks: None,
                    ..album.clone()
                });
                tracks.push(track);
            }
        }
    }
    Ok(tracks)
}

/// Each album's songs, by album URI, from an `ALBUM_V4` metadata answer.
/// An album Spotify no longer has is left out; any other refusal is a retry.
fn album_track_lists(
    response: &BatchedExtensionResponse,
) -> Result<HashMap<String, Vec<SpotifyUri>>, Failure> {
    let retry = |reason: String| Failure::Retry(anyhow::anyhow!(reason));
    let mut lists = HashMap::new();
    for array in &response.extended_metadata {
        let provider = array.header.provider_error_status;
        if !matches!(provider, 0 | 200) {
            return Err(retry(format!("metadata provider answered {provider}")));
        }
        if array.extension_kind.enum_value() != Ok(ExtensionKind::ALBUM_V4) {
            continue;
        }
        for data in &array.extension_data {
            match data.header.status_code {
                0 | 200 => {}
                404 | 451 => continue,
                code => return Err(retry(format!("{} answered {code}", data.entity_uri))),
            }
            let album = data
                .extension_data
                .as_ref()
                .and_then(|any| {
                    librespot_protocol::metadata::Album::parse_from_bytes(&any.value).ok()
                })
                .ok_or_else(|| retry(format!("unreadable metadata for {}", data.entity_uri)))?;
            let songs = album
                .disc
                .iter()
                .flat_map(|disc| &disc.track)
                .filter_map(|track| SpotifyId::from_raw(track.gid()).ok())
                .map(|id| SpotifyUri::Track { id })
                .collect();
            lists.insert(data.entity_uri.clone(), songs);
        }
    }
    Ok(lists)
}

/// One request for the details of every track and episode among `uris`,
/// with the URIs it asks for. A playlist can hold the same song twice; it
/// is asked for once.
fn batch<'a>(
    uris: impl Iterator<Item = &'a SpotifyUri>,
) -> (BatchedEntityRequest, BTreeSet<String>) {
    let mut request = BatchedEntityRequest::new();
    let mut asked = BTreeSet::new();
    for uri in uris {
        let kind = match uri {
            SpotifyUri::Track { .. } => ExtensionKind::TRACK_V4,
            SpotifyUri::Episode { .. } => ExtensionKind::EPISODE_V4,
            _ => continue,
        };
        let text = uri.to_uri();
        if !asked.insert(text.clone()) {
            continue;
        }
        request.entity_request.push(EntityRequest {
            entity_uri: text,
            query: vec![ExtensionQuery {
                extension_kind: EnumOrUnknown::new(kind),
                ..Default::default()
            }],
            ..Default::default()
        });
    }
    (request, asked)
}

/// The details Spotify answered with for the URIs `asked`, by URI. Spotify
/// marks each answer: a 404 is a song it no longer has, a 451 one it
/// withholds for legal reasons, and the Web API shows both as a row without
/// one. Any other refusal, a provider error over the whole batch, bytes that
/// do not read as a song, or a URI left unanswered is a retry, since a page
/// cached without those songs would stay wrong. A URI in `tolerated` may be
/// unanswered, refused, or unreadable without failing the page. Kinds the
/// request never asked for are passed over.
fn answers_tolerating(
    asked: &BTreeSet<String>,
    tolerated: &BTreeSet<String>,
    response: BatchedExtensionResponse,
) -> Result<HashMap<String, PlayableItem>, Failure> {
    let retry = |reason: String| Failure::Retry(anyhow::anyhow!(reason));
    let mut unanswered: BTreeSet<&str> = asked.iter().map(String::as_str).collect();
    let mut playables = HashMap::new();
    for array in response.extended_metadata {
        // Spotify marks a batch it answered with 200, as it does each row.
        let provider = array.header.provider_error_status;
        if !matches!(provider, 0 | 200) {
            return Err(retry(format!("metadata provider answered {provider}")));
        }
        let kind = match array.extension_kind.enum_value() {
            Ok(kind @ (ExtensionKind::TRACK_V4 | ExtensionKind::EPISODE_V4)) => kind,
            _ => continue,
        };
        for data in array.extension_data {
            let uri = data.entity_uri;
            let optional = tolerated.contains(&uri);
            unanswered.remove(uri.as_str());
            match data.header.status_code {
                0 | 200 => {}
                404 | 451 => continue,
                _ if optional => continue,
                code => return Err(retry(format!("{uri} answered {code}"))),
            }
            let Some(item) = data
                .extension_data
                .as_ref()
                .and_then(|any| playable(kind, &any.value))
            else {
                if optional {
                    continue;
                }
                return Err(retry(format!("unreadable metadata for {uri}")));
            };
            playables.insert(uri, item);
        }
    }
    if let Some(uri) = unanswered.iter().find(|uri| !tolerated.contains(**uri)) {
        return Err(retry(format!("no metadata answer for {uri}")));
    }
    Ok(playables)
}

fn playable(kind: ExtensionKind, bytes: &[u8]) -> Option<PlayableItem> {
    match kind {
        ExtensionKind::TRACK_V4 => {
            let message = librespot_protocol::metadata::Track::parse_from_bytes(bytes).ok()?;
            Some(PlayableItem::from(track(
                SessionTrack::try_from(&message).ok()?,
            )))
        }
        ExtensionKind::EPISODE_V4 => {
            let message = librespot_protocol::metadata::Episode::parse_from_bytes(bytes).ok()?;
            // The typed episode keeps the show's name but not its id, which
            // the row's link to the show needs.
            let show_id = SpotifyId::from_raw(message.show.gid())
                .ok()
                .map(|id| id.to_base62());
            Some(PlayableItem::from(episode(
                SessionEpisode::try_from(&message).ok()?,
                show_id,
            )))
        }
        _ => None,
    }
}

fn track(track: SessionTrack) -> Track {
    Track {
        id: Some(track.id.to_id()),
        uri: track.id.to_uri(),
        name: track.name,
        duration_ms: u32::try_from(track.duration).unwrap_or_default(),
        explicit: track.is_explicit,
        artists: track.artists.iter().map(artist_ref).collect(),
        album: Some(album(track.album)),
        track_number: Some(u32::try_from(track.number).unwrap_or_default()),
        disc_number: Some(u32::try_from(track.disc_number).unwrap_or_default()),
        popularity: Some(track.popularity.clamp(0, 100) as u8),
        ..Default::default()
    }
}

fn album(album: SessionAlbum) -> Album {
    Album {
        id: album.id.to_id(),
        uri: album.id.to_uri(),
        images: images(&album.covers),
        artists: album.artists.iter().map(artist_ref).collect(),
        label: non_empty(&album.label),
        name: album.name,
        ..Default::default()
    }
}

fn episode(episode: SessionEpisode, show_id: Option<String>) -> Episode {
    Episode {
        id: episode.id.to_id(),
        uri: episode.id.to_uri(),
        name: episode.name,
        duration_ms: u32::try_from(episode.duration).unwrap_or_default(),
        description: episode.description,
        images: images(&episode.covers),
        release_date: iso8601(episode.publish_time.as_timestamp_ms()),
        explicit: episode.is_explicit,
        show: show_id.map(|id| Show {
            uri: format!("spotify:show:{id}"),
            id,
            name: episode.show_name,
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn artist_ref(artist: &SessionArtist) -> ArtistRef {
    ArtistRef {
        id: Some(artist.id.to_id()),
        name: artist.name.clone(),
        uri: Some(artist.id.to_uri()),
    }
}

fn images(images: &Images) -> Vec<Image> {
    images
        .iter()
        .map(|image| Image {
            url: format!("{IMAGE_HOST}{}", image.id),
            width: u32::try_from(image.width).ok().filter(|width| *width > 0),
            height: u32::try_from(image.height)
                .ok()
                .filter(|height| *height > 0),
        })
        .collect()
}

/// Milliseconds since the epoch as the Web API writes a time; `None` for
/// the zero a list gives when it never recorded one.
fn iso8601(timestamp_ms: i64) -> Option<String> {
    jiff::Timestamp::from_millisecond(timestamp_ms)
        .ok()
        .filter(|_| timestamp_ms > 0)
        .map(|time| time.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn edition_groups_require_a_matching_category_and_skip_known_ids() {
        use librespot_metadata::{
            album::Albums,
            artist::{AlbumGroup, AlbumGroups},
        };
        let uri = |v| SpotifyUri::Album {
            id: SpotifyId::from_raw(&[v; 16]).unwrap(),
        };
        let rows = [Album {
            uri: uri(1).to_uri(),
            album_group: Some("album".into()),
            ..Default::default()
        }];
        let groups = AlbumGroups(vec![
            AlbumGroup(Albums(vec![uri(2), uri(1), uri(2)])),
            AlbumGroup(Albums(vec![uri(3), uri(4)])),
        ]);
        assert!(edition_ids(&rows, [("single", &groups)]).is_empty());
        let wanted = edition_ids(&rows, [("album", &groups)]);
        assert_eq!(wanted.len(), 1);
        assert_eq!(wanted[&uri(2).to_uri()], "album");
        let large = AlbumGroups(vec![AlbumGroup(Albums((1..100).map(uri).collect()))]);
        assert_eq!(
            edition_ids(&rows, [("album", &large)]).len(),
            MAX_EXTRA_EDITIONS
        );
    }

    #[test]
    fn edition_batch_checks_identity_and_ignores_partial_failures() {
        let mut msg = librespot_protocol::metadata::Album::new();
        msg.set_gid(GID.to_vec());
        msg.set_name("Anniversary".to_owned());
        msg.date.mut_or_insert_default().set_year(2025);
        let mut artist = librespot_protocol::metadata::Artist::new();
        artist.set_gid(vec![2; 16]);
        msg.artist.push(artist);
        let artist = id_of(&[2; 16]);
        let uri = format!("spotify:album:{}", id_of(&GID));
        let other = format!("spotify:album:{}", id_of(&[3; 16]));
        let wanted =
            std::collections::BTreeMap::from([(uri.clone(), "album"), (other.clone(), "album")]);
        let data = |uri: &str, code| {
            answer(
                ExtensionKind::ALBUM_V4,
                uri,
                code,
                Some(msg.write_to_bytes().unwrap()),
            )
        };
        assert!(edition_cards("other", wanted.clone(), response([data(&uri, 200)])).is_empty());
        assert!(
            edition_cards(
                &artist,
                wanted.clone(),
                response([data(&uri, 451), data(&other, 200)])
            )
            .is_empty()
        );
        let cards = edition_cards(
            &artist,
            wanted,
            response([data(&other, 404), data(&uri, 200), data(&uri, 200)]),
        );
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].uri, uri);
        assert_eq!(cards[0].year(), Some("2025"));
        assert_eq!(cards[0].album_group.as_deref(), Some("album"));
    }

    #[test]
    fn artist_preview_keeps_partial_sections_and_latest_without_duplicates() {
        let latest = serde_json::json!({"uri":"spotify:album:latest","type":"SINGLE","name":"New","date":{"year":2026}});
        let body = serde_json::json!({"data":{"artistUnion":{"discography":{
            "latest": latest,
            "albums":{"totalCount":12,"items":[{"releases":{"items":[
                {"uri":"spotify:album:a","name":"Earlier","date":{"year":2025}}
            ]}}]},
            "singles":{"totalCount":1,"items":[latest]}
        }}}});
        let all =
            super::parse_artist_releases(&body, "artist", "album,single,compilation").unwrap();
        assert!(all.preview);
        assert_eq!(all.page.items.len(), 2);
        assert_eq!(all.page.items[0].name, "New");
        let albums = super::parse_artist_releases(&body, "artist", "album").unwrap();
        assert_eq!(albums.page.items.len(), 1);
        assert_eq!(albums.page.items[0].name, "Earlier");
        assert!(
            !super::parse_artist_releases(&body, "artist", "single")
                .unwrap()
                .preview
        );
        assert!(super::parse_artist_releases(&body, "artist", "compilation").is_err());
    }

    #[test]
    fn only_queue_entries_without_a_name_are_looked_up() {
        let bare_track = PlayableItem::from(Track {
            uri: "spotify:track:a".into(),
            ..Default::default()
        });
        let named = PlayableItem::from(Track {
            uri: "spotify:track:b".into(),
            name: "Song".into(),
            ..Default::default()
        });
        let bare_episode = PlayableItem::from(Episode {
            uri: "spotify:episode:c".into(),
            ..Default::default()
        });
        assert!(bare(&bare_track));
        assert!(bare(&bare_episode));
        assert!(!bare(&named));
    }

    /// Pathfinder's counts arrive as strings of digits; rows without a
    /// track URI or a count are left out, and every row counts toward the
    /// page's length.
    #[test]
    fn play_counts_read_pathfinder_rows() {
        let list = serde_json::json!({"items": [
            {"track": {"uri": "spotify:track:a", "playcount": "10808862"}},
            {"track": {"uri": "spotify:track:b", "playcount": 7}},
            {"track": {"uri": "spotify:track:c"}},
            {"track": {"uri": "spotify:episode:d", "playcount": "3"}},
            {"track": {"playcount": "5"}},
            {"uid": "no track"},
        ]});
        let mut counts = HashMap::new();
        assert_eq!(super::play_counts_from(&list, &mut counts), 6);
        assert_eq!(
            counts,
            HashMap::from([
                ("spotify:track:a".to_string(), 10_808_862),
                ("spotify:track:b".to_string(), 7),
            ])
        );
        assert_eq!(
            super::play_counts_from(&serde_json::json!({}), &mut counts),
            0
        );
    }

    #[test]
    fn a_malformed_upcoming_release_is_left_out() {
        let artist = serde_json::from_str(include_str!("testdata/artist-prerelease.json")).unwrap();
        assert!(super::upcoming_release(&artist).is_some());
        assert!(super::upcoming_release(&serde_json::json!({"preRelease": "odd"})).is_none());
        assert!(super::upcoming_release(&serde_json::json!({})).is_none());
    }

    #[test]
    fn ranked_releases_keep_spotify_order_and_never_promote_the_latest_album() {
        let releases: Vec<_> = (0..15)
            .map(|i| {
                serde_json::json!({
                    "uri": format!("spotify:album:a{i}"), "name":"Same title", "type":"ALBUM",
                    "date":{"year":2000+i}
                })
            })
            .collect();
        let mut artist = serde_json::json!({"discography":{"latest":releases[14]}});
        assert!(super::ranked_releases(&artist, "a").is_empty());
        let mut entries = vec![
            serde_json::Value::Null,
            serde_json::json!({"uri":"spotify:track:t","name":"wrong","type":"ALBUM"}),
            releases[0].clone(),
        ];
        entries.extend(releases);
        artist["discography"]["popularReleasesAlbums"] = serde_json::json!({"items":entries});
        let parsed = super::ranked_releases(&artist, "a");
        assert_eq!(parsed.len(), 10);
        assert_eq!(parsed[0].id, "a0");
        assert_eq!(parsed[1].id, "a1");
        assert_eq!(parsed[9].year(), Some("2009"));
        artist["discography"]["popularReleasesAlbums"]["items"] = serde_json::json!([
            {"uri":"spotify:album:one","name":"First","type":"EP"},
            {"uri":"spotify:album:two","name":"Second"}
        ]);
        let parsed = super::ranked_releases(&artist, "a");
        assert!(parsed[0].is_single_release());
        assert_eq!(parsed[0].kind_label(crate::i18n::Locale::English), "EP");
        assert!(parsed[1].album_type.is_none());
    }

    #[test]
    fn artist_header_prefers_current_artwork_and_falls_back_to_the_legacy_shape() {
        let mut body = serde_json::json!({"data":{"artistUnion":{
            "headerImage":{"data":{"sources":[
                {"url":"https://art/small","maxWidth":640},
                {"url":"https://art/wide","maxWidth":1920},
                {"url":"http://art/untrusted","maxWidth":4000}
            ]}},
            "visuals":{"headerImage":{"sources":[{"url":"https://art/old","width":2500}]}}
        }}});
        assert_eq!(
            super::artist_header_image(&body).as_deref(),
            Some("https://art/wide")
        );
        body["data"]["artistUnion"]["headerImage"]["data"] = serde_json::Value::Null;
        assert_eq!(
            super::artist_header_image(&body).as_deref(),
            Some("https://art/old")
        );
        body["data"]["artistUnion"]["visuals"] = serde_json::Value::Null;
        assert!(super::artist_header_image(&body).is_none());
    }

    #[test]
    fn the_artist_badge_requires_explicit_verification_and_biography_is_plain_text() {
        let mut artist = serde_json::json!({
            "profile": {"verified":true,"biography":{"text":"  <a href='spotify:artist:a'>A</a> &amp; B  "}},
            "onPlatformReputationTrait":{"verification":{"isRegistered":true}}
        });
        let info = super::artist_profile(&artist);
        assert!(!info.verified);
        assert_eq!(info.biography.as_deref(), Some("A & B"));
        for value in [
            serde_json::json!(false),
            serde_json::json!(null),
            serde_json::json!("true"),
            serde_json::json!(true),
        ] {
            artist["onPlatformReputationTrait"]["verification"]["isVerified"] = value.clone();
            assert_eq!(
                super::artist_profile(&artist).verified,
                value.as_bool() == Some(true)
            );
        }
        artist["profile"]["biography"]["text"] = serde_json::json!("Я".repeat(3000));
        let text = super::artist_profile(&artist).biography.unwrap();
        assert_eq!(text.chars().count(), 2049);
        assert!(text.ends_with('…'));
        assert!(
            super::artist_profile(&serde_json::json!({}))
                .biography
                .is_none()
        );
    }

    #[test]
    fn artist_playlist_sections_keep_valid_cards_in_order_and_skip_unavailable_rows() {
        let valid = serde_json::json!({"data":{
            "__typename":"Playlist", "name":" My <b>mix</b> ", "uri":"spotify:playlist:a1",
            "ownerV2":{"data":{"name":"Curator","uri":"spotify:user:zo%C3%A9"}},
            "images":{"items":[{"sources":[{"url":"https://other.invalid/image"}]},
                {"sources":[{"url":"https://i.scdn.co/image/test","width":320}]}]}
        }});
        let mut second = valid.clone();
        second["data"]["uri"] = serde_json::json!("spotify:playlist:b2");
        second["data"]["ownerV2"] = serde_json::Value::Null;
        second["data"]["description"] = serde_json::json!("A <b>second</b> mix");
        let body = serde_json::json!({
            "profile":{"playlistsV2":{"items":[second]}},
            "relatedContent":{
                "featuringV2":{"totalCount":100,"items":[
                    {"data":{"__typename":"GenericError"}},
                    {"data":{"__typename":"Playlist","uri":"spotify:playlist:a1","name":" "}},
                    valid,valid,
                    {"data":{"__typename":"Playlist","uri":"spotify:playlist:c3","id":"d4","name":"bad"}},
                    {"data":{"__typename":"Playlist","uri":"spotify:playlist:bad/path","name":"bad"}},
                    {"data":{"__typename":"Album","uri":"spotify:album:one","name":"bad"}},
                    second
                ]},
                "discoveredOnV2":{"items":[{"data":{"__typename":"GenericError"}}]}
            }
        });
        let info = super::artist_profile(&body);
        assert!(info.discovered.rows.is_empty());
        assert_eq!(info.featured.rows.len(), 2);
        assert_eq!(info.featured.total, Some(100));
        assert_eq!(info.curated.total, None);
        assert_eq!(info.featured.rows[0].name, "My mix");
        assert_eq!(info.featured.rows[0].owner_id.as_deref(), Some("zoé"));
        assert!(info.featured.rows[1].owner_id.is_none());
        assert_eq!(info.featured.rows[0].subtitle, "Curator");
        assert_eq!(
            info.featured.rows[0].cover.as_deref(),
            Some("https://i.scdn.co/image/test")
        );
        assert_eq!(info.featured.rows[1].uri, "spotify:playlist:b2");
        assert_eq!(info.curated.rows.len(), 1);
        assert_eq!(info.curated.rows[0].subtitle, "A second mix");
    }

    #[test]
    fn artist_playlist_owner_links_require_a_valid_user_uri() {
        for uri in [
            "spotify:artist:curator",
            "spotify:user:%2F",
            "spotify:user:",
            "curator",
        ] {
            let shelf = super::artist_playlists(&serde_json::json!({"items":[{"data":{
                "__typename":"Playlist", "name":"Mix", "uri":"spotify:playlist:one",
                "ownerV2":{"data":{"name":"Curator","uri":uri}}
            }}]}));
            assert_eq!(shelf.rows[0].subtitle, "Curator");
            assert!(shelf.rows[0].owner_id.is_none());
        }
    }

    #[test]
    fn artist_playlists_keep_later_cards_and_ignore_untrustworthy_totals() {
        let items: Vec<_> = (0..135)
            .map(|i| {
                serde_json::json!({"data":{
                    "__typename":"Playlist","uri":format!("spotify:playlist:p{i}"),"name":"Mix"
                }})
            })
            .collect();
        let mut section = serde_json::json!({"totalCount":135,"items":items});
        section["items"][0] = serde_json::Value::Null;
        let shelf = super::artist_playlists(&section);
        assert_eq!(shelf.rows.len(), super::MAX_ARTIST_PLAYLISTS);
        assert_eq!(shelf.rows[20].uri, "spotify:playlist:p21");
        assert_eq!(shelf.total, Some(135));
        for n in [
            serde_json::json!(3),
            serde_json::json!(-1),
            serde_json::json!("135"),
            serde_json::json!(u64::MAX),
        ] {
            section["totalCount"] = n;
            assert_eq!(super::artist_playlists(&section).total, None);
        }
    }

    #[test]
    fn about_uses_a_gallery_photo_and_only_a_positive_world_rank() {
        let mut artist = serde_json::json!({
            "stats":{"worldRank":"484"},
            "visuals":{"gallery":{"items":[
                {"sources":[{"url":"http://i.scdn.co/no"}]},
                {"sources":[
                    {"url":"https://i.scdn.co/small","width":320},
                    {"url":"https://i.scdn.co/large","width":1600},
                    {"url":"https://i.scdn.co/larger","width":2048}
                ]}
            ]}}
        });
        let info = super::artist_profile(&artist);
        assert_eq!(info.world_rank, Some(484));
        assert_eq!(info.gallery.as_ref(), ["https://i.scdn.co/large"]);
        let items = artist["visuals"]["gallery"]["items"]
            .as_array_mut()
            .unwrap();
        items.push(items[1].clone());
        items.push(serde_json::json!({"sources":[{"url":"https://example.org/foreign"}]}));
        for n in 0..35 {
            items.push(
                serde_json::json!({"sources":[{"url":format!("https://i.scdn.co/gallery{n}")}]}),
            );
        }
        let info = super::artist_profile(&artist);
        assert_eq!(info.gallery.len(), 29);
        assert_eq!(info.gallery[1], "https://i.scdn.co/gallery0");
        assert_eq!(info.gallery[28], "https://i.scdn.co/gallery27");
        for value in [
            serde_json::json!(0),
            serde_json::json!(-1),
            serde_json::json!("none"),
            serde_json::json!(4294967296u64),
        ] {
            artist["stats"]["worldRank"] = value;
            assert_eq!(super::artist_profile(&artist).world_rank, None);
        }
    }

    #[test]
    fn tour_dates_validate_identity_sort_and_preserve_the_announced_day() {
        let entry = |uri, start| {
            serde_json::json!({"data":{
                "__typename":"ConcertV2","uri":uri,"startDateIsoString":start,
                "location":{"name":"<b>Main</b> Hall","city":"Tokyo"}
            }})
        };
        let artist = serde_json::json!({"goods":{"concerts":{"items":[
            entry("spotify:concert:later","2030-01-03T19:00:00+09:00"),
            entry("spotify:concert:soon","2030-01-02T00:30:00+09:00"),
            entry("spotify:concert:soon","2030-01-02T00:30:00+09:00"),
            entry("spotify:concert:past","2030-01-01T22:00:00+09:00"),
            entry("spotify:concert:bad/uri","2030-01-04T20:00:00+09:00"),
            entry("spotify:concert:notime","2030-01-04"),
            entry("spotify:album:wrong","2030-01-05T00:00:00Z")
        ]}}});
        let concerts = super::upcoming_concerts(&artist, "2030-01-01T14:00:00Z".parse().unwrap());
        assert_eq!(concerts.len(), 2);
        assert_eq!(concerts[0].id, "soon");
        assert_eq!(concerts[0].date.to_string(), "2030-01-02");
        assert_eq!(concerts[0].venue, "Main Hall");
        assert_eq!(concerts[1].id, "later");
    }

    #[test]
    fn artist_pick_requires_the_named_item_and_a_matching_destination() {
        let mut artist = serde_json::json!({"profile":{"pinnedItem":{
            "uri":"spotify:album:abc","comment":" <i>New</i> record ",
            "itemV2":{"data":{"__typename":"Album","uri":"spotify:album:abc","name":"First",
              "coverArt":{"sources":[{"url":"https://example.invalid/art"}]}}}
        }}});
        let pick = super::artist_pick(&artist).unwrap();
        assert_eq!(pick.title, "First");
        assert_eq!(pick.comment.as_deref(), Some("New record"));
        assert!(!pick.playlist && pick.image.is_none());
        for uri in [
            "spotify:album:wrong",
            "spotify:album:a/b",
            "spotify:playlist:abc",
        ] {
            artist["profile"]["pinnedItem"]["itemV2"]["data"]["uri"] = uri.into();
            assert!(super::artist_pick(&artist).is_none());
        }
        let pin = &mut artist["profile"]["pinnedItem"];
        pin["uri"] = "spotify:playlist:abc".into();
        pin["itemV2"]["data"]["__typename"] = "Playlist".into();
        assert!(super::artist_pick(&artist).unwrap().playlist);
        artist["profile"]["pinnedItem"]["itemV2"]["data"]["name"] = " ".into();
        assert!(super::artist_pick(&artist).is_none());
    }

    #[test]
    fn audience_cities_keep_valid_unique_rows_in_spotify_order() {
        let city = |name, country, count| {
            serde_json::json!({
                "city":name, "country":country, "numberOfListeners":count
            })
        };
        let artist = serde_json::json!({"stats":{"followers":"999","topCities":{"items":[
            city("", "GB", "91"), city("London","GB","85"), city("London","gb","84"),
            city("Paris","FR","0"), city("invalid","US","?"), city("London","CA","70"),
            {"city":"Tokyo", "numberOfListeners":55},
            city("A","US","16"),city("B","US","12"),city("C","US","9")
        ]}}});
        let profile = super::artist_profile(&artist);
        assert_eq!(profile.followers, Some(999));
        let cities = &profile.top_cities;
        assert_eq!(cities.len(), 5);
        assert_eq!(cities[0].name, "London, GB");
        assert_eq!(cities[1].name, "London, CA");
        assert_eq!(cities[2].listeners, 55);
        assert_eq!(cities[4].name, "B, US");
        assert!(
            super::artist_profile(&serde_json::json!({}))
                .top_cities
                .is_empty()
        );
    }

    #[test]
    fn shop_requires_direct_spotify_links_and_limits_the_artist_preview() {
        let item = |url| {
            serde_json::json!({
                "url":url, "description":"<b>Tour</b>   Shirt", "price":"$20",
                "image":{"sources":[{"url":"https://i.scdn.co.invalid/product"}]}
            })
        };
        let artist = serde_json::json!({"goods":{"merch":{"items":[
            item("http://shop.spotify.com/item"),
            item("https://shop.spotify.com@outside.invalid/one"),
            item("https://outside.invalid@shop.spotify.com/item"),
            item("https://shop.spotify.com.invalid/item"),
            item("https://shop.spotify.com:8080/item"),
            item("https://shop.spotify.com/one"),
            item("https://shop.spotify.com/one"),
            item("https://shop.spotify.com/two"),
            item("https://shop.spotify.com/three"),
            item("https://shop.spotify.com/four")
        ]}}});
        let products = super::artist_profile(&artist).merch;
        assert_eq!(products.len(), 3);
        assert_eq!(products[0].name, "Tour Shirt");
        assert_eq!(products[0].price.as_deref(), Some("$20"));
        assert!(products[0].image.is_none());
        assert_eq!(products[2].url, "https://shop.spotify.com/three");
    }

    #[test]
    fn an_artist_overview_carries_its_monthly_listeners() {
        let body = serde_json::json!({"data": {"artistUnion": {
            "stats": {"followers": 52, "monthlyListeners": 8_123_456}
        }}});
        assert_eq!(super::monthly_listeners(&body), Some(8_123_456));
        assert_eq!(super::monthly_listeners(&serde_json::json!({})), None);
    }

    /// A lost reply is uncertain, including when the server accepted the write.
    /// HTTP errors and redirect responses must never resend the mutation either.
    #[tokio::test]
    async fn presave_writes_are_not_replayed_after_failure_or_redirect() {
        use std::time::Duration;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        for status in [None, Some(429), Some(503), Some(307)] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let endpoint = format!("http://{address}/collection/v2/write");
            let location = endpoint.clone();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = Vec::new();
                let mut buffer = [0u8; 4096];
                while !bytes.ends_with(b"mutation") {
                    let received = socket.read(&mut buffer).await.unwrap();
                    assert!(received > 0);
                    bytes.extend_from_slice(&buffer[..received]);
                }
                assert!(bytes.starts_with(b"POST /collection/v2/write "));
                if let Some(status) = status {
                    let response = format!(
                        "HTTP/1.1 {status} Test\r\nRetry-After: 0\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    socket.write_all(response.as_bytes()).await.unwrap();
                }
                drop(socket);
                assert!(
                    tokio::time::timeout(Duration::from_millis(250), listener.accept())
                        .await
                        .is_err(),
                    "one button press must send exactly one write"
                );
            });
            let http = crate::http::build_single_request_client(&crate::settings::ProxyConfig::Off)
                .unwrap();
            let result = tokio::time::timeout(
                Duration::from_secs(2),
                write_collection(&http, &endpoint, "dummy", "dummy", b"mutation".to_vec()),
            )
            .await
            .expect("write must return without retrying");
            assert!(result.is_err());
            server.await.unwrap();
        }
    }
    use librespot_metadata::Metadata as _;

    use super::*;

    #[test]
    fn related_artist_cards_keep_order_identity_and_images() {
        let body = serde_json::json!({"data":{"artistUnion":{"relatedContent":{"relatedArtists":{"items":[
            {"uri":"spotify:artist:0000000000000000000002", "profile":{"name":"Second artist"},
             "visuals":{"avatarImage":{"sources":[{"url":"https://example.invalid/avatar.jpg","width":640,"height":640}]}}},
            {"uri":"spotify:track:0000000000000000000003", "profile":{"name":"Not an artist"}},
            {"uri":"spotify:artist:0000000000000000000001", "profile":{"name":"First artist"}}
        ]}}}}});
        let artists = related_artist_headers(&body).unwrap();
        assert_eq!(
            artists
                .iter()
                .map(|artist| artist.id.as_str())
                .collect::<Vec<_>>(),
            ["0000000000000000000002", "0000000000000000000001"]
        );
        assert_eq!(artists[0].uri, "spotify:artist:0000000000000000000002");
        assert_eq!(artists[0].name, "Second artist");
        assert_eq!(
            artists[0].images[0].url,
            "https://example.invalid/avatar.jpg"
        );
        assert_eq!(artists[0].images[0].width, Some(640));
        assert_eq!(artists[0].images[0].height, Some(640));
        assert!(artists[1].images.is_empty());
    }

    #[test]
    fn related_artists_keep_explicit_empty_but_retry_unknown_payloads() {
        let empty = serde_json::json!({"data":{"artistUnion":{"relatedContent":{"relatedArtists":{"items":[]}}}}});
        assert!(related_artist_headers(&empty).unwrap().is_empty());
        for body in [
            serde_json::json!({}),
            serde_json::json!({"data":{"artistUnion":{"relatedContent":{"relatedArtists":{"items":[
                {"uri":"spotify:artist:0000000000000000000001"},
                {"uri":"spotify:artist:0000000000000000000002", "profile":{"name":" "}}
            ]}}}}}),
        ] {
            assert!(matches!(
                related_artist_headers(&body),
                Err(Failure::Retry(_))
            ));
        }
    }

    const TRACK: &str = "spotify:track:4uLU6hMCjMI75M1A2tKUQC";
    const EPISODE: &str = "spotify:episode:7GhIk7Il098yCjg4BQjzvb";

    fn removed(uri: &str, position: u32, copy: u32) -> RemovedRow {
        RemovedRow {
            uri: uri.into(),
            position,
            copy,
        }
    }

    /// The picked copy is the row removed, never the first copy (#937).
    #[test]
    fn removal_finds_the_picked_copy_of_a_repeated_song() {
        let list: Vec<String> = ["a", "b", "a", "c", "a"].map(String::from).to_vec();
        assert_eq!(
            removal_indices(&list, &[removed("a", 2, 1)]),
            Some(vec![(2, "a".into())])
        );
        // Spotify's list holds a row the app's did not count before it, so
        // the copy is found by its place among the song's copies instead.
        assert_eq!(
            removal_indices(&list, &[removed("a", 3, 2)]),
            Some(vec![(4, "a".into())])
        );
        // Several rows come back highest first, each once.
        assert_eq!(
            removal_indices(
                &list,
                &[removed("a", 0, 0), removed("c", 3, 0), removed("a", 4, 2)]
            ),
            Some(vec![(4, "a".into()), (3, "c".into()), (0, "a".into())])
        );
        // A copy no longer there removes nothing.
        assert_eq!(removal_indices(&list, &[removed("a", 9, 3)]), None);
        assert_eq!(
            removal_indices(&list, &[removed("b", 1, 0), removed("d", 5, 0)]),
            None
        );
    }

    #[test]
    fn removal_changes_remove_rows_by_index_against_the_revision() {
        let changes = removal_changes(
            b"revision",
            "dummy-user",
            1_700_000_000_000,
            &[(4, "a".into()), (0, "a".into())],
        );
        let decoded = librespot_protocol::playlist4_external::ListChanges::parse_from_bytes(
            &changes.write_to_bytes().unwrap(),
        )
        .unwrap();
        assert_eq!(decoded.base_revision(), b"revision");
        let [delta] = decoded.deltas.as_slice() else {
            panic!("one change");
        };
        assert_eq!(delta.info.user(), "dummy-user");
        assert_eq!(delta.info.timestamp(), 1_700_000_000_000);
        let removals: Vec<(i32, i32, Vec<&str>, bool)> = delta
            .ops
            .iter()
            .map(|op| {
                assert_eq!(
                    op.kind(),
                    librespot_protocol::playlist4_external::op::Kind::REM
                );
                (
                    op.rem.from_index(),
                    op.rem.length(),
                    op.rem.items.iter().map(|item| item.uri()).collect(),
                    op.rem.has_items_as_key(),
                )
            })
            .collect();
        assert_eq!(
            removals,
            vec![(4, 1, vec!["a"], false), (0, 1, vec!["a"], false)]
        );
    }

    /// Another market's ranking must not replace the account's own or worldwide list.
    #[test]
    fn popular_tracks_prefer_the_account_market_and_preserve_its_first_ten() {
        use librespot_metadata::artist::TopTracks;
        use librespot_metadata::track::Tracks;
        let ranked: Vec<SpotifyUri> = (1..=12)
            .map(|id| SpotifyUri::Track {
                id: SpotifyId::from_base62(&format!("{id:022}")).unwrap(),
            })
            .collect();
        let world = SpotifyUri::from_uri(TRACK).unwrap();
        let lists = CountryTopTracks(vec![
            TopTracks {
                country: "ZZ".into(),
                tracks: Tracks(vec![world.clone()]),
            },
            TopTracks {
                country: "US".into(),
                tracks: Tracks(ranked.clone()),
            },
        ]);
        assert_eq!(
            artist_top_track_uris(&lists, "US"),
            Some(ranked[..10].to_vec())
        );
        assert_eq!(artist_top_track_uris(&lists, "HU"), Some(vec![world]));
        let only_other_market = CountryTopTracks(vec![TopTracks {
            country: "DE".into(),
            tracks: Tracks(ranked),
        }]);
        assert_eq!(
            artist_top_track_uris(&only_other_market, "US"),
            None,
            "do not substitute another market's ranking"
        );
        assert_eq!(
            artist_top_track_uris(&CountryTopTracks::default(), "US"),
            None
        );
        let empty_market = CountryTopTracks(vec![TopTracks {
            country: "US".into(),
            tracks: Tracks::default(),
        }]);
        assert_eq!(
            artist_top_track_uris(&empty_market, "US"),
            Some(Vec::new()),
            "a known empty ranking is successful"
        );
    }

    /// An artist with an explicitly empty ranking needs no Web API fallback.
    #[test]
    fn an_empty_popular_ranking_is_a_successful_empty_answer() {
        assert!(
            resolved_artist_top_tracks(&[], &HashMap::new())
                .unwrap()
                .is_empty()
        );
    }

    /// A nonempty ranking whose metadata is entirely 404/451 must try the Web API.
    #[test]
    fn popular_tracks_retry_when_every_ranked_track_is_unavailable() {
        let gone = "spotify:track:0000000000000000000001";
        let uris: Vec<_> = [TRACK, gone]
            .into_iter()
            .map(|uri| SpotifyUri::from_uri(uri).unwrap())
            .collect();
        let found = answers(
            &asked(&[TRACK, gone]),
            response([
                answer(ExtensionKind::TRACK_V4, TRACK, 404, None),
                answer(ExtensionKind::TRACK_V4, gone, 451, None),
            ]),
        )
        .unwrap();
        assert!(matches!(
            resolved_artist_top_tracks(&uris, &found),
            Err(Failure::Retry(_))
        ));
    }

    /// A resolved episode cannot stand in for the only ranked artist track.
    #[test]
    fn popular_tracks_retry_when_metadata_contains_only_non_tracks() {
        let uris = [SpotifyUri::from_uri(TRACK).unwrap()];
        let found = HashMap::from([(TRACK.to_string(), PlayableItem::from(Episode::default()))]);
        assert!(matches!(
            resolved_artist_top_tracks(&uris, &found),
            Err(Failure::Retry(_))
        ));
    }

    /// Partial metadata preserves the remaining tracks in ranking order without fallback.
    #[test]
    fn partial_popular_metadata_keeps_the_available_ranking_order() {
        let other = "spotify:track:0000000000000000000001";
        let gone = "spotify:track:0000000000000000000002";
        let uris: Vec<_> = [other, gone, TRACK]
            .into_iter()
            .map(|uri| SpotifyUri::from_uri(uri).unwrap())
            .collect();
        let mut found = playables();
        found.insert(
            other.to_string(),
            PlayableItem::from(Track {
                uri: other.into(),
                ..Default::default()
            }),
        );
        let tracks = resolved_artist_top_tracks(&uris, &found).unwrap();
        assert_eq!(
            tracks
                .iter()
                .map(|track| track.uri.as_str())
                .collect::<Vec<_>>(),
            [other, TRACK]
        );
    }

    fn playlist_uri() -> SpotifyUri {
        SpotifyUri::Playlist {
            id: SpotifyId::from_base62("37i9dQZF1DXbIbVYph0Zr5").unwrap(),
            user: None,
        }
    }

    /// A row as the session lists it, with the details Spotify attaches.
    fn row(uri: &str, added_by: &str, timestamp: i64) -> SessionRow {
        let mut message = Item::new();
        message.set_uri(uri.into());
        let attributes = message.attributes.mut_or_insert_default();
        attributes.set_added_by(added_by.into());
        attributes.set_timestamp(timestamp);
        SessionRow::try_from(&message).unwrap()
    }

    fn playables() -> HashMap<String, PlayableItem> {
        HashMap::from([
            (
                TRACK.to_string(),
                PlayableItem::from(Track {
                    uri: TRACK.into(),
                    name: "Never Gonna Give You Up".into(),
                    ..Default::default()
                }),
            ),
            (
                EPISODE.to_string(),
                PlayableItem::from(Episode {
                    uri: EPISODE.into(),
                    name: "Episode 1".into(),
                    ..Default::default()
                }),
            ),
        ])
    }

    #[test]
    fn times_are_written_as_the_web_api_writes_them() {
        assert_eq!(
            iso8601(1_700_000_000_000).as_deref(),
            Some("2023-11-14T22:13:20Z")
        );
        assert_eq!(iso8601(0), None, "never recorded");
    }

    #[test]
    fn public_shelf_keeps_reported_totals_separate_from_the_first_hundred() {
        for total in [0_u32, 1, 100, 101] {
            let rows = (0..total)
                .map(|id| {
                    serde_json::json!({
                        "name": format!("List {id}"), "uri": format!("spotify:playlist:p{id}")
                    })
                })
                .collect::<Vec<_>>();
            let shelf = super::parse_public_playlists(
                &serde_json::json!({
                    "public_playlists": rows, "total_public_playlists_count": total
                }),
                "owner",
            )
            .unwrap();
            assert_eq!(shelf.total, Some(total));
            assert_eq!(shelf.items.len(), total.min(100) as usize);
            assert_eq!(shelf.capped, total >= 100);
        }
        let empty = serde_json::json!({"public_playlists": [], "total_public_playlists_count": 1});
        assert!(super::parse_public_playlists(&empty, "owner").is_none());
        for invalid in [
            serde_json::Value::Null,
            serde_json::json!(0),
            serde_json::json!(u64::MAX),
        ] {
            let response = serde_json::json!({
                "public_playlists": [{"name": "Public", "uri": "spotify:playlist:AbC"}],
                "total_public_playlists_count": invalid
            });
            assert_eq!(
                super::parse_public_playlists(&response, "owner")
                    .unwrap()
                    .total,
                None
            );
        }
    }

    #[test]
    fn profile_connections_validate_targets_and_preserve_distinct_people() {
        let body = serde_json::json!({"profiles":[
          {"uri":"spotify:user:Zo%C3%A9","name":" Visitor ","followers_count":0,"image_url":"https://i.scdn.co/image/a"},
          {"uri":"spotify:user:Zoé","name":"Duplicate"},
          {"uri":"spotify:artist:a","name":"Visitor","image_url":"https://example.com/image/a"},
          {"uri":"spotify:playlist:b","name":"Playlist"},
          {"uri":"spotify:user:%2F","name":"Invalid"},
          {"uri":"spotify:artist:a:b","name":"Invalid"}
        ]});
        let rows = super::parse_connections(&body).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "Visitor");
        assert_eq!(rows[0].uri, "spotify:user:Zoé");
        assert_eq!(rows[0].followers, Some(0));
        assert!(rows[0].image_url.is_some());
        assert_eq!(rows[1].uri, "spotify:artist:a");
        assert!(rows[1].image_url.is_none() && rows[1].followers.is_none());
        assert!(
            super::parse_connections(&serde_json::json!({"profiles":[]}))
                .unwrap()
                .is_empty()
        );
        assert!(super::parse_connections(&serde_json::json!({"profiles":[null]})).is_none());
        assert!(super::parse_connections(&serde_json::json!({})).is_none());
    }

    #[test]
    fn profile_metadata_without_a_shelf_needs_an_explicit_zero() {
        let mut body = serde_json::json!({"uri":"spotify:user:alice", "name":"Alice"});
        assert!(super::parse_public_playlists(&body, "alice").is_none());
        body["total_public_playlists_count"] = serde_json::json!(0);
        let empty = super::parse_public_playlists(&body, "alice").unwrap();
        assert!(empty.items.is_empty());
        assert_eq!(empty.total, Some(0));
        assert!(super::parse_public_playlists(&body, "other").is_none());
        body["total_public_playlists_count"] = serde_json::json!(2);
        assert!(super::parse_public_playlists(&body, "alice").is_none());
    }

    #[test]
    fn a_null_shelf_is_empty_only_when_the_profile_explicitly_reports_zero() {
        let mut body = serde_json::json!({"uri":"spotify:user:alice","public_playlists":null});
        assert!(super::parse_public_playlists(&body, "alice").is_none());
        for count in [
            serde_json::json!(1),
            serde_json::json!("0"),
            serde_json::Value::Null,
        ] {
            body["total_public_playlists_count"] = count;
            assert!(super::parse_public_playlists(&body, "alice").is_none());
        }
        body["total_public_playlists_count"] = serde_json::json!(0);
        let empty = super::parse_public_playlists(&body, "alice").unwrap();
        assert_eq!(empty.total, Some(0));
        assert!(empty.items.is_empty() && !empty.capped);
        assert!(super::parse_public_playlists(&body, "bob").is_none());
    }

    #[test]
    fn empty_profile_array_without_a_valid_zero_keeps_the_catalog_fallback() {
        let mut body = serde_json::json!({
            "uri": "spotify:user:alice", "public_playlists": [], "followers_count": 9
        });
        for count in [
            None,
            Some(serde_json::Value::Null),
            Some(serde_json::json!("0")),
            Some(serde_json::json!(-1)),
            Some(serde_json::json!(42)),
        ] {
            if let Some(value) = count {
                body["total_public_playlists_count"] = value;
            }
            let Some(super::ProfileOverview::Metadata(header)) =
                super::parse_profile_overview(&body, "alice", 100)
            else {
                panic!("an unconfirmed empty shelf must still allow the catalog read");
            };
            assert_eq!(header.followers, Some(9));
        }
        body["total_public_playlists_count"] = serde_json::json!(0);
        let empty = super::parse_public_playlists(&body, "alice").unwrap();
        assert_eq!(empty.total, Some(0));
        assert!(empty.items.is_empty());
    }

    #[test]
    fn invalid_visibility_cannot_claim_a_public_playlist_or_hide_its_valid_copy() {
        let body = serde_json::json!({"public_playlists":[
            {"uri":"spotify:playlist:A","name":"Secret","public":"false"},
            {"uri":"spotify:playlist:B","name":"Unknown","public":null},
            {"uri":"spotify:playlist:A","name":"Public","public":true,
                "image_url":"https://i.scdn.co/image/test"},
            {"uri":"spotify:playlist:C","name":"No cover","image_url":"https://i.scdn.co/"}]});
        let shelf = super::parse_public_playlists(&body, "alice").unwrap();
        assert_eq!(shelf.items.len(), 2);
        assert_eq!(shelf.items[0].name, "Public");
        assert_eq!(shelf.items[0].images.len(), 1);
        assert!(shelf.items[1].images.is_empty());
    }

    #[test]
    fn profile_counters_are_independent_of_the_public_shelf() {
        let mut body = serde_json::json!({
            "uri":"spotify:user:alice", "followers_count": 0, "following_count": 25
        });
        let Some(super::ProfileOverview::Metadata(owner)) =
            super::parse_profile_overview(&body, "alice", 100)
        else {
            panic!("expected metadata without a shelf")
        };
        assert_eq!((owner.followers, owner.following), (Some(0), Some(25)));
        assert!(super::parse_profile_overview(&body, "bob", 100).is_none());
        body["followers_count"] = serde_json::json!(-1);
        body["following_count"] = serde_json::json!("25");
        assert_eq!(super::profile_from_json(&body), Default::default());
    }

    #[test]
    fn public_shelf_keeps_the_owner_even_without_playlists() {
        let body = serde_json::json!({
            "uri": "spotify:user:alice", "name": "Alice",
            "image_url": "https://i.scdn.co/image/avatar", "public_playlists": [],
            "total_public_playlists_count": 0
        });
        let shelf = super::parse_public_playlists(&body, "alice").unwrap();
        assert_eq!(shelf.profile.name.as_deref(), Some("Alice"));
        assert_eq!(
            shelf.profile.image_url.as_deref(),
            Some("https://i.scdn.co/image/avatar")
        );
        assert_eq!(shelf.total, Some(0));
        assert!(super::parse_public_playlists(&body, "bob").is_none());
        assert!(super::matching_profile(&body, "bob").is_none());
        assert!(super::matching_profile(&serde_json::json!({"uri":42}), "alice").is_none());
    }

    #[test]
    fn public_shelf_filters_duplicates_and_unrelated_entries() {
        let body = serde_json::json!({"public_playlists":[
            {"uri":"spotify:playlist:AbC","name":"Mix"},
            {"uri":"spotify:playlist:AbC","name":"Repeat"},
            {"uri":"spotify:album:Bad","name":"Album"},
            {"uri":"spotify:playlist:Secret","name":"Secret","public":false},
            {"uri":"spotify:playlist:Other","name":"Other","owner_uri":"spotify:user:other"},
            {"uri":"spotify:playlist:Invalid","name":"Invalid","owner_uri":42}
        ]});
        let page = super::parse_public_playlists(&body, "spotify").unwrap();
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].owner.id.as_deref(), Some("spotify"));
        assert_eq!(page.items[0].name, "Mix");
    }

    /// The profile view gives a user's name and avatar; blanks and nulls
    /// read as absent.
    #[test]
    fn a_profile_read_carries_the_name_and_avatar() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{"uri":"spotify:user:alice","name":"Alice","image_url":"https://i.scdn.co/image/avatar"}"#,
        )
        .unwrap();
        assert_eq!(
            profile_from_json(&json),
            UserProfile {
                name: Some("Alice".into()),
                image_url: Some("https://i.scdn.co/image/avatar".into()),
                ..Default::default()
            }
        );

        let json: serde_json::Value =
            serde_json::from_str(r#"{"name":"Bob","image_url":null}"#).unwrap();
        assert_eq!(
            profile_from_json(&json),
            UserProfile {
                name: Some("Bob".into()),
                image_url: None,
                ..Default::default()
            }
        );

        let json: serde_json::Value = serde_json::from_str("{}").unwrap();
        assert_eq!(profile_from_json(&json), UserProfile::default());
    }

    #[test]
    fn pictures_resolve_to_the_image_host() {
        assert_eq!(
            image_url("spotify:image:ab12").as_deref(),
            Some("https://i.scdn.co/image/ab12")
        );
        assert_eq!(
            image_url("https://mosaic.scdn.co/300/x").as_deref(),
            Some("https://mosaic.scdn.co/300/x")
        );
        assert_eq!(image_url("spotify:mosaic:x"), None);
    }

    #[test]
    fn rows_are_taken_relative_to_where_the_answer_starts() {
        // Spotify answered the `from` asked for.
        assert_eq!(range(50, 100, 100, 50), 0..50);
        // Spotify sent the whole list.
        assert_eq!(range(120, 0, 100, 50), 100..120);
        // Nothing past the end.
        assert_eq!(range(0, 500, 500, 50), 0..0);
    }

    #[test]
    fn the_header_reads_as_a_web_api_playlist() {
        let mut message = SelectedListContent::new();
        message.set_revision(vec![0, 0, 0, 7]);
        message.set_length(3);
        message.set_owner_username("someone".into());
        let attributes = message.attributes.mut_or_insert_default();
        attributes.set_name("Road trip".into());
        attributes.set_collaborative(true);
        attributes.set_picture(vec![0xab, 0xcd]);
        let list = SessionPlaylist::parse(&message, &playlist_uri()).unwrap();

        let playlist = header("pl1", &list);
        let mut nobody = SelectedListContent::new();
        nobody.set_length(0);
        let nobody = header(
            "pl2",
            &SessionPlaylist::parse(&nobody, &playlist_uri()).unwrap(),
        );
        assert_eq!(nobody.owner.id, None, "no owner named means none");
        assert_eq!(nobody.owner.uri, None);
        assert!(nobody.images.is_empty(), "no picture at all");
        assert_eq!(playlist.name, "Road trip");
        assert_eq!(playlist.uri, "spotify:playlist:pl1");
        assert_eq!(playlist.description, None, "empty means none");
        assert!(playlist.collaborative);
        assert_eq!(playlist.owner.id.as_deref(), Some("someone"));
        assert_eq!(playlist.owner.uri.as_deref(), Some("spotify:user:someone"));
        assert_eq!(playlist.track_total(), 3);
        assert_eq!(playlist.snapshot_id.as_deref(), Some("AAAABw"));
        assert!(playlist.images[0].url.starts_with(IMAGE_HOST));
    }

    #[test]
    fn a_row_carries_who_added_it_and_when() {
        let mapped = item(&row(TRACK, "friend", 1_700_000_000_000), &playables());
        assert_eq!(
            mapped.added_by.and_then(|adder| adder.id).as_deref(),
            Some("friend")
        );
        assert_eq!(mapped.added_at.as_deref(), Some("2023-11-14T22:13:20Z"));
        assert!(!mapped.is_local);
        assert_eq!(
            mapped.item.as_ref().map(PlayableItem::uri),
            Some(TRACK),
            "the details are looked up by uri"
        );

        // A local file keeps its row, described from its URI, as the Web
        // API describes one.
        let local = item(
            &row("spotify:local:Artist:Album:Song:180", "", 0),
            &playables(),
        );
        assert!(local.is_local);
        assert_eq!(local.added_at, None);
        let Some(PlayableItem::Track(track)) = local.item else {
            panic!("a local file is a track");
        };
        assert!(track.is_local);
        assert_eq!(track.name, "Song");
        assert_eq!(track.artist_names(), "Artist");
        assert_eq!(
            track.album.as_ref().map(|album| album.name.as_str()),
            Some("Album")
        );
        assert_eq!(track.duration_ms, 180_000);
        assert_eq!(track.uri, "spotify:local:Artist:Album:Song:180");
    }

    #[test]
    fn local_track_labels_decode_uri_components_without_changing_the_uri() {
        let uri = "spotify:local:Tan+Bi%C3%B3nica:Boquitas+Pintadas:Tel%C3%A9fonos:180";
        let local = item(&row(uri, "", 0), &HashMap::new());
        let Some(PlayableItem::Track(track)) = local.item else {
            panic!("a local file is a track");
        };
        assert_eq!(track.name, "Teléfonos");
        assert_eq!(track.artist_names(), "Tan Biónica");
        assert_eq!(track.album.as_ref().unwrap().name, "Boquitas Pintadas");
        assert_eq!(track.uri, uri);
        assert_eq!(track.duration_ms, 180_000);
    }

    #[test]
    fn local_track_labels_decode_once_and_preserve_invalid_utf8() {
        for (encoded, expected) in [
            ("A+B", "A B"),
            ("C%2B%2B", "C++"),
            ("100%25+Pure", "100% Pure"),
            ("%252B", "%2B"),
            ("%FF+Name", "%FF+Name"),
            ("%C3%28", "%C3%28"),
            ("Already decoded", "Already decoded"),
            ("", ""),
        ] {
            let uri = format!("spotify:local:{encoded}:{encoded}:{encoded}:180");
            let local = item(&row(&uri, "", 0), &HashMap::new());
            let Some(PlayableItem::Track(track)) = local.item else {
                panic!("a local file is a track");
            };
            assert_eq!(track.name, expected);
            assert_eq!(track.artist_names(), expected);
            assert_eq!(
                track.album.as_ref().map_or("", |album| &album.name),
                expected
            );
            assert_eq!(track.uri, uri);
            // A corrected row can be cached and restored repeatedly.
            let mut restored: Track =
                serde_json::from_str(&serde_json::to_string(&track).unwrap()).unwrap();
            normalize_local_track_labels(&mut restored);
            normalize_local_track_labels(&mut restored);
            assert_eq!(&restored, track.as_ref());
        }
    }

    #[test]
    fn local_track_labels_preserve_custom_names_and_nonlocal_tracks() {
        let local = item(
            &row("spotify:local:A+B:C%2BD:%252B:180", "", 0),
            &HashMap::new(),
        );
        let Some(PlayableItem::Track(track)) = local.item else {
            panic!("a local file is a track");
        };
        let mut track = std::sync::Arc::unwrap_or_clone(track);
        track.name = "Custom %2B+title".into();
        track.artists[0].name = "Custom+artist".into();
        track.album.as_mut().unwrap().name = "Custom%25album".into();
        let custom = track.clone();
        normalize_local_track_labels(&mut track);
        assert_eq!(track, custom);

        for uri in [TRACK, "spotify:local:malformed"] {
            track.uri = uri.into();
            track.name = "A+B".into();
            let unchanged = track.clone();
            normalize_local_track_labels(&mut track);
            assert_eq!(track, unchanged);
        }
    }

    #[test]
    fn a_track_listed_twice_keeps_its_details_both_times() {
        let playables = playables();
        let rows = [row(TRACK, "", 0), row(TRACK, "", 0)];
        let items: Vec<PlaylistItem> = rows.iter().map(|row| item(row, &playables)).collect();
        assert!(
            items.iter().all(|item| item.item.is_some()),
            "the second occurrence must not go without"
        );
    }

    #[test]
    fn an_episode_listed_twice_keeps_its_details_both_times() {
        let playables = playables();
        let rows = [row(EPISODE, "", 0), row(TRACK, "", 0), row(EPISODE, "", 0)];
        let items: Vec<PlaylistItem> = rows.iter().map(|row| item(row, &playables)).collect();
        assert_eq!(
            items
                .iter()
                .filter(|item| matches!(item.item, Some(PlayableItem::Episode(_))))
                .count(),
            2
        );
    }

    /// Sixteen bytes Spotify would hand out as a gid, and the id it names.
    const GID: [u8; 16] = [
        0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd,
        0xef,
    ];
    fn id_of(gid: &[u8]) -> String {
        SpotifyId::from_raw(gid).unwrap().to_base62()
    }

    fn cover(file_id: u8, width: i32) -> librespot_protocol::metadata::Image {
        let mut image = librespot_protocol::metadata::Image::new();
        image.set_file_id(vec![file_id; 20]);
        image.set_width(width);
        image.set_height(width);
        image
    }

    /// A track as the metadata service describes it, mapped to what the
    /// Web API would have said: uris, the album cover on the image host,
    /// and the numbers the rows show.
    #[test]
    fn a_track_maps_with_its_album_and_artists() {
        let mut message = librespot_protocol::metadata::Track::new();
        message.set_gid(GID.to_vec());
        message.set_name("Never Gonna Give You Up".into());
        message.set_duration(213_000);
        message.set_number(1);
        message.set_disc_number(1);
        message.set_popularity(150);
        message.set_explicit(true);
        let mut artist = librespot_protocol::metadata::Artist::new();
        artist.set_gid(vec![0x02; 16]);
        artist.set_name("Rick Astley".into());
        message.artist.push(artist);
        let album = message.album.mut_or_insert_default();
        album.set_gid(vec![0x03; 16]);
        album.set_name("Whenever You Need Somebody".into());
        album.set_label("RCA".into());
        let covers = album.cover_group.mut_or_insert_default();
        covers.image.push(cover(0xab, 300));
        covers.image.push(cover(0xcd, 0));

        let track = track(SessionTrack::try_from(&message).unwrap());
        assert_eq!(track.uri, format!("spotify:track:{}", id_of(&GID)));
        assert_eq!(track.id.as_deref(), Some(id_of(&GID).as_str()));
        assert_eq!(track.name, "Never Gonna Give You Up");
        assert_eq!(track.duration_ms, 213_000);
        assert_eq!(track.track_number, Some(1));
        assert_eq!(track.disc_number, Some(1));
        assert!(track.explicit, "the E badge");
        assert_eq!(track.popularity, Some(100), "held to the Web API's range");
        assert_eq!(
            track.is_playable, None,
            "the session says nothing of the market"
        );
        assert_eq!(track.artist_names(), "Rick Astley");
        assert_eq!(
            track.artists[0].uri.as_deref(),
            Some(format!("spotify:artist:{}", id_of(&[0x02; 16])).as_str())
        );
        let album = track.album.as_ref().unwrap();
        assert_eq!(album.uri, format!("spotify:album:{}", id_of(&[0x03; 16])));
        assert_eq!(album.label.as_deref(), Some("RCA"));
        assert_eq!(
            track.image(300),
            Some(format!("{IMAGE_HOST}{}", "ab".repeat(20)).as_str()),
            "the cover is on the image host at its stated size"
        );
        assert_eq!(album.images[1].width, None, "a size Spotify left out");
    }

    /// An episode brings its show and its date along.
    #[test]
    fn an_episode_maps_with_its_show_and_date() {
        let mut message = librespot_protocol::metadata::Episode::new();
        message.set_gid(GID.to_vec());
        message.set_name("Episode 1".into());
        message.set_duration(1_800_000);
        message.set_description("The first one.".into());
        message.set_explicit(true);
        let published = message.publish_time.mut_or_insert_default();
        published.set_year(2024);
        published.set_month(5);
        published.set_day(6);
        message
            .cover_image
            .mut_or_insert_default()
            .image
            .push(cover(0xcd, 640));
        let show = message.show.mut_or_insert_default();
        show.set_name("The Show".into());
        show.set_gid(vec![0x04; 16]);

        let show_id = SpotifyId::from_raw(message.show.gid())
            .ok()
            .map(|id| id.to_base62());
        let episode = episode(SessionEpisode::try_from(&message).unwrap(), show_id);
        assert_eq!(episode.uri, format!("spotify:episode:{}", id_of(&GID)));
        assert_eq!(episode.name, "Episode 1");
        assert_eq!(episode.duration_ms, 1_800_000);
        assert_eq!(episode.description, "The first one.");
        assert!(episode.explicit);
        assert_eq!(
            episode.release_date.as_deref(),
            Some("2024-05-06T00:00:00Z")
        );
        let show = episode.show.as_ref().unwrap();
        assert_eq!(show.name, "The Show");
        assert_eq!(
            show.uri,
            format!("spotify:show:{}", id_of(&[0x04; 16])),
            "the row's link to the show"
        );
        assert_eq!(episode.images[0].width, Some(640));
    }

    /// A list's sized pictures are preferred, with the widths the Web API
    /// would state, and references that name no file are left out.
    #[test]
    fn a_playlist_cover_prefers_the_sized_pictures() {
        let mut attributes = librespot_protocol::playlist4_external::ListAttributes::new();
        attributes.set_picture(vec![0xab, 0xcd]);
        for (target, url) in [
            ("default", "https://mosaic.scdn.co/300/x"),
            ("large", "spotify:image:abcd"),
            ("odd", "spotify:mosaic:zz"),
        ] {
            let mut picture = librespot_protocol::playlist4_external::PictureSize::new();
            picture.set_target_name(target.into());
            picture.set_url(url.into());
            attributes.picture_size.push(picture);
        }
        let attributes =
            librespot_metadata::playlist::attribute::PlaylistAttributes::try_from(&attributes)
                .unwrap();
        let images = playlist_images(&attributes);
        assert_eq!(images.len(), 2);
        assert_eq!(
            (images[0].url.as_str(), images[0].width),
            ("https://mosaic.scdn.co/300/x", Some(300))
        );
        assert_eq!(
            (images[1].url.as_str(), images[1].width),
            ("https://i.scdn.co/image/abcd", Some(640))
        );
    }

    /// Pages chain while rows remain and stop where the list does, as the
    /// app's paged list reads them.
    #[test]
    fn a_page_ends_where_the_list_does() {
        let full = |count: usize| vec![PlaylistItem::default(); count];
        let next = |items, total, offset| page(items, total, offset, 50).next_offset();
        assert_eq!(next(full(50), 170, 100), Some(150));
        assert_eq!(next(full(20), 170, 150), None, "the last, short page");
        assert_eq!(next(Vec::new(), 0, 0), None, "an empty list");
        assert_eq!(next(Vec::new(), 170, 500), None, "past the end");
    }

    /// A window cut short while rows remain is refused, so the Web API
    /// pages it rather than the next page starting past rows never shown.
    #[test]
    fn a_short_window_is_not_paged_past() {
        let short = complete(30, 0, 50, 500).unwrap_err();
        assert!(matches!(short, Failure::Retry(_)), "{short:?}");
        assert!(format!("{short:?}").contains("30 rows of 500"));
        assert!(complete(0, 0, 50, 500).is_err(), "nothing at all");
        assert!(complete(50, 100, 50, 170).is_ok());
        assert!(complete(20, 150, 50, 170).is_ok(), "the last, short page");
        assert!(complete(0, 0, 50, 0).is_ok(), "an empty list");
        assert!(complete(0, 500, 50, 170).is_ok(), "past the end");
    }

    #[test]
    fn a_missing_playlist_is_final_and_a_dropped_line_is_not() {
        let missing = refused(librespot_core::Error::not_found("gone"));
        assert!(matches!(
            missing,
            Failure::Definitive(ApiError::Status { status: 404, .. })
        ));
        let private = refused(librespot_core::Error::permission_denied("private"));
        assert!(matches!(
            private,
            Failure::Definitive(ApiError::Status { status: 403, .. })
        ));
        let dropped = refused(librespot_core::Error::unavailable("offline"));
        assert!(matches!(dropped, Failure::Retry(_)));
        // Any other call's refusal is its own, not the playlist's.
        let elsewhere = Failure::from(librespot_core::Error::not_found("no such profile"));
        assert!(matches!(elsewhere, Failure::Retry(_)));
    }

    /// The Web API writes a snapshot id as the revision in standard base64
    /// without padding: 24 bytes, 32 characters, with `+` and `/`. Cache
    /// files written from either source carry the same string for an
    /// unchanged playlist, so the id here has to match that exactly.
    #[test]
    fn the_snapshot_is_written_as_the_web_api_writes_it() {
        // As the Web API wrote it for one playlist, and the session later
        // wrote it again for the same, unchanged playlist.
        let written = "AAAABn+T46sp6JrgGzA8MWmCMCN72SB2";
        let revision = base64::engine::general_purpose::STANDARD_NO_PAD
            .decode(written)
            .expect("standard alphabet, no padding");
        assert_eq!(revision.len(), 24, "a sequence number and a hash");
        assert_eq!(snapshot(&revision), written);
    }

    /// The rows are read from where the answer starts, and the total from
    /// the whole list, whatever window Spotify sent.
    #[test]
    fn rows_come_from_the_window_and_the_total_from_the_list() {
        let mut message = SelectedListContent::new();
        message.set_length(500);
        let contents = message.contents.mut_or_insert_default();
        contents.set_pos(100);
        for track in ["4uLU6hMCjMI75M1A2tKUQC", "7GhIk7Il098yCjg4BQjzvb"] {
            let mut item = Item::new();
            item.set_uri(format!("spotify:track:{track}"));
            contents.items.push(item);
        }
        let list = SessionPlaylist::parse(&message, &playlist_uri()).unwrap();
        assert_eq!(rows(&list, 100, 50).len(), 2);
        assert_eq!(rows(&list, 101, 50).len(), 1, "one row into the window");
        assert_eq!(total(&list), 500);
    }

    /// One request asks for each track and episode once, and for nothing
    /// Spotify has no details for.
    #[test]
    fn a_batch_asks_once_for_each_song_and_episode() {
        let uris = [
            SpotifyUri::from_uri(TRACK).unwrap(),
            SpotifyUri::from_uri(EPISODE).unwrap(),
            SpotifyUri::from_uri(TRACK).unwrap(),
            SpotifyUri::from_uri("spotify:local:Artist:Album:Song:180").unwrap(),
            SpotifyUri::from_uri("spotify:album:4uLU6hMCjMI75M1A2tKUQC").unwrap(),
        ];
        let (request, uris_asked) = batch(uris.iter());
        assert_eq!(uris_asked.len(), request.entity_request.len());
        let asked: Vec<(&str, ExtensionKind)> = request
            .entity_request
            .iter()
            .map(|entity| {
                (
                    entity.entity_uri.as_str(),
                    entity.query[0].extension_kind.enum_value().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            asked,
            [
                (TRACK, ExtensionKind::TRACK_V4),
                (EPISODE, ExtensionKind::EPISODE_V4)
            ]
        );
        assert!(batch([].iter()).1.is_empty());
    }

    /// One answer in Spotify's batch: the kind it is for, the URI, the code
    /// Spotify marks it with, and the bytes it carries, if any.
    fn answer(
        kind: ExtensionKind,
        uri: &str,
        status: i32,
        bytes: Option<Vec<u8>>,
    ) -> librespot_protocol::extended_metadata::EntityExtensionDataArray {
        use librespot_protocol::entity_extension_data::EntityExtensionData;
        use librespot_protocol::extended_metadata::EntityExtensionDataArray;
        let mut array = EntityExtensionDataArray::new();
        array.extension_kind = EnumOrUnknown::new(kind);
        let mut data = EntityExtensionData::new();
        data.entity_uri = uri.into();
        data.header.mut_or_insert_default().status_code = status;
        if let Some(bytes) = bytes {
            data.extension_data.mut_or_insert_default().value = bytes;
        }
        array.extension_data.push(data);
        array
    }

    fn track_bytes() -> Vec<u8> {
        let mut track = librespot_protocol::metadata::Track::new();
        track.set_gid(GID.to_vec());
        track.set_name("Never Gonna Give You Up".into());
        track.album.mut_or_insert_default().set_gid(vec![0x03; 16]);
        track.write_to_bytes().unwrap()
    }

    fn episode_bytes() -> Vec<u8> {
        let mut episode = librespot_protocol::metadata::Episode::new();
        episode.set_gid(vec![0x05; 16]);
        episode.set_name("Episode 1".into());
        episode.write_to_bytes().unwrap()
    }

    fn show_bytes(audiobook: bool) -> Vec<u8> {
        let mut show = librespot_protocol::metadata::Show::new();
        show.set_gid(vec![0x07; 16]);
        show.set_name("I, Robot".into());
        show.set_is_audiobook(audiobook);
        show.write_to_bytes().unwrap()
    }

    #[test]
    fn show_kinds_distinguish_known_podcasts_from_incomplete_metadata() {
        let book = "spotify:show:book";
        let podcast = "spotify:show:podcast";
        let answers = response([
            answer(ExtensionKind::SHOW_V4, book, 200, Some(show_bytes(true))),
            answer(ExtensionKind::SHOW_V4, podcast, 0, Some(show_bytes(false))),
            answer(ExtensionKind::SHOW_V4, "spotify:show:gone", 404, None),
            answer(
                ExtensionKind::SHOW_V4,
                "spotify:show:empty",
                200,
                Some(vec![]),
            ),
            answer(
                ExtensionKind::SHOW_V4,
                "spotify:show:broken",
                200,
                Some(vec![0xff]),
            ),
            answer(
                ExtensionKind::TRACK_V4,
                "spotify:show:odd",
                200,
                Some(show_bytes(true)),
            ),
        ]);
        assert_eq!(
            show_kinds_in(&answers),
            HashMap::from([(book.to_string(), true), (podcast.to_string(), false)])
        );

        let request = show_request(&[book.into(), "spotify:episode:chapter".into()]);
        assert_eq!(
            request.entity_request.len(),
            1,
            "only shows are asked about"
        );
        assert_eq!(request.entity_request[0].entity_uri, book);
    }

    fn asked(uris: &[&str]) -> BTreeSet<String> {
        let uris: Vec<_> = uris
            .iter()
            .map(|uri| SpotifyUri::from_uri(uri).unwrap())
            .collect();
        batch(uris.iter()).1
    }

    fn response(
        arrays: impl IntoIterator<
            Item = librespot_protocol::extended_metadata::EntityExtensionDataArray,
        >,
    ) -> BatchedExtensionResponse {
        let mut response = BatchedExtensionResponse::new();
        response.extended_metadata.extend(arrays);
        response
    }

    fn answers(
        asked: &BTreeSet<String>,
        response: BatchedExtensionResponse,
    ) -> Result<HashMap<String, PlayableItem>, Failure> {
        answers_tolerating(asked, &BTreeSet::new(), response)
    }

    /// Spotify's answer is read by URI and kind, whether it marks the batch
    /// and each answer with 200 or leaves them unmarked; a kind this does
    /// not read is passed over.
    #[test]
    fn an_answer_is_read_by_uri_and_kind() {
        let mut marked = answer(ExtensionKind::TRACK_V4, TRACK, 200, Some(track_bytes()));
        marked.header.mut_or_insert_default().provider_error_status = 200;
        let playables = answers(
            &asked(&[TRACK, EPISODE]),
            response([
                marked,
                answer(
                    ExtensionKind::ALBUM_V4,
                    "spotify:album:x",
                    200,
                    Some(track_bytes()),
                ),
                answer(ExtensionKind::EPISODE_V4, EPISODE, 0, Some(episode_bytes())),
            ]),
        )
        .unwrap();
        assert_eq!(
            playables.len(),
            2,
            "{:?}",
            playables.keys().collect::<Vec<_>>()
        );
        assert_eq!(
            playables.get(TRACK).map(PlayableItem::uri),
            Some(format!("spotify:track:{}", id_of(&GID)).as_str())
        );
        assert!(matches!(
            playables.get(EPISODE),
            Some(PlayableItem::Episode(_))
        ));
    }

    /// A song Spotify no longer has is a row without one, as the Web API
    /// shows it, and the rest of the page keeps its songs.
    #[test]
    fn a_song_spotify_no_longer_has_leaves_its_row_empty() {
        let gone = "spotify:track:0000000000000000000001";
        let playables = answers(
            &asked(&[TRACK, gone]),
            response([
                answer(ExtensionKind::TRACK_V4, TRACK, 200, Some(track_bytes())),
                answer(ExtensionKind::TRACK_V4, gone, 404, None),
            ]),
        )
        .unwrap();
        assert!(playables.contains_key(TRACK));
        assert!(!playables.contains_key(gone));
        let rows = [row(TRACK, "", 0), row(gone, "", 0)];
        let items: Vec<_> = rows.iter().map(|row| item(row, &playables)).collect();
        assert!(items[0].item.is_some());
        assert!(items[1].item.is_none(), "an empty row, not a dropped one");
    }

    /// A song Spotify withholds for legal reasons, an episode blocked in
    /// the account's country, is likewise a row without one: the Web API
    /// answers `null` for it, and a page that fell back there on its
    /// account would land on the shared app's quota at every open.
    #[test]
    fn a_song_spotify_withholds_leaves_its_row_empty() {
        let playables = answers(
            &asked(&[TRACK, EPISODE]),
            response([
                answer(ExtensionKind::TRACK_V4, TRACK, 200, Some(track_bytes())),
                answer(ExtensionKind::EPISODE_V4, EPISODE, 451, None),
            ]),
        )
        .unwrap();
        assert!(playables.contains_key(TRACK));
        assert!(!playables.contains_key(EPISODE));
        let rows = [row(TRACK, "", 0), row(EPISODE, "", 0)];
        let items: Vec<_> = rows.iter().map(|row| item(row, &playables)).collect();
        assert!(items[0].item.is_some());
        assert!(items[1].item.is_none(), "an empty row, not a retried page");
    }

    /// One bad answer fails the page, so it is asked for again rather than
    /// cached without the song: Spotify refusing the song for any reason
    /// other than not having it, its provider failing the whole batch,
    /// bytes that do not read as a song, and a song it never answered for.
    #[test]
    fn a_partly_failed_batch_is_retried_not_cached_with_empty_rows() {
        let good = || answer(ExtensionKind::TRACK_V4, TRACK, 200, Some(track_bytes()));
        let retried = |arrays: Vec<_>| {
            let failure = answers(&asked(&[TRACK, EPISODE]), response(arrays)).unwrap_err();
            assert!(matches!(failure, Failure::Retry(_)), "{failure:?}");
            failure
        };

        let refused = retried(vec![
            good(),
            answer(ExtensionKind::EPISODE_V4, EPISODE, 500, None),
        ]);
        assert!(format!("{refused:?}").contains("500"));

        let mut failed = answer(
            ExtensionKind::EPISODE_V4,
            EPISODE,
            200,
            Some(episode_bytes()),
        );
        failed.header.mut_or_insert_default().provider_error_status = 503;
        retried(vec![good(), failed]);

        retried(vec![
            good(),
            answer(
                ExtensionKind::EPISODE_V4,
                EPISODE,
                200,
                Some(b"not an episode".to_vec()),
            ),
        ]);
        retried(vec![
            good(),
            answer(ExtensionKind::EPISODE_V4, EPISODE, 200, None),
        ]);

        let unanswered = retried(vec![good()]);
        assert!(format!("{unanswered:?}").contains(EPISODE));
    }

    /// Bytes that are not the kind asked for read as nothing.
    #[test]
    fn bytes_of_the_wrong_kind_read_as_nothing() {
        assert!(playable(ExtensionKind::TRACK_V4, b"not a track").is_none());
        assert!(playable(ExtensionKind::ALBUM_V4, &track_bytes()).is_none());
    }

    #[test]
    fn a_station_lists_each_song_once_in_spotify_order() {
        use librespot_protocol::context::Context;
        use librespot_protocol::context_page::ContextPage;
        use librespot_protocol::context_track::ContextTrack;
        let by_uri = |uri: &str| ContextTrack {
            uri: Some(uri.into()),
            ..Default::default()
        };
        let context = Context {
            pages: vec![
                ContextPage {
                    tracks: vec![
                        by_uri("spotify:track:3JA9Jsuxr4xgHXEawAdCp4"),
                        ContextTrack {
                            gid: Some(vec![0; 16]),
                            ..Default::default()
                        },
                        by_uri("spotify:episode:3JA9Jsuxr4xgHXEawAdCp4"),
                        ContextTrack::default(),
                    ],
                    ..Default::default()
                },
                ContextPage {
                    tracks: vec![
                        by_uri("spotify:track:3JA9Jsuxr4xgHXEawAdCp4"),
                        by_uri("spotify:track:4uLU6hMCjMI75M1A2tKUQC"),
                    ],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let uris: Vec<String> = station_songs(&context)
            .iter()
            .map(SpotifyUri::to_uri)
            .collect();
        assert_eq!(
            uris,
            [
                "spotify:track:3JA9Jsuxr4xgHXEawAdCp4",
                "spotify:track:0000000000000000000000",
                "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
            ]
        );
    }

    const STATION_SEED_ID: &str = "3JA9Jsuxr4xgHXEawAdCp4";
    const STATION_SEED: &str = "spotify:track:3JA9Jsuxr4xgHXEawAdCp4";
    const STATION_OTHER: &str = "spotify:track:4uLU6hMCjMI75M1A2tKUQC";
    const STATION_THIRD: &str = "spotify:track:7GhIk7Il098yCjg4BQjzvb";

    fn station_context(uris: &[&str]) -> librespot_protocol::context::Context {
        use librespot_protocol::context::Context;
        use librespot_protocol::context_page::ContextPage;
        use librespot_protocol::context_track::ContextTrack;
        Context {
            pages: vec![ContextPage {
                tracks: uris
                    .iter()
                    .map(|uri| ContextTrack {
                        uri: Some((*uri).into()),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn normalized_station(station: &str, raw: &[&str]) -> Vec<String> {
        station_uris(station, &station_context(raw))
            .unwrap()
            .iter()
            .map(SpotifyUri::to_uri)
            .collect()
    }

    #[test]
    fn a_song_station_puts_its_seed_first_and_keeps_the_other_order() {
        let station = format!("spotify:station:track:{STATION_SEED_ID}");
        assert_eq!(
            normalized_station(&station, &[STATION_OTHER, STATION_THIRD]),
            [STATION_SEED, STATION_OTHER, STATION_THIRD]
        );
        assert_eq!(
            normalized_station(&station, &[STATION_SEED, STATION_OTHER, STATION_THIRD]),
            [STATION_SEED, STATION_OTHER, STATION_THIRD],
            "a seed already first stays there, exactly once"
        );
        assert_eq!(
            normalized_station(
                &station,
                &[STATION_OTHER, STATION_SEED, STATION_THIRD, STATION_SEED]
            ),
            [STATION_SEED, STATION_OTHER, STATION_THIRD],
            "a seed later in the mix moves to the front, exactly once"
        );
    }

    #[test]
    fn a_song_station_still_lists_repeated_other_songs_once() {
        let station = format!("spotify:station:track:{STATION_SEED_ID}");
        assert_eq!(
            normalized_station(
                &station,
                &[STATION_OTHER, STATION_SEED, STATION_OTHER, STATION_THIRD]
            ),
            [STATION_SEED, STATION_OTHER, STATION_THIRD]
        );
    }

    #[test]
    fn other_station_kinds_keep_spotifys_order() {
        for station in [
            "spotify:station:playlist:37i9dQZF1DXbIbVYph0Zr5",
            "spotify:station:album:4uLU6hMCjMI75M1A2tKUQC",
            "spotify:station:artist:4uLU6hMCjMI75M1A2tKUQC",
        ] {
            assert_eq!(
                normalized_station(station, &[STATION_OTHER, STATION_THIRD]),
                [STATION_OTHER, STATION_THIRD],
                "{station}"
            );
        }
    }

    #[test]
    fn an_invalid_song_seed_adds_nothing_and_panics_not() {
        let raw = [STATION_OTHER, STATION_THIRD];
        for station in [
            "spotify:station:track:xyz",
            "spotify:station:track:",
            "spotify:station:",
            "spotify:station:show:4uLU6hMCjMI75M1A2tKUQC",
            "not-a-station",
        ] {
            assert_eq!(normalized_station(station, &raw), raw, "{station}");
        }
    }

    #[test]
    fn an_empty_station_remains_an_error_even_for_a_song_seed() {
        let station = format!("spotify:station:track:{STATION_SEED_ID}");
        let error = station_uris(&station, &station_context(&[])).unwrap_err();
        assert_eq!(error.to_string(), "Spotify has no songs for this radio");
    }

    #[test]
    fn a_seed_without_metadata_leaves_the_usable_station_songs() {
        let station = format!("spotify:station:track:{STATION_SEED_ID}");
        let uris = station_uris(
            &station,
            &station_context(&[STATION_OTHER, STATION_SEED, STATION_THIRD]),
        )
        .unwrap();
        let mut found = HashMap::from([
            (
                STATION_OTHER.to_string(),
                PlayableItem::from(Track {
                    uri: STATION_OTHER.into(),
                    name: "Other".into(),
                    ..Default::default()
                }),
            ),
            (
                STATION_THIRD.to_string(),
                PlayableItem::from(Track {
                    uri: STATION_THIRD.into(),
                    name: "Third".into(),
                    ..Default::default()
                }),
            ),
        ]);
        assert_eq!(
            resolved_station(&uris, &found)
                .iter()
                .map(|track| track.uri.as_str())
                .collect::<Vec<_>>(),
            [STATION_OTHER, STATION_THIRD],
            "an unavailable seed is left out, not fabricated"
        );

        found.insert(
            STATION_SEED.to_string(),
            PlayableItem::from(Track {
                uri: STATION_SEED.into(),
                name: "Seed".into(),
                ..Default::default()
            }),
        );
        assert_eq!(
            resolved_station(&uris, &found)
                .iter()
                .map(|track| track.uri.as_str())
                .collect::<Vec<_>>(),
            [STATION_SEED, STATION_OTHER, STATION_THIRD]
        );
    }

    /// The seed joins the station's one metadata batch, but an answer Spotify
    /// cannot use for it leaves the rest of the mix usable rather than
    /// failing the page.
    #[test]
    fn an_unusable_seed_does_not_fail_the_rest_of_the_station() {
        let asked = asked(&[STATION_SEED, STATION_OTHER, STATION_THIRD]);
        let tolerated = BTreeSet::from([STATION_SEED.to_string()]);
        let other = || {
            answer(
                ExtensionKind::TRACK_V4,
                STATION_OTHER,
                200,
                Some(track_bytes()),
            )
        };
        let third = || {
            answer(
                ExtensionKind::TRACK_V4,
                STATION_THIRD,
                200,
                Some(track_bytes()),
            )
        };
        for seed_answer in [
            answer(
                ExtensionKind::TRACK_V4,
                STATION_SEED,
                200,
                Some(b"not a track".to_vec()),
            ),
            answer(ExtensionKind::TRACK_V4, STATION_SEED, 404, None),
            answer(ExtensionKind::TRACK_V4, STATION_SEED, 451, None),
            answer(ExtensionKind::TRACK_V4, STATION_SEED, 500, None),
        ] {
            let found = answers_tolerating(
                &asked,
                &tolerated,
                response([seed_answer, other(), third()]),
            )
            .expect("the usable station songs remain");
            assert_eq!(
                found.keys().cloned().collect::<BTreeSet<_>>(),
                BTreeSet::from([STATION_OTHER.to_string(), STATION_THIRD.to_string()]),
                "the seed is left out, not fabricated"
            );
        }

        // An unanswered seed is tolerated the same way.
        let found = answers_tolerating(&asked, &tolerated, response([other(), third()])).unwrap();
        assert_eq!(found.len(), 2);
    }

    /// Only the seed is tolerated. Another song's refusal, unreadable
    /// details, or missing answer still fails the station, as does a
    /// provider error over the whole batch.
    #[test]
    fn unusable_other_station_songs_and_batch_failures_still_fail() {
        let asked = asked(&[STATION_SEED, STATION_OTHER]);
        let tolerated = BTreeSet::from([STATION_SEED.to_string()]);
        let seed_answer = answer(ExtensionKind::TRACK_V4, STATION_SEED, 404, None);
        for other_answer in [
            answer(ExtensionKind::TRACK_V4, STATION_OTHER, 500, None),
            answer(
                ExtensionKind::TRACK_V4,
                STATION_OTHER,
                200,
                Some(b"not a track".to_vec()),
            ),
        ] {
            assert!(
                answers_tolerating(
                    &asked,
                    &tolerated,
                    response([seed_answer.clone(), other_answer]),
                )
                .is_err()
            );
        }
        assert!(
            answers_tolerating(&asked, &tolerated, response([seed_answer])).is_err(),
            "an unanswered other song"
        );

        let mut failed_batch = answer(
            ExtensionKind::TRACK_V4,
            STATION_OTHER,
            200,
            Some(track_bytes()),
        );
        failed_batch
            .header
            .mut_or_insert_default()
            .provider_error_status = 500;
        assert!(
            answers_tolerating(&asked, &tolerated, response([failed_batch])).is_err(),
            "a provider error over the batch"
        );
    }

    /// A rootlist row and the details Spotify decorates it with.
    fn listed(uri: &str, decorate: impl FnOnce(&mut MetaItem)) -> (Item, MetaItem) {
        let mut item = Item::new();
        item.set_uri(uri.into());
        let mut meta = MetaItem::new();
        decorate(&mut meta);
        (item, meta)
    }

    fn rootlist_page(rows: Vec<(Item, MetaItem)>) -> ListItems {
        let mut page = ListItems::new();
        for (item, meta) in rows {
            page.items.push(item);
            page.meta_items.push(meta);
        }
        page
    }

    fn rootlist_answer(length: Option<i32>, contents: Option<ListItems>) -> SelectedListContent {
        let mut response = SelectedListContent::new();
        if let Some(length) = length {
            response.set_length(length);
        }
        if let Some(contents) = contents {
            response.contents = protobuf::MessageField::some(contents);
        }
        response
    }

    fn rootlist_contents(rows: usize, truncated: bool) -> ListItems {
        let mut contents = ListItems::new();
        contents.set_truncated(truncated);
        contents.items = (0..rows).map(|_| Item::new()).collect();
        contents
    }

    /// An answer that leaves rows out while saying some remain is retried,
    /// not taken as the whole list; one with no rows left ends the read,
    /// and so does a present empty page, the empty library's answer.
    #[test]
    fn a_rootlist_answer_missing_rows_it_owes_is_an_error() {
        let page =
            |length, contents, from| rootlist_answer_page(rootlist_answer(length, contents), from);

        assert!(
            page(Some(700), None, 500).is_err(),
            "no page with rows left"
        );
        assert!(page(Some(500), None, 500).unwrap().is_none(), "none left");
        assert!(page(None, None, 0).unwrap().is_none(), "no length at all");
        assert!(
            page(Some(700), Some(rootlist_contents(0, true)), 500).is_err(),
            "an empty page cut short"
        );

        let (empty, more) = page(Some(0), Some(rootlist_contents(0, false)), 0)
            .unwrap()
            .unwrap();
        assert!(empty.items.is_empty());
        assert!(!more);

        let (first, more) = page(Some(700), Some(rootlist_contents(500, true)), 0)
            .unwrap()
            .unwrap();
        assert_eq!(first.items.len(), 500);
        assert!(more);
        let (last, more) = page(Some(700), Some(rootlist_contents(200, false)), 500)
            .unwrap()
            .unwrap();
        assert_eq!(last.items.len(), 200);
        assert!(!more);
    }

    /// The rootlist's playlists become the library's rows in Spotify's
    /// order, Spotify's own among them, with the name, cover, owner, song
    /// count, snapshot, and public flag the Web API's list would carry.
    /// Folder markers, and playlists Spotify says are gone, are not rows.
    #[test]
    fn the_rootlist_becomes_the_playlist_library() {
        let mine = listed("spotify:playlist:mine", |meta| {
            meta.set_owner_username("me".into());
            meta.set_length(12);
            meta.set_revision(vec![1, 2, 3]);
            let attributes = meta.attributes.mut_or_insert_default();
            attributes.set_name("Road trip".into());
            attributes.set_description("Loud".into());
            let mut picture = librespot_protocol::playlist4_external::PictureSize::new();
            picture.set_target_name("default".into());
            picture.set_url("spotify:image:ab67".into());
            attributes.picture_size.push(picture);
        });
        let (mut item, meta) = listed("spotify:playlist:daily", |meta| {
            meta.set_owner_username("spotify".into());
            meta.set_status_code(200);
            meta.attributes
                .mut_or_insert_default()
                .set_name("Daily Mix 1".into());
        });
        item.attributes.mut_or_insert_default().set_public(false);
        let gone = listed("spotify:playlist:gone", |meta| {
            meta.set_status_code(404);
            meta.attributes
                .mut_or_insert_default()
                .set_name("Gone".into());
        });
        let pages = [
            rootlist_page(vec![
                listed("spotify:start-group:f1:Mixes", |_| {}),
                (item, meta),
                listed("spotify:end-group:f1", |_| {}),
            ]),
            rootlist_page(vec![gone, mine]),
        ];
        let Ok(rows) = library_rows(&pages) else {
            panic!("expected the library");
        };
        let ids: Vec<_> = rows.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(ids, ["daily", "mine"]);

        let daily = &rows[0];
        assert_eq!(daily.name, "Daily Mix 1");
        assert_eq!(daily.uri, "spotify:playlist:daily");
        assert_eq!(daily.owner.id.as_deref(), Some("spotify"));
        assert_eq!(daily.owner_name(), "Spotify");
        assert_eq!(daily.public, Some(false));
        assert_eq!(daily.items_count, None, "no length given");

        let mine = &rows[1];
        assert_eq!(mine.name, "Road trip");
        assert_eq!(mine.description.as_deref(), Some("Loud"));
        assert_eq!(mine.owner.uri.as_deref(), Some("spotify:user:me"));
        assert_eq!(mine.track_total(), 12);
        assert_eq!(mine.public, None, "unknown, not private");
        assert_eq!(mine.snapshot_id.as_deref(), Some("AQID"));
        assert_eq!(mine.images.len(), 1);
        assert_eq!(mine.images[0].url, "https://i.scdn.co/image/ab67");
        assert_eq!(mine.images[0].width, Some(300));
    }

    /// A page whose rows came without their details would list nameless
    /// playlists, so the Web API is asked instead.
    #[test]
    fn an_undecorated_rootlist_page_is_left_to_the_web_api() {
        let mut page = rootlist_page(vec![listed("spotify:playlist:a", |_| {})]);
        let mut bare = Item::new();
        bare.set_uri("spotify:playlist:b".into());
        page.items.push(bare);
        assert!(matches!(library_rows(&[page]), Err(Failure::Retry(_))));
        assert!(matches!(library_rows(&[]), Ok(rows) if rows.is_empty()));
    }

    /// #779: a hidden song is the song and its playlist; one shown again
    /// is the same item marked removed.
    #[test]
    fn hiding_writes_the_song_and_its_playlist() {
        use librespot_protocol::collection2v2::{ItemProvider, item_data};
        let hide = hidden_item(
            "spotify:playlist:dw",
            "spotify:track:t",
            true,
            1_792_000_000,
        );
        assert_eq!(hide.uri, "spotify:track:t");
        assert_eq!(hide.context_uri.as_deref(), Some("spotify:playlist:dw"));
        assert!(!hide.is_removed);
        assert_eq!(hide.added_at, 1_792_000_000);
        assert!(matches!(
            &hide.item_data.data,
            Some(item_data::Data::PlayContextBansItemData(data))
                if data.item_provider.enum_value() == Ok(ItemProvider::PROVIDER_CONTEXT)
        ));
        let show = hidden_item("spotify:playlist:dw", "spotify:track:t", false, 1);
        assert!(show.is_removed);

        let removed = librespot_protocol::collection2v2::CollectionItem {
            is_removed: true,
            ..hide.clone()
        };
        let no_playlist = librespot_protocol::collection2v2::CollectionItem {
            context_uri: None,
            ..hide.clone()
        };
        let pairs: Vec<_> = hidden_pairs(&[hide, removed, no_playlist]).collect();
        assert_eq!(
            pairs,
            [(
                "spotify:playlist:dw".to_string(),
                "spotify:track:t".to_string()
            )]
        );
    }

    /// The live feed keeps each friend's latest song, newest first, says
    /// who is playing now, and reads an artist's Popular list as the artist.
    #[test]
    fn the_live_feed_reads_each_friends_latest_song() {
        let json = serde_json::json!({"entities": [
            {"followEntity": {"uri": "spotify:user:a", "activity": {
                "entityUri": "spotify:track:1", "isPlaying": false,
                "contextUri": "spotify:playlist:p", "timestamp": "2026-10-14T17:00:00Z"}}},
            {"userEntity": {"uri": "spotify:user:b", "activity": {
                "entityUri": "spotify:track:2", "isPlaying": true,
                "contextUri": "spotify:list:popular-release-segments-main-roles:artist_X",
                "timestamp": "2026-10-14T17:30:00Z"}}},
            {"followEntity": {"uri": "spotify:user:a", "activity": {
                "entityUri": "spotify:track:3", "contextUri": "spotify:track:3",
                "timestamp": "2026-10-14T17:10:00Z"}}},
            {"followEntity": {"uri": "spotify:user:c", "activity": {
                "entityUri": "spotify:episode:4", "timestamp": "2026-10-14T17:20:00Z"}}},
            {"followEntity": {"uri": "spotify:artist:d"}},
        ]});
        let live = live_from_json(&json).unwrap();
        assert_eq!(live.len(), 2);
        assert_eq!(live[0].user_uri, "spotify:user:b");
        assert!(live[0].playing);
        assert_eq!(live[0].context_uri.as_deref(), Some("spotify:artist:X"));
        assert_eq!(live[1].track_uri, "spotify:track:3");
        assert!(!live[1].playing);
        assert_eq!(live[1].context_uri.as_deref(), Some("spotify:track:3"));
        assert!(live_from_json(&serde_json::json!({})).is_err());
    }

    /// The buddy list reads newest first, and an entry without a user or a
    /// track is skipped rather than shown blank.
    #[test]
    fn friend_activity_reads_newest_first_and_skips_incomplete_entries() {
        let json = serde_json::json!({"friends": [
            {"timestamp": 1000, "user": {"uri": "spotify:user:a", "name": "Ann"},
             "track": {"uri": "spotify:track:1", "name": "Old", "imageUrl": "http://i.scdn.co/image/x",
                       "artist": {"uri": "spotify:artist:1", "name": "Band"},
                       "album": {"uri": "spotify:album:1", "name": "Record"},
                       "context": {"uri": "spotify:playlist:p", "name": "Mix", "index": 0}}},
            {"timestamp": 2000, "user": {"uri": "spotify:user:b", "name": ""},
             "track": {"uri": "spotify:track:2", "name": "New"}},
            {"timestamp": 3000, "user": {"uri": "spotify:user:c", "name": "Cy"}},
        ]});
        let friends = friends_from_json(&json);
        assert_eq!(friends.len(), 2);
        assert_eq!(friends[0].track_name, "New");
        assert_eq!(friends[0].user_name, "spotify:user:b");
        assert_eq!(friends[0].context_uri, None);
        assert_eq!(friends[1].user_name, "Ann");
        assert_eq!(friends[1].artist_name, "Band");
        assert_eq!(friends[1].artist_uri.as_deref(), Some("spotify:artist:1"));
        assert_eq!(friends[1].album_uri.as_deref(), Some("spotify:album:1"));
        assert_eq!(friends[0].album_uri, None);
        assert_eq!(friends[1].context_name.as_deref(), Some("Mix"));
        assert!(friends_from_json(&serde_json::json!({})).is_empty());
    }
}

#[cfg(test)]
#[path = "live_catalog.rs"]
mod live_catalog;
