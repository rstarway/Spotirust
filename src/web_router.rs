//! Optional Windows HTTP(S) dispatcher. Never send a web address back to
//! ShellExecute: it could select the dispatcher again.
use super::{APPS, Change, association};
use anyhow::{Context, Result, ensure};
use std::path::PathBuf;
use windows_registry::CURRENT_USER;
use windows_sys::Win32::UI::Shell::{
    ASSOCF_INIT_FIXED_PROGID, ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, ASSOCSTR_PROGID,
};

const ID: &str = "Spotirust.Web";
const APP: &str = "Spotirust Links";
const CLASS: &str = r"Software\Classes\Spotirust.Web";
const CMD: &str = r"Software\Classes\Spotirust.Web\shell\open\command";
const CAPS: &str = r"Software\Spotirust\WebCapabilities";
const URLS: &str = r"Software\Spotirust\WebCapabilities\URLAssociations";
pub const SETTINGS: &str = "ms-settings:defaultapps?registeredAppUser=Spotirust%20Links";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RouterStatus {
    pub registered: bool,
    pub http: bool,
    pub https: bool,
}

impl RouterStatus {
    pub fn active(&self) -> bool {
        self.http || self.https
    }
}

fn selected(scheme: &str) -> Option<String> {
    association(scheme, ASSOCF_IS_PROTOCOL, ASSOCSTR_PROGID)?
        .into_string()
        .ok()
}

pub(super) fn status(registered: bool) -> RouterStatus {
    let active = |scheme| selected(scheme).is_some_and(|id| id.eq_ignore_ascii_case(ID));
    RouterStatus {
        registered,
        http: active("http"),
        https: active("https"),
    }
}

// Resolve the browser's current installation after updates. Never execute
// a registry command template, a shell, or an arbitrary protocol handler.
fn browser(id: &str) -> Option<PathBuf> {
    if id.eq_ignore_ascii_case(ID) || id.is_empty() || id.contains(['\\', '/', '\0']) {
        return None;
    }
    let path = PathBuf::from(association(
        id,
        ASSOCF_INIT_FIXED_PROGID,
        ASSOCSTR_EXECUTABLE,
    )?);
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    (matches!(
        name.as_str(),
        "chrome.exe"
            | "firefox.exe"
            | "msedge.exe"
            | "brave.exe"
            | "vivaldi.exe"
            | "opera.exe"
            | "browser.exe"
            | "waterfox.exe"
            | "librewolf.exe"
            | "zen.exe"
    ) && path.is_absolute()
        && path.is_file())
    .then_some(path)
}

fn previous(scheme: &str) -> Option<String> {
    CURRENT_USER.open(CAPS).ok()?.get_string(scheme).ok()
}

fn capture(scheme: &str) -> Result<String> {
    let id = selected(scheme).context("No default browser")?;
    let id = if id.eq_ignore_ascii_case(ID) {
        previous(scheme).context("No previous browser")?
    } else {
        id
    };
    ensure!(browser(&id).is_some(), "Unsupported browser for {scheme}");
    Ok(id)
}

pub(super) fn changes(exe: &str, enable: bool) -> Result<Vec<Change>> {
    let command = format!(r#""{exe}" --route-web "%1""#);
    let icon = format!(r#""{exe}",0"#);
    let http = if enable {
        capture("http")?
    } else {
        String::new()
    };
    let https = if enable {
        capture("https")?
    } else {
        String::new()
    };
    Ok([
        ("WebName", CAPS, "ApplicationName", APP),
        (
            "WebDescription",
            CAPS,
            "ApplicationDescription",
            "Open Spotify links in Spotirust and other sites in your browser.",
        ),
        ("WebIcon", CAPS, "ApplicationIcon", &icon),
        ("WebHttpBrowser", CAPS, "http", &http),
        ("WebHttpsBrowser", CAPS, "https", &https),
        ("WebHttp", URLS, "http", ID),
        ("WebHttps", URLS, "https", ID),
        ("WebLabel", CLASS, "", "URL:Spotirust Links"),
        ("WebScheme", CLASS, "URL Protocol", ""),
        ("WebCommand", CMD, "", &command),
        ("WebApp", APPS, APP, CAPS),
    ]
    .into_iter()
    .map(|(tag, path, name, value)| Change {
        tag,
        path,
        name,
        desired: enable.then(|| value.into()),
        legacy: None,
    })
    .collect())
}

fn browser_command(path: &std::path::Path, address: &str) -> std::process::Command {
    let mut command = std::process::Command::new(path);
    command.arg(address);
    command
}

pub fn forward(scheme: &str, address: &str) -> Result<()> {
    ensure!(
        matches!(scheme, "http" | "https")
            && address
                .split_once("://")
                .is_some_and(|(prefix, _)| prefix.eq_ignore_ascii_case(scheme))
    );
    deliver(
        previous(scheme).and_then(|id| browser(&id)),
        || browser("MSEdgeHTM"),
        |path| browser_command(path, address).spawn().is_ok(),
        confirm,
        || crate::opener::open("ms-settings:defaultapps").map_err(Into::into),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Prompt {
    Edge,
    Settings,
}

// Only resolve Edge on failure. Never retry a failed browser under another
// registration or share the address with a fallback without consent.
fn deliver(
    preferred: Option<PathBuf>,
    edge: impl FnOnce() -> Option<PathBuf>,
    mut launch: impl FnMut(&std::path::Path) -> bool,
    mut ask: impl FnMut(Prompt) -> bool,
    settings: impl FnOnce() -> Result<()>,
) -> Result<()> {
    if preferred.as_deref().is_some_and(&mut launch) {
        return Ok(());
    }
    if let Some(path) = edge()
        && Some(&path) != preferred.as_ref()
        && (!ask(Prompt::Edge) || launch(&path))
    {
        return Ok(());
    }
    if ask(Prompt::Settings) {
        settings()?;
    }
    Ok(())
}

fn confirm(action: Prompt) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, MessageBoxW,
    };
    use windows_sys::core::w;
    // SAFETY: static, NUL-terminated messages, no borrowed window handle.
    unsafe {
        let ru = windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == 0x19;
        let prompt = match (action, ru) {
            (Prompt::Edge, true) => {
                w!("Прежний браузер недоступен. Открыть эту ссылку в Microsoft Edge?")
            }
            (Prompt::Edge, false) => {
                w!("The previous browser is unavailable. Open this link in Microsoft Edge?")
            }
            (Prompt::Settings, true) => w!(
                "Не удалось открыть ссылку. Выберите браузер для HTTP и HTTPS в Windows, затем нажмите ссылку ещё раз. Открыть параметры Windows?"
            ),
            (Prompt::Settings, false) => w!(
                "Could not open this link. Choose a browser for HTTP and HTTPS in Windows, then click the link again. Open Windows settings?"
            ),
        };
        MessageBoxW(
            std::ptr::null_mut(),
            prompt,
            w!("Spotirust Links"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
        ) == IDYES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn successful_delivery_never_resolves_or_prompts_for_a_fallback() {
        deliver(
            Some("chrome.exe".into()),
            || panic!(),
            |_| true,
            |_| panic!(),
            || panic!(),
        )
        .unwrap();
    }

    #[test]
    fn declining_edge_stops_without_opening_anything() {
        deliver(
            None,
            || Some("msedge.exe".into()),
            |_| panic!(),
            |prompt| {
                assert_eq!(prompt, Prompt::Edge);
                false
            },
            || panic!(),
        )
        .unwrap();
    }

    #[test]
    fn missing_or_broken_browser_offers_recovery_only_with_consent() {
        for (preferred, fallback, expected) in [
            (None, None, vec![Prompt::Settings]),
            (Some("edge"), Some("edge"), vec![Prompt::Settings]),
            (
                Some("chrome"),
                Some("edge"),
                vec![Prompt::Edge, Prompt::Settings],
            ),
        ] {
            for accept in [false, true] {
                let mut prompts = Vec::new();
                let mut opened = false;
                deliver(
                    preferred.map(PathBuf::from),
                    || fallback.map(PathBuf::from),
                    |_| false,
                    |prompt| {
                        prompts.push(prompt);
                        prompt == Prompt::Edge || accept
                    },
                    || {
                        opened = true;
                        Ok(())
                    },
                )
                .unwrap();
                assert_eq!(prompts, expected);
                assert_eq!(opened, accept);
            }
        }
    }

    #[test]
    fn approved_edge_opens_once_without_settings() {
        let mut launches = Vec::new();
        deliver(
            None,
            || Some("edge".into()),
            |path| {
                launches.push(path.to_owned());
                true
            },
            |prompt| prompt == Prompt::Edge,
            || panic!(),
        )
        .unwrap();
        assert_eq!(launches, [PathBuf::from("edge")]);
    }

    #[test]
    fn browser_receives_one_unmodified_address() {
        let address = "https://example.org/path?query=hello%20world&name=Кино#section";
        let cmd = browser_command(std::path::Path::new("chrome.exe"), address);
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), [address]);
        assert!(browser(ID).is_none());
        assert!(browser("spotirust.web").is_none());
    }
}
