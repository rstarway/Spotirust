//! Spotify links as they arrive from outside: the desktop's URL handler,
//! the command line, and a second launch handing one to the running
//! instance.
//!
//! Direct links become canonical Spotify URIs. Short share links retain
//! only the host and code until the user opens them.

pub(crate) mod short;

use crate::model::SearchFilter;

const SEARCH_TABS: &[(&str, SearchFilter)] = &[
    ("tracks", SearchFilter::Songs),
    ("artists", SearchFilter::Artists),
    ("albums", SearchFilter::Albums),
    ("playlists", SearchFilter::Playlists),
    ("podcasts", SearchFilter::Podcasts),
    ("episodes", SearchFilter::Episodes),
];

/// An explicit navigation target. Short links require a lookup after submission.
pub fn navigation_target(text: &str) -> Option<String> {
    parse(text).or_else(|| short::normalize(text))
}

/// Check before stripping referral parameters. Otherwise a second URL
/// following "?si=..." silently becomes part of the discarded suffix.
pub(crate) fn multiple_pasted_links(text: &str) -> bool {
    if !text.contains(':') || !text.contains(char::is_whitespace) {
        return false;
    }
    let text = text.trim();
    if strip_scheme(text, "spotify:search:").is_some()
        || (text.starts_with('[') && pasted_target(text).is_some())
    {
        // A search URI may contain a literal URL. A single Markdown
        // destination can also have arbitrary words in its label.
        return false;
    }
    text.split_whitespace()
        .filter(|part| {
            if !part.contains(':') {
                return false;
            }
            // A multi-word Markdown label can span several tokens.
            let url = part
                .strip_suffix(')')
                .and_then(|s| s.split_once("]("))
                .map_or(*part, |(_, url)| url);
            pasted_target(url).is_some()
        })
        .nth(1)
        .is_some()
}

/// Discord can copy a link with its Markdown formatting. Only unwrap a
/// single, complete link in an input field. OS and IPC arguments retain
/// their normal syntax, and the label never determines the destination.
pub(crate) fn pasted_target(text: &str) -> Option<String> {
    let text = text.trim();
    let url = if let Some(inner) = text.strip_prefix('<') {
        inner.strip_suffix('>')?
    } else if let Some(inner) = text.strip_prefix('[') {
        let (label, url) = inner.strip_suffix(')')?.split_once("](")?;
        if label.contains(['[', ']', '\r', '\n']) {
            return None;
        }
        url
    } else {
        return navigation_target(text);
    };
    if url.contains(['<', '>', '(', ')', '[', ']'])
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    navigation_target(url)
}

/// Resource pages. Search links carry text instead of a resource id.
const KINDS: [&str; 7] = [
    "track",
    "album",
    "artist",
    "playlist",
    "show",
    "episode",
    "prerelease",
];

/// The canonical form of a context URI Spotify reports as playing.
/// Personalized playlists report their context with the owner embedded,
/// `spotify:user:NAME:playlist:ID`, while the app's models hold the plain
/// `spotify:playlist:ID`; strict comparisons need the one shape.
pub fn canonical_context_uri(uri: &str) -> String {
    if let Some(rest) = uri.strip_prefix("spotify:user:") {
        // The collection context reports the account id raw, while the app compares
        // it against the encoded URI it plays. Return the encoded form so both match.
        if let Some(name) = rest.strip_suffix(":collection")
            && !name.is_empty()
            && !name.contains(':')
        {
            let decoded = percent_encoding::percent_decode_str(name).decode_utf8_lossy();
            return liked_songs_uri(&decoded);
        }
        const PLAYLIST: &str = ":playlist:";
        if let Some(at) = rest.find(PLAYLIST) {
            let id = &rest[at + PLAYLIST.len()..];
            if !id.is_empty() && !id.contains(':') {
                return format!("spotify:playlist:{id}");
            }
        }
    }
    uri.to_owned()
}

/// The `spotify:user:<id>:collection` URI of an account's Liked Songs.
///
/// Spotify expects the user id percent-encoded in a context URI: an account
/// whose id has an accent, such as `zoé`, must be sent as `zo%C3%A9`, or the
/// Web API answers 400 `Invalid context uri` and the collection will not play.
/// Unreserved characters stay as they are, so an alphanumeric id is unchanged.
pub fn liked_songs_uri(user_id: &str) -> String {
    let id = encoded_user_id(user_id);
    format!("spotify:user:{id}:collection")
}

pub(crate) fn encoded_user_id(user_id: &str) -> std::borrow::Cow<'_, str> {
    const USER_ID: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'~');
    percent_encoding::utf8_percent_encode(user_id, USER_ID).into()
}

// A browser may change the case of the scheme. Keep the payload byte-for-byte.
fn strip_scheme<'a>(input: &'a str, prefix: &str) -> Option<&'a str> {
    let (scheme, rest) = input.split_at_checked(prefix.len())?;
    scheme.eq_ignore_ascii_case(prefix).then_some(rest)
}

fn web_address(input: &str) -> Option<&str> {
    strip_scheme(input, "https://").or_else(|| strip_scheme(input, "http://"))
}

/// The canonical Spotify URI behind `text`, or `None` when it is
/// not a link to a track, album, artist, playlist, show, episode, prerelease, or search.
///
/// Filtered searches keep the URL form so a literal slash in a text query
/// cannot become a tab when the link is forwarded to another instance.
/// Accepted: `spotify:track:ID`, the old `spotify:user:NAME:playlist:ID`,
/// `spotify://track/ID`, and `https://open.spotify.com/track/ID` with or
/// without a locale segment (`/intl-de/`), a query string, or the old
/// `/user/NAME/playlist/ID` shape.
pub fn parse(text: &str) -> Option<String> {
    if let Some((query, filter)) = search_destination(text) {
        let encoded =
            percent_encoding::utf8_percent_encode(&query, percent_encoding::NON_ALPHANUMERIC);
        return Some(match SEARCH_TABS.iter().find(|(_, tab)| *tab == filter) {
            Some((tab, _)) => format!("spotify://search/{encoded}/{tab}"),
            None => format!("spotify:search:{encoded}"),
        });
    }
    let text = text.trim();
    let mut segments: Vec<&str> = if let Some(rest) = strip_scheme(text, "spotify://") {
        // The URL shape of the URI: `spotify://track/ID`, or the web
        // address with its scheme swapped.
        let mut segments = path_segments(rest);
        if segments.first().is_some_and(|host| is_web_host(host)) {
            segments.remove(0);
        }
        segments
    } else if let Some(rest) = strip_scheme(text, "spotify:") {
        rest.split(['?', '#'])
            .next()?
            .split(':')
            .filter(|part| !part.is_empty())
            .collect()
    } else {
        let rest = web_address(text)?;
        let mut segments = path_segments(rest);
        if !segments.first().is_some_and(|host| is_web_host(host)) {
            return None;
        }
        segments.remove(0);
        segments
    };
    // The web address may start with a locale: open.spotify.com/intl-de/…
    if segments
        .first()
        .is_some_and(|first| first.starts_with("intl-"))
    {
        segments.remove(0);
    }
    if segments.first() == Some(&"embed") {
        segments.remove(0);
    }
    // Older links may carry an owner after the locale prefix.
    if segments.len() >= 4 && segments[0] == "user" && segments[2] == "playlist" {
        segments.drain(..2);
    }
    if matches!(segments.as_slice(), ["collection", "tracks"]) {
        return Some("spotify:collection:tracks".into());
    }
    if let ["user", id] = segments.as_slice() {
        let id = percent_encoding::percent_decode_str(id)
            .decode_utf8()
            .ok()?;
        return user_id(&id).then(|| format!("spotify:user:{id}"));
    }
    // A nested web page (for example an artist's discography) is not
    // equivalent to its parent. Leave unsupported pages in the browser.
    if web_address(text).is_some() && segments.len() != 2 {
        return None;
    }
    let [kind, id, ..] = segments.as_slice() else {
        return None;
    };
    let kind = kind.to_ascii_lowercase();
    if !KINDS.contains(&kind.as_str()) || !is_id(id) {
        return None;
    }
    Some(format!("spotify:{kind}:{id}"))
}

/// Decodes a search link once. A path's `+` is literal, not a form-encoded
/// space. Canonical links encode the whole query so delimiters and Unicode
/// survive command-line, D-Bus, Apple Event and line-based socket delivery.
pub fn search_query(text: &str) -> Option<String> {
    search_destination(text).map(|(query, _)| query)
}

pub(crate) fn search_destination(text: &str) -> Option<(String, SearchFilter)> {
    let mut filter = SearchFilter::All;
    let text = text.trim();
    let encoded =
        if let Some(rest) = strip_scheme(text, "spotify:").filter(|rest| !rest.starts_with("//")) {
            let (kind, query) = rest.split_once(':')?;
            if !kind.eq_ignore_ascii_case("search") {
                return None;
            }
            query
        } else {
            let path = if let Some(rest) = strip_scheme(text, "spotify://") {
                match rest.split_once('/') {
                    Some((host, path)) if is_web_host(host) => path,
                    _ => rest,
                }
            } else {
                let rest = web_address(text)?;
                let (host, path) = rest.split_once('/')?;
                if !is_web_host(host) {
                    return None;
                }
                path
            };
            let path = &path[..path.find(['?', '#']).unwrap_or(path.len())];
            let path = if path.starts_with("intl-") {
                path.split_once('/')?.1
            } else {
                path
            };
            let (kind, query) = path.split_once('/').unwrap_or((path, ""));
            if !kind.eq_ignore_ascii_case("search") {
                return None;
            }
            // Split before decoding so AC%2FDC and literal %2Ftracks stay intact.
            let path = query.trim_end_matches('/');
            if let Some((term, suffix)) = path.rsplit_once('/')
                && !term.is_empty()
                && let Some((_, tab)) = SEARCH_TABS.iter().find(|(name, _)| *name == suffix)
            {
                filter = *tab;
                term
            } else {
                path
            }
        };
    let query = percent_encoding::percent_decode_str(encoded)
        .decode_utf8()
        .ok()?;
    (!query.chars().any(char::is_control)).then(|| (query.into_owned(), filter))
}

/// The path of a web address split at slashes, its query and fragment
/// dropped, empty segments (a trailing slash) with them.
fn path_segments(rest: &str) -> Vec<&str> {
    let end = rest.find(['?', '#']).unwrap_or(rest.len());
    rest[..end]
        .split('/')
        .filter(|part| !part.is_empty())
        .collect()
}

fn is_web_host(host: &str) -> bool {
    matches!(
        host.to_ascii_lowercase().as_str(),
        "open.spotify.com" | "play.spotify.com"
    )
}

/// Decode the profile segment once. Context URIs with an owner are
/// playlists or collections, never links to the owner.
pub(crate) fn profile_id(uri: &str) -> Option<std::borrow::Cow<'_, str>> {
    let segment = uri.strip_prefix("spotify:user:")?;
    let id = percent_encoding::percent_decode_str(segment)
        .decode_utf8()
        .ok()?;
    user_id(&id).then_some(id)
}

pub(crate) fn user_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !matches!(id, "." | "..")
        && id
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '~'))
}

/// Spotify ids are base62; anything else on a link is not one, whatever
/// hands it over.
pub(crate) fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_uris_reject_contexts_and_decode_names_once() {
        for uri in ["spotify:user:Zoé~3", "spotify:user:Zo%C3%A9~3"] {
            assert_eq!(profile_id(uri).as_deref(), Some("Zoé~3"));
        }
        for uri in [
            "spotify:user:",
            "spotify:artist:Ana",
            "spotify:user:Ana:collection",
            "spotify:user:Ana:playlist:1",
            "spotify:user:%252F",
            "spotify:user:%FF",
            "spotify:user:a%3Ab",
        ] {
            assert!(profile_id(uri).is_none());
        }
    }

    #[test]
    fn legacy_profile_links_decode_once_and_stay_in_one_path_segment() {
        for input in [
            "spotify:user:zoé~3",
            "https://open.spotify.com/user/zo%C3%A9~3",
        ] {
            assert_eq!(parse(input).as_deref(), Some("spotify:user:zoé~3"));
        }
        assert_eq!(encoded_user_id("zoé~3"), "zo%C3%A9~3");
        for bad in [
            "%2F", "%2e%2E", "%252F", "%00", "%23", "%5c", "%3F", "a%3Ab", "%FF",
        ] {
            assert_eq!(parse(&format!("https://open.spotify.com/user/{bad}")), None);
        }
    }

    #[test]
    fn liked_songs_uri_percent_encodes_a_non_ascii_user_id() {
        // #given / #when / #then
        assert_eq!(liked_songs_uri("zoé"), "spotify:user:zo%C3%A9:collection");
        // Unreserved characters stay readable
        assert_eq!(
            liked_songs_uri("user.name-1_2~3"),
            "spotify:user:user.name-1_2~3:collection"
        );
        // A plain alphanumeric id is byte-for-byte unchanged
        assert_eq!(liked_songs_uri("demo"), "spotify:user:demo:collection");
        assert_eq!(liked_songs_uri("a b"), "spotify:user:a%20b:collection");
    }

    #[test]
    fn a_reported_collection_context_canonicalizes_to_the_encoded_uri() {
        // #given / #when / #then
        assert_eq!(
            canonical_context_uri("spotify:user:zoé:collection"),
            "spotify:user:zo%C3%A9:collection"
        );
        assert_eq!(
            canonical_context_uri("spotify:user:zo%C3%A9:collection"),
            "spotify:user:zo%C3%A9:collection"
        );
        assert_eq!(
            canonical_context_uri("spotify:user:demo:collection"),
            "spotify:user:demo:collection"
        );
        // Playlist contexts keep their existing canonical form
        assert_eq!(
            canonical_context_uri("spotify:user:carmine:playlist:37i9dQZF1DXcBWIGoYBM5M"),
            "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M"
        );
    }

    #[test]
    fn prerelease_web_and_protocol_links_keep_the_prerelease_id() {
        for link in [
            "spotify:prerelease:0kRaNkRxpO16BjxJU0IQAL",
            "spotify://prerelease/0kRaNkRxpO16BjxJU0IQAL",
            "https://open.spotify.com/prerelease/0kRaNkRxpO16BjxJU0IQAL?si=ignored&go=1",
            "https://open.spotify.com/intl-ru/prerelease/0kRaNkRxpO16BjxJU0IQAL",
        ] {
            assert_eq!(
                parse(link).as_deref(),
                Some("spotify:prerelease:0kRaNkRxpO16BjxJU0IQAL")
            );
        }
        assert!(parse("https://open.spotify.com/prerelease/invalid-id").is_none());
    }

    #[test]
    fn pasted_chat_links_require_one_complete_destination() {
        for text in [
            " <https://open.spotify.com/intl-ru/playlist/AbC123?si=shared> ",
            "[Плейлист на вечер](https://open.spotify.com/playlist/AbC123)",
            "[Mix](spotify:playlist:AbC123)",
        ] {
            assert_eq!(
                pasted_target(text).as_deref(),
                Some("spotify:playlist:AbC123")
            );
            assert!(navigation_target(text).is_none());
        }
        assert_eq!(
            pasted_target("[Mix](https://spotify.link/AbC123?si=shared)").as_deref(),
            Some("https://spotify.link/AbC123")
        );
        for text in [
            "[https://open.spotify.com/playlist/P](https://example.org)",
            "<https://open.spotify.com/playlist/P?si=one> <spotify:track:T>",
            "[one](https://open.spotify.com/playlist/P?si=1)[two](spotify:track:T)",
            "[Mix](https://open.spotify.com/playlist/P) more",
            "listen to <spotify:track:T>",
            "<spotify:track:T",
            "[Mix](https://open.spotify.com/playlist/P?si=one\ntwo)",
        ] {
            assert!(pasted_target(text).is_none(), "{text}");
        }
    }

    /// Every shape Spotify's own apps and site hand out lands on the one
    /// URI the app navigates by.
    #[test]
    fn shared_links_survive_protocol_and_instance_handoff() {
        for (link, uri) in [
            (
                "spotify:playlist:AbC123?si=shared",
                "spotify:playlist:AbC123",
            ),
            (
                "https://open.spotify.com/intl-ru/user/me/playlist/AbC123?si=1",
                "spotify:playlist:AbC123",
            ),
            (
                "https://open.spotify.com/embed/track/AbC123?utm_source=generator",
                "spotify:track:AbC123",
            ),
            (
                "https://open.spotify.com/collection/tracks",
                "spotify:collection:tracks",
            ),
        ] {
            assert_eq!(parse(link).as_deref(), Some(uri));
            assert_eq!(parse(uri).as_deref(), Some(uri));
        }
    }

    #[test]
    fn every_link_shape_becomes_the_one_uri() {
        // #given / #when / #then
        for (link, uri) in [
            (
                "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
                "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
            ),
            (
                "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
                "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
            ),
            (
                "spotify:user:carmine:playlist:37i9dQZF1DXcBWIGoYBM5M",
                "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
            ),
            (
                "spotify://album/1DFixLWuPkv3KT3TnV35m3",
                "spotify:album:1DFixLWuPkv3KT3TnV35m3",
            ),
            (
                "spotify://open.spotify.com/artist/4Z8W4fKeB5YxbusRsdQVPb",
                "spotify:artist:4Z8W4fKeB5YxbusRsdQVPb",
            ),
            (
                "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC",
                "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
            ),
            (
                "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=abc123&nd=1",
                "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
            ),
            (
                "https://open.spotify.com/intl-it/album/1DFixLWuPkv3KT3TnV35m3/",
                "spotify:album:1DFixLWuPkv3KT3TnV35m3",
            ),
            (
                "https://open.spotify.com/user/carmine/playlist/37i9dQZF1DXcBWIGoYBM5M",
                "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
            ),
            (
                "http://play.spotify.com/show/4rOoJ6Egrf8K2IrywzwOMk",
                "spotify:show:4rOoJ6Egrf8K2IrywzwOMk",
            ),
            (
                "https://OPEN.SPOTIFY.COM/episode/512ojhOuo1ktJprKbVcKyQ#top",
                "spotify:episode:512ojhOuo1ktJprKbVcKyQ",
            ),
            (
                "  spotify:Artist:4Z8W4fKeB5YxbusRsdQVPb\n",
                "spotify:artist:4Z8W4fKeB5YxbusRsdQVPb",
            ),
        ] {
            assert_eq!(parse(link).as_deref(), Some(uri), "{link}");
        }
    }

    #[test]
    fn scheme_case_does_not_change_ids_or_share_codes() {
        for input in [
            "SPOTIFY:playlist:AbC123",
            "Spotify://playlist/AbC123",
            "Https://OPEN.SPOTIFY.COM/intl-fr/playlist/AbC123?si=shared",
            "HTTP://play.spotify.com/playlist/AbC123",
        ] {
            assert_eq!(
                navigation_target(input).as_deref(),
                Some("spotify:playlist:AbC123")
            );
        }
        assert_eq!(
            pasted_target("[Mix](HTTPS://SPOTI.FI/AbC123?si=test)").as_deref(),
            Some("https://spoti.fi/AbC123")
        );
        for other in [
            "HTTP://spoti.fi/AbC123",
            "HTTPS://example.org/playlist/AbC123",
            "музыка 🎵",
        ] {
            assert!(navigation_target(other).is_none());
        }
    }

    #[test]
    fn profile_links_open_the_owner_without_changing_legacy_playlist_links() {
        for address in [
            "spotify:user:alice-id",
            "https://open.spotify.com/user/alice-id?si=test",
        ] {
            let uri = navigation_target(address).unwrap();
            let page = crate::model::Page::User("alice-id".into());
            assert_eq!(crate::model::Page::from_uri(&uri), Some(page.clone()));
            assert_eq!(crate::model::Page::decode(&page.encode()), Some(page));
        }
    }

    /// What is not a page here, or not Spotify's at all, is refused rather
    /// than guessed at.
    #[test]
    fn what_is_not_a_page_is_refused() {
        // #given / #when / #then
        for link in [
            "",
            "spotify:",
            "spotify:track",
            "spotify:track:",
            "spotify:user:..",
            "spotify:search:bad%0Aquery",
            "spotify:station:track:4uLU6hMCjMI75M1A2tKUQC",
            "spotify:local:Artist:Album:Song:180",
            "spotify:track:4uLU6hMCjMI75M1A2tKUQC/../etc",
            "spotify:track:a b",
            "https://example.com/track/4uLU6hMCjMI75M1A2tKUQC",
            "https://open.spotify.com/",
            "https://open.spotify.com/user/%2F",
            "https://open.spotify.com/intl-it/",
            "file:///etc/passwd",
            "4uLU6hMCjMI75M1A2tKUQC",
        ] {
            assert_eq!(parse(link), None, "{link:?}");
        }
        let long = format!("spotify:track:{}", "x".repeat(65));
        assert_eq!(parse(&long), None);
    }

    #[test]
    fn search_tabs_survive_handoff_without_changing_literal_slashes() {
        for &(tab, filter) in SEARCH_TABS {
            let url = format!("https://open.spotify.com/intl-ru/search/AC%2FDC/{tab}/?si=test");
            let canonical = parse(&url).unwrap();
            assert_eq!(parse(&canonical).as_ref(), Some(&canonical));
            assert_eq!(
                search_destination(&canonical),
                Some(("AC/DC".into(), filter))
            );
        }
        for link in [
            "spotify:search:my/tracks",
            "https://open.spotify.com/search/my%2Ftracks",
        ] {
            assert_eq!(
                search_destination(&parse(link).unwrap()),
                Some(("my/tracks".into(), SearchFilter::All))
            );
        }
        assert_eq!(
            search_query("https://open.spotify.com/search/AC/DC/").as_deref(),
            Some("AC/DC")
        );
    }

    #[test]
    fn search_links_preserve_the_query_across_normalization_and_delivery() {
        for (link, query) in [
            (
                "https://open.spotify.com/search/here%20comes%20the%20sun",
                "here comes the sun",
            ),
            (
                "https://open.spotify.com/intl-de/search/artist%3ABj%C3%B6rk?si=share#top",
                "artist:Björk",
            ),
            (
                "spotify:search:artist:Radiohead year:1997",
                "artist:Radiohead year:1997",
            ),
            ("spotify://search/%E6%9D%B1%E4%BA%AC", "東京"),
            ("spotify://open.spotify.com/search/AC%2FDC", "AC/DC"),
            ("http://play.spotify.com/search/C%2B%2B+100%25", "C+++100%"),
            ("SPOTIFY:search:AC%2FDC", "AC/DC"),
            ("Spotify://search/Bj%C3%B6rk", "Björk"),
            ("HTTPS://OPEN.SPOTIFY.COM/search/AbC", "AbC"),
            ("spotify:search:%2520", "%20"),
            ("https://open.spotify.com/search", ""),
            ("https://open.spotify.com/search/", ""),
            ("spotify:search:", ""),
        ] {
            assert_eq!(search_query(link).as_deref(), Some(query), "{link}");
            let canonical = parse(link).unwrap();
            assert_eq!(search_query(&canonical).as_deref(), Some(query));
            assert_eq!(parse(&canonical).as_ref(), Some(&canonical));
            assert!(canonical.is_ascii() && !canonical.contains(['\n', ' ']));
        }
        for invalid in [
            "https://example.com/search/song",
            "https://open.spotify.com.evil/search/song",
            "https://user@open.spotify.com/search/song",
            "file:///search/song",
            "spotify:search:bad%FFutf8",
            "https://open.spotify.com/search/line%0Abreak",
            "spotify:search:zero%00byte",
        ] {
            assert_eq!(parse(invalid), None, "{invalid}");
        }
    }
}
