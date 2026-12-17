//! Public share links. Never forward a Spotify token, run page scripts,
//! follow arbitrary redirects or launch the desktop player from HTML.
use std::time::Duration;

const HOSTS: [&str; 3] = ["spotify.link", "spotify.app.link", "spoti.fi"];
const MAX_HTML: usize = 64 * 1024;
const MAX_REQUESTS: usize = 3;

/// Keep just the public share code. Drop referral parameters before IPC.
pub(crate) fn normalize(input: &str) -> Option<String> {
    let input = super::strip_scheme(input.trim(), "https://")?;
    if input.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (host, rest) = input.split_once('/')?;
    let host = HOSTS.iter().find(|h| host.eq_ignore_ascii_case(h))?;
    let code = rest.split(['?', '#']).next()?;
    let code = code.strip_suffix('/').unwrap_or(code);
    ((4..=64).contains(&code.len())
        && code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')))
    .then(|| format!("https://{host}/{code}"))
}

fn destination(url: &str) -> Option<String> {
    url.strip_prefix("https://open.spotify.com/")?;
    let uri = super::parse(url)?;
    super::search_query(&uri).is_none().then_some(uri)
}

// Some share pages send an HTML fallback instead of a final HTTP redirect.
// Recognize the fallback anchor's literal attributes without evaluating JS.
fn fallback(html: &str) -> Option<String> {
    let mut links = html.split("<a ").skip(1).filter_map(|s| {
        let tag = s.split_once('>')?.0;
        if !tag
            .split_ascii_whitespace()
            .any(|a| a == "class=\"secondary-action\"")
        {
            return None;
        }
        let url = tag
            .split_ascii_whitespace()
            .find_map(|a| a.strip_prefix("href=\"")?.strip_suffix('"'))?;
        destination(url)
    });
    let first = links.next()?;
    links.all(|link| link == first).then_some(first)
}

pub(crate) async fn resolve(input: &str, proxy: &crate::settings::ProxyConfig) -> Option<String> {
    tokio::time::timeout(Duration::from_secs(8), async {
        let mut next = normalize(input)?;
        let client = crate::http::build_single_request_client(proxy).ok()?;
        let mut seen = Vec::new();
        for _ in 0..MAX_REQUESTS {
            if seen.contains(&next) {
                return None;
            }
            let request = client.get(&next);
            seen.push(next);
            let mut response = request.send().await.ok()?;
            if response.status().is_redirection() {
                let target = response
                    .headers()
                    .get(reqwest::header::LOCATION)?
                    .to_str()
                    .ok()?;
                if let Some(uri) = destination(target) {
                    return Some(uri);
                }
                next = normalize(target)?;
                continue;
            }
            if !response.status().is_success()
                || response
                    .content_length()
                    .is_some_and(|len| len > MAX_HTML as u64)
                || !response
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)?
                    .to_str()
                    .ok()?
                    .split(';')
                    .next()?
                    .trim()
                    .eq_ignore_ascii_case("text/html")
            {
                return None;
            }
            let mut body = Vec::new();
            while let Some(chunk) = response.chunk().await.ok()? {
                if chunk.len() > MAX_HTML - body.len() {
                    return None;
                }
                body.extend_from_slice(&chunk);
            }
            return fallback(std::str::from_utf8(&body).ok()?);
        }
        None
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_share_hosts_and_single_codes_are_contacted() {
        assert_eq!(
            normalize("https://Spotify.Link/aB12/?si=xyz").as_deref(),
            Some("https://spotify.link/aB12")
        );
        assert_eq!(
            normalize("https://spotify.app.link/aB12?_p=secret").as_deref(),
            Some("https://spotify.app.link/aB12")
        );
        for bad in [
            "http://spotify.link/aB12",
            "https://spotify.link.example/aB12",
            "https://spotify.link@localhost/aB12",
            "https://spotify.link:80/aB12",
            "https://spotify.link/%2fabc",
            "https://spoti.fi/../abc",
            "https://spotify.link/aB12/cd",
            "https://spotify.link/aB12?si=x other text",
        ] {
            assert!(normalize(bad).is_none());
            assert!(destination(bad).is_none());
        }
    }

    #[test]
    fn fallback_only_opens_an_unambiguous_spotify_resource() {
        let link = r#"<a class="secondary-action" href="https://open.spotify.com/track/AbC123?si=shared">Open</a>"#;
        assert_eq!(fallback(link).as_deref(), Some("spotify:track:AbC123"));
        assert!(fallback(&format!("{link}{}", link.replace("AbC123", "Other"))).is_none());
        assert!(fallback(&link.replace("open.spotify.com", "example.org")).is_none());
        assert!(fallback(&link.replace("href=", "data-href=")).is_none());
        assert!(fallback(&link.replace("class=", "data-class=")).is_none());
        assert!(
            fallback("<script>location='https://open.spotify.com/track/AbC123'</script>").is_none()
        );
        assert!(destination("https://open.spotify.com/search/abc").is_none());
        assert!(destination("https://open.spotify.com/search/abc/tracks").is_none());
    }

    #[tokio::test]
    #[ignore = "requires a public Spotify share URL and its expected URI"]
    async fn live_public_share() {
        let url = std::env::var("SPOTIRUST_QA_SHARE").unwrap();
        let expected = std::env::var("SPOTIRUST_QA_URI").unwrap();
        let result = resolve(&url, &crate::settings::ProxyConfig::System).await;
        assert_eq!(result.as_deref(), Some(expected.as_str()));
    }
}
