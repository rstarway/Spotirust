//! One Windows integration path for the menu, Setup and Uninstall.
//! Every changed value and its typed previous value live in one transaction.
use anyhow::{Result, ensure};
use std::ffi::OsString;
use windows_registry::{CURRENT_USER, Key, Transaction, Value};

const CLASS: &str = r"Software\Classes\spotify";
const CMD: &str = r"Software\Classes\spotify\shell\open\command";
const ICON: &str = r"Software\Classes\spotify\DefaultIcon";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const BACKUP: &str = r"Software\Spotirust\Backup";

const PROG_ID: &str = "Spotirust.spotify";
const PROG: &str = r"Software\Classes\Spotirust.spotify";
const PROG_CMD: &str = r"Software\Classes\Spotirust.spotify\shell\open\command";
const CAPS: &str = r"Software\Spotirust\Capabilities";
const URLS: &str = r"Software\Spotirust\Capabilities\URLAssociations";
const APPS: &str = r"Software\RegisteredApplications";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    RegisterRouter,
    RemoveRouter,
    RegisterLinks,
    Replace,
    RestoreLinks,
    RestoreAll,
    Uninstall,
}

pub fn installer_args(mut args: impl Iterator<Item = OsString>) -> Option<Operation> {
    let arg = args.next()?;
    if args.next().is_some() {
        return None;
    }
    match arg.to_str()? {
        "--register-web-router" => Some(Operation::RegisterRouter),
        "--remove-web-router" => Some(Operation::RemoveRouter),
        "--register-spotirust" => Some(Operation::RegisterLinks),
        "--replace-spotify" => Some(Operation::Replace),
        "--restore-spotirust" => Some(Operation::RestoreAll),
        "--uninstall-spotirust" => Some(Operation::Uninstall),
        _ => None,
    }
}

fn optional<T>(result: windows_registry::Result<T>) -> Result<Option<T>> {
    match result {
        Ok(v) => Ok(Some(v)),
        Err(e) if matches!(e.code().0 as u32, 0x80070002 | 0x80070003) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn get(key: &Key, name: &str) -> Result<Option<Value>> {
    optional(key.get_value(name))
}
fn put(key: &Key, name: &str, value: Option<&Value>) -> Result<()> {
    match value {
        Some(v) => key.set_value(name, v)?,
        None => {
            optional(key.remove_value(name))?;
        }
    }
    Ok(())
}

fn executable() -> Result<String> {
    let path = std::env::current_exe()?;
    Ok(path
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("Non-Unicode installation path"))?
        .to_owned())
}
fn command(path: &str) -> Value {
    Value::from(format!(r#""{path}" "%1""#).as_str())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// A registration exists, possibly owned by another installed copy.
    pub links: bool,
    pub links_elsewhere: bool,
    pub router_elsewhere: bool,
    /// Older installations may own the scheme without a Default Apps entry.
    pub listed: bool,
    /// Windows resolved the scheme to this particular executable.
    pub effective: bool,
    /// Display only. Store apps can expose a name without an executable.
    pub other_player: Option<String>,
    pub startup_backup: bool,
    /// Setup already offered integration for this installed copy.
    pub installed: bool,
    pub router: web::RouterStatus,
}

impl Status {
    pub fn default_apps_url(&self) -> &'static str {
        if self.listed {
            "ms-settings:defaultapps?registeredAppUser=Spotirust"
        } else {
            "ms-settings:defaultapps"
        }
    }

    pub fn needs_confirmation(&self) -> bool {
        self.listed && !self.effective
    }
}

fn association_string(kind: windows_sys::Win32::UI::Shell::ASSOCSTR) -> Option<OsString> {
    association(
        "spotify",
        windows_sys::Win32::UI::Shell::ASSOCF_IS_PROTOCOL,
        kind,
    )
}

#[path = "web_router.rs"]
pub mod web;

fn association(name: &str, flags: u32, kind: i32) -> Option<OsString> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Shell::AssocQueryStringW;
    let name: Vec<_> = name.encode_utf16().chain([0]).collect();
    let mut buffer = vec![0u16; 32768];
    let mut length = buffer.len() as u32;
    // SAFETY: NUL-terminated scheme, writable buffer measured in UTF-16 units.
    // Ask the shell for the selected player without launching it.
    let result = unsafe {
        AssocQueryStringW(
            flags,
            kind,
            name.as_ptr(),
            std::ptr::null(),
            buffer.as_mut_ptr(),
            &mut length,
        )
    };
    if result != 0 {
        return None;
    }
    let path = buffer.get(..length as usize)?.strip_suffix(&[0])?;
    Some(OsString::from_wide(path))
}

fn player_identity(
    exe: &str,
    query: impl Fn(windows_sys::Win32::UI::Shell::ASSOCSTR) -> Option<OsString>,
) -> (bool, Option<String>) {
    use windows_sys::Win32::UI::Shell::{ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME};
    if query(ASSOCSTR_EXECUTABLE).is_some_and(|p| p.eq_ignore_ascii_case(std::ffi::OsStr::new(exe)))
    {
        return (true, None);
    }
    let name = query(ASSOCSTR_FRIENDLYAPPNAME)
        .and_then(|name| name.into_string().ok())
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty() && !name.chars().any(char::is_control));
    (false, name)
}

fn listed(exe: &str, read: impl Fn(&str, &str) -> Result<Option<Value>>) -> Result<bool> {
    Ok(read(APPS, "Spotirust")? == Some(CAPS.into())
        && read(URLS, "spotify")? == Some(PROG_ID.into())
        && read(PROG, "URL Protocol")? == Some("".into())
        && read(PROG_CMD, "")? == Some(command(exe)))
}

fn installed_copy(exe: &str) -> bool {
    // Match Inno Setup's per-user AppId without suppressing a portable copy.
    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{8F6D7B3C-2E94-4A11-9D3E-6B9F2E4A10C9}_is1";
    CURRENT_USER
        .open(UNINSTALL)
        .and_then(|key| key.get_string("InstallLocation"))
        .is_ok_and(|dir| {
            std::path::Path::new(&dir).join("Spotirust.exe") == std::path::Path::new(exe)
        })
}

fn other_owner(backup: Option<&Key>, field: &str, exe: &str) -> Result<Option<String>> {
    let Some(key) = backup else { return Ok(None) };
    Ok(optional(key.get_string(field))?.filter(|path| path != exe))
}

pub fn status() -> Result<Status> {
    let exe = executable()?;
    let owner = Value::from(exe.as_str());
    let backup = optional(CURRENT_USER.open(BACKUP))?;
    let owns = |group: &str| -> Result<bool> {
        let Some(k) = &backup else { return Ok(false) };
        Ok(get(k, group)?.as_ref() == Some(&owner))
    };
    let legacy = match (&backup, optional(CURRENT_USER.open(CMD))?) {
        (Some(k), Some(cmd)) => {
            get(k, "HasProtocolBackup")?.is_some() && get(&cmd, "")? == Some(command(&exe))
        }
        _ => false,
    };
    let startup_backup = match &backup {
        Some(k) => match get(k, "Owner.Startup")? {
            Some(path) => path == owner,
            None => {
                get(k, "HasAutostartBackup")?.is_some()
                    && owns_legacy_startup(optional(CURRENT_USER.open(RUN))?, &exe, legacy)?
            }
        },
        None => false,
    };
    let owns_capabilities = owns("Owner.Capabilities")?;
    // A portable launch shares the user's Windows associations. Show the
    // registered player's state, but keep edits with its owning executable.
    let other_caps = other_owner(backup.as_ref(), "Owner.Capabilities", &exe)?;
    let other_links = other_owner(backup.as_ref(), "Owner.Links", &exe)?;
    let other = other_caps.as_deref().or(other_links.as_deref());
    let router_elsewhere = other_owner(backup.as_ref(), "Owner.Web", &exe)?.is_some();
    let player = other.unwrap_or(&exe);
    let (effective, other_player) = player_identity(player, association_string);
    Ok(Status {
        links: owns("Owner.Links")? || owns_capabilities || legacy || other.is_some(),
        links_elsewhere: other.is_some(),
        router_elsewhere,
        listed: (owns_capabilities || other_caps.is_some())
            && listed(player, |path, name| {
                match optional(CURRENT_USER.open(path))? {
                    Some(key) => get(&key, name),
                    None => Ok(None),
                }
            })?,
        effective,
        other_player,
        startup_backup,
        installed: installed_copy(&exe),
        router: web::status(router_elsewhere || owns("Owner.Web")?),
    })
}

struct Change {
    tag: &'static str,
    path: &'static str,
    name: &'static str,
    desired: Option<Value>,
    legacy: Option<(&'static str, &'static str)>,
}

/// Match only the two REG_SZ commands written by Settings and Setup.
/// A custom argument or a different executable belongs to the user.
fn our_startup(value: &Value, exe: &str) -> bool {
    let exe = exe.strip_prefix(r"\\?\").unwrap_or(exe);
    *value == Value::from(format!(r#""{exe}""#).as_str())
        || *value == Value::from(format!(r#""{exe}" --start-hidden"#).as_str())
}

// Old installers had no owner marker. If the startup entry was disabled,
// only an intact legacy protocol registration still identifies the owner.
fn owns_legacy_startup(run: Option<Key>, exe: &str, owns_protocol: bool) -> Result<bool> {
    if let Some(run) = run
        && let Some(value) = get(&run, "Spotirust")?
    {
        return Ok(our_startup(&value, exe));
    }
    Ok(owns_protocol)
}

fn legacy_value(backup: &Key, name: &str, flag: &str) -> Result<Option<Value>> {
    // Some releases omitted the presence flag. An explicit zero takes
    // precedence over a stale string left by an earlier installation.
    if get(backup, flag)? == Some(0u32.into()) {
        return Ok(None);
    }
    Ok(get(backup, name)?.filter(|value| *value != Value::from("")))
}

pub(crate) fn edit(root: &Key, tx: &Transaction, exe: &str, operation: Operation) -> Result<()> {
    edit_with_router_status(root, tx, exe, operation, || web::status(true).active())
}

/// The installer fixture owns a separate registry tree and simulates its
/// own default browser. It must not depend on the desktop's current choice.
pub(crate) fn edit_with_router_status(
    root: &Key,
    tx: &Transaction,
    exe: &str,
    operation: Operation,
    router_active: impl FnOnce() -> bool,
) -> Result<()> {
    let links = matches!(operation, Operation::RegisterLinks | Operation::Replace);
    let backup = root
        .options()
        .transaction(tx)
        .read()
        .write()
        .create()
        .open(BACKUP)?;
    let owner = Value::from(exe);
    let read = |path: &str| optional(root.options().transaction(tx).read().write().open(path));
    let old_protocol = get(&backup, "HasProtocolBackup")?.is_some();
    let old_run = get(&backup, "HasAutostartBackup")?.is_some();
    let registered = match read(CMD)? {
        Some(k) => get(&k, "")?,
        None => None,
    };
    let cmd = command(exe);
    let icon = Value::from(format!(r#""{exe}",0"#).as_str());
    let launch = Value::from(format!(r#""{exe}" --start-hidden"#).as_str());
    let mut groups = vec![(
        "Links",
        links,
        old_protocol,
        vec![
            Change {
                tag: "Command",
                path: CMD,
                name: "",
                desired: Some(cmd.clone()),
                legacy: Some(("PrevProtocolCmd", "HadPrevProtocol")),
            },
            Change {
                tag: "Icon",
                path: ICON,
                name: "",
                desired: Some(icon),
                legacy: Some(("PrevProtocolIcon", "HadPrevIcon")),
            },
            Change {
                tag: "Label",
                path: CLASS,
                name: "",
                desired: Some("URL:Spotify Protocol".into()),
                legacy: None,
            },
            Change {
                tag: "Scheme",
                path: CLASS,
                name: "URL Protocol",
                desired: Some("".into()),
                legacy: None,
            },
        ],
    )];
    // A separate journal lets installations upgraded from the legacy scheme
    // register as a selectable Windows app without losing their first backup.
    groups.push((
        "Capabilities",
        links,
        false,
        vec![
            Change {
                tag: "ProgLabel",
                path: PROG,
                name: "",
                desired: Some("URL:Spotirust".into()),
                legacy: None,
            },
            Change {
                tag: "ProgScheme",
                path: PROG,
                name: "URL Protocol",
                desired: Some("".into()),
                legacy: None,
            },
            Change {
                tag: "ProgCommand",
                path: PROG_CMD,
                name: "",
                desired: Some(cmd.clone()),
                legacy: None,
            },
            Change {
                tag: "AppName",
                path: CAPS,
                name: "ApplicationName",
                desired: Some("Spotirust".into()),
                legacy: None,
            },
            Change {
                tag: "Description",
                path: CAPS,
                name: "ApplicationDescription",
                desired: Some("Open Spotify links in Spotirust".into()),
                legacy: None,
            },
            Change {
                tag: "UrlAssociation",
                path: URLS,
                name: "spotify",
                desired: Some(PROG_ID.into()),
                legacy: None,
            },
            Change {
                tag: "RegisteredApp",
                path: APPS,
                name: "Spotirust",
                desired: Some(CAPS.into()),
                legacy: None,
            },
        ],
    ));
    if !matches!(
        operation,
        Operation::RegisterLinks | Operation::RestoreLinks
    ) {
        groups.push((
            "Startup",
            operation == Operation::Replace,
            old_run,
            vec![
                Change {
                    tag: "SpotifyRun",
                    path: RUN,
                    name: "Spotify",
                    desired: None,
                    legacy: Some(("PrevSpotifyRun", "HadPrevSpotifyRun")),
                },
                Change {
                    tag: "OurRun",
                    path: RUN,
                    name: "Spotirust",
                    desired: Some(launch),
                    legacy: None,
                },
            ],
        ));
    }
    if matches!(
        operation,
        Operation::RegisterRouter | Operation::RemoveRouter
    ) {
        groups.clear();
    }
    if matches!(
        operation,
        Operation::RegisterRouter | Operation::RemoveRouter | Operation::Uninstall
    ) {
        let enable = operation == Operation::RegisterRouter;
        if operation == Operation::RemoveRouter {
            ensure!(
                !router_active(),
                "Select a browser for HTTP and HTTPS first"
            );
        }
        groups.push(("Web", enable, false, web::changes(exe, enable)?));
    }
    for (group, enable, legacy, changes) in groups {
        let marker = format!("Owner.{group}");
        let saved = get(&backup, &marker)?;
        if let Some(prior) = saved.as_ref() {
            if prior != &owner {
                ensure!(!enable, "Registration belongs to a different installation");
                continue;
            }
        } else if !legacy && !enable {
            continue;
        }
        let owns_link = registered.as_ref() == Some(&cmd);
        if legacy && saved.is_none() {
            let owned = match group {
                "Links" => owns_link,
                "Startup" => owns_legacy_startup(read(RUN)?, exe, old_protocol && owns_link)?,
                _ => false,
            };
            if !owned {
                ensure!(!enable, "Legacy backup is not owned by this executable");
                continue;
            }
        }
        for change in changes {
            let prev = format!("Previous.{}", change.tag);
            let written = format!("Written.{}", change.tag);
            let key = read(change.path)?;
            let current = match &key {
                Some(k) => get(k, change.name)?,
                None => None,
            };
            let mut original = get(&backup, &prev)?;
            let mut expected = get(&backup, &written)?;
            if saved.is_none() {
                if legacy {
                    original = match change.legacy {
                        Some((name, flag)) => legacy_value(&backup, name, flag)?,
                        // The legacy installer recorded the previous command
                        // but always kept the scheme marker and protocol label
                        // when restoring it. Preserve that behavior on upgrade.
                        None if matches!(change.tag, "Scheme" | "Label")
                            && legacy_value(&backup, "PrevProtocolCmd", "HadPrevProtocol")?
                                .is_some() =>
                        {
                            change.desired.clone()
                        }
                        None => None,
                    };
                    expected = change.desired.clone();
                    if change.tag == "Icon" {
                        let old_icon = std::path::Path::new(exe).with_file_name("spotifast.ico");
                        expected = Some(Value::from(
                            format!(r#""{}",0"#, old_icon.display()).as_str(),
                        ));
                    }
                } else {
                    original = current.clone();
                }
            }
            if enable {
                // A reinstall must not undo changes made in Windows since setup.
                if (saved.is_some() || legacy) && current != expected {
                    if saved.is_none() {
                        put(&backup, &prev, current.as_ref())?;
                        put(&backup, &written, current.as_ref())?;
                    }
                    continue;
                }
                put(&backup, &prev, original.as_ref())?;
                put(&backup, &written, change.desired.as_ref())?;
                if current != change.desired {
                    let k = match key {
                        Some(k) => k,
                        None => root
                            .options()
                            .transaction(tx)
                            .read()
                            .write()
                            .create()
                            .open(change.path)?,
                    };
                    put(&k, change.name, change.desired.as_ref())?;
                }
            } else {
                // Keep the new owner's scheme and label. Retire our entire
                // journal together, including values we no longer own.
                let displaced = group == "Links" && !owns_link && change.tag != "Icon";
                // Changing tray startup to windowed startup in Settings still
                // targets the executable that Uninstall is about to remove.
                let removing_startup = operation == Operation::Uninstall
                    && change.tag == "OurRun"
                    && current.as_ref().is_some_and(|v| our_startup(v, exe));
                if !displaced && (current == expected || removing_startup) && current != original {
                    let k = match key {
                        Some(k) => k,
                        None => root
                            .options()
                            .transaction(tx)
                            .read()
                            .write()
                            .create()
                            .open(change.path)?,
                    };
                    put(&k, change.name, original.as_ref())?;
                }
                put(&backup, &prev, None)?;
                put(&backup, &written, None)?;
            }
        }
        put(&backup, &marker, enable.then_some(&owner))?;
        if legacy {
            let fields: &[&str] = if group == "Links" {
                &[
                    "HasProtocolBackup",
                    "HadPrevProtocol",
                    "PrevProtocolCmd",
                    "HadPrevIcon",
                    "PrevProtocolIcon",
                ]
            } else {
                &["HasAutostartBackup", "HadPrevSpotifyRun", "PrevSpotifyRun"]
            };
            for field in fields {
                put(&backup, field, None)?;
            }
        }
    }
    // Settings can enable startup independently of Setup, including before
    // a later replacement saved that same command as the previous value.
    if operation == Operation::Uninstall
        && let Some(run) = read(RUN)?
        && let Some(value) = get(&run, "Spotirust")?
        && our_startup(&value, exe)
    {
        put(&run, "Spotirust", None)?;
    }
    Ok(())
}

// An explicit registration in Settings can repair a deleted entry. Retire
// the old journal and capture any intervening changes in one transaction.
// Setup upgrades must keep respecting changes made outside Spotirust.
fn register_from_ui(root: &Key, tx: &Transaction, exe: &str) -> Result<()> {
    edit(root, tx, exe, Operation::RestoreLinks)?;
    edit(root, tx, exe, Operation::RegisterLinks)
}

pub fn enable_links() -> Result<()> {
    let tx = Transaction::new()?;
    register_from_ui(CURRENT_USER, &tx, &executable()?)?;
    commit(tx)
}

pub fn apply(operation: Operation) -> Result<()> {
    let tx = Transaction::new()?;
    edit(CURRENT_USER, &tx, &executable()?, operation)?;
    commit(tx)
}

fn commit(tx: Transaction) -> Result<()> {
    tx.commit()?;
    // SAFETY: SHCNE_ASSOCCHANGED takes no item pointers.
    unsafe {
        windows_sys::Win32::UI::Shell::SHChangeNotify(
            windows_sys::Win32::UI::Shell::SHCNE_ASSOCCHANGED as i32,
            0,
            std::ptr::null(),
            std::ptr::null(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_display_name_never_establishes_ownership() {
        use windows_sys::Win32::UI::Shell::{ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME};
        let exe = r"C:\Music\Spotirust.exe";
        for label in ["Spotify", "Spotirust", "Другой плеер"] {
            let store = |kind| (kind == ASSOCSTR_FRIENDLYAPPNAME).then(|| OsString::from(label));
            assert_eq!(player_identity(exe, store), (false, Some(label.into())));
        }
        assert_eq!(player_identity(exe, |_| None), (false, None));
        let own = |kind| {
            assert_eq!(kind, ASSOCSTR_EXECUTABLE);
            Some(OsString::from(exe.to_ascii_lowercase()))
        };
        assert_eq!(player_identity(exe, own), (true, None));
    }

    #[test]
    fn a_missing_or_invalid_player_label_is_omitted() {
        use windows_sys::Win32::UI::Shell::ASSOCSTR_FRIENDLYAPPNAME;
        for label in ["  ", "One\nTwo"] {
            assert_eq!(
                player_identity("player.exe", |kind| {
                    (kind == ASSOCSTR_FRIENDLYAPPNAME).then(|| OsString::from(label))
                }),
                (false, None)
            );
        }
    }
    #[test]
    fn default_apps_targets_only_an_existing_registration() {
        let mut status = Status::default();
        assert_eq!(status.default_apps_url(), "ms-settings:defaultapps");
        assert!(!status.needs_confirmation());
        status.listed = true;
        assert_eq!(
            status.default_apps_url(),
            "ms-settings:defaultapps?registeredAppUser=Spotirust"
        );
        assert!(status.needs_confirmation());
        status.effective = true;
        assert!(!status.needs_confirmation());
    }

    #[test]
    fn setup_links_leave_startup_alone_and_removal_restores_both() {
        let parse = |arg: &str| installer_args([OsString::from(arg)].into_iter());
        assert_eq!(
            parse("--register-spotirust"),
            Some(Operation::RegisterLinks)
        );
        assert_eq!(parse("--replace-spotify"), Some(Operation::Replace));
        assert_eq!(parse("--restore-spotirust"), Some(Operation::RestoreAll));
        assert_eq!(parse("--uninstall-spotirust"), Some(Operation::Uninstall));
        assert_eq!(
            installer_args(["--replace-spotify".into(), "extra".into()].into_iter()),
            None
        );
    }

    #[test]
    fn shell_lookup_does_not_change_the_registration() -> Result<()> {
        let read = || -> Result<_> {
            optional(CURRENT_USER.open(CMD))?
                .map(|k| get(&k, ""))
                .transpose()
        };
        let before = read()?;
        let _ = status()?;
        assert_eq!(read()?, before);
        Ok(())
    }

    #[test]
    fn exact_command_only() {
        assert_ne!(
            command(r"C:\Program Files\Spotifast\spotifast.exe"),
            command(r"C:\Program Files\Spotirust\Spotirust.exe")
        );
        assert_eq!(
            installer_args(["spotify:track:123".into()].into_iter()),
            None
        );
    }

    #[test]
    fn uninstall_clears_only_the_current_installations_startup() -> Result<()> {
        let tx = Transaction::new()?;
        let root = CURRENT_USER
            .options()
            .transaction(&tx)
            .read()
            .write()
            .create()
            .open(format!(r"Software\SpotirustStartup-{}", std::process::id()))?;
        let run = root
            .options()
            .transaction(&tx)
            .read()
            .write()
            .create()
            .open(RUN)?;
        let exe = r"C:\Music player\Spotirust.exe";
        let window = format!(r#""{exe}""#);
        run.set_string("Spotirust", &window)?;
        edit(&root, &tx, exe, Operation::RestoreAll)?;
        assert_eq!(run.get_string("Spotirust")?, window);
        edit(&root, &tx, exe, Operation::Replace)?;
        edit(&root, &tx, exe, Operation::Uninstall)?;
        assert!(get(&run, "Spotirust")?.is_none());
        run.set_expand_string("Spotirust", &window)?;
        let external = run.get_value("Spotirust")?;
        edit(&root, &tx, exe, Operation::Uninstall)?;
        assert_eq!(run.get_value("Spotirust")?, external);
        Ok(())
    }

    #[test]
    fn portable_launch_recognizes_the_installed_link_owner() -> Result<()> {
        let tx = Transaction::new()?;
        let key = CURRENT_USER
            .options()
            .transaction(&tx)
            .read()
            .write()
            .create()
            .open(format!(
                r"Software\SpotirustOwnerTest-{}",
                std::process::id()
            ))?;
        let installed = r"C:\Installed\Spotirust.exe";
        let portable = r"C:\Other\Spotirust.exe";
        for group in ["Owner.Links", "Owner.Capabilities", "Owner.Web"] {
            assert_eq!(other_owner(Some(&key), group, portable)?, None);
            key.set_string(group, installed)?;
            assert_eq!(other_owner(Some(&key), group, installed)?, None);
            assert_eq!(
                other_owner(Some(&key), group, portable)?.as_deref(),
                Some(installed)
            );
        }
        Ok(())
    }

    #[test]
    fn legacy_flags_prevent_restoring_stale_commands() -> Result<()> {
        let tx = Transaction::new()?;
        let key = CURRENT_USER
            .options()
            .transaction(&tx)
            .read()
            .write()
            .create()
            .open(format!(r"Software\SpotirustLegacy-{}", std::process::id()))?;
        key.set_string("PrevSpotifyRun", "old")?;
        let read = || legacy_value(&key, "PrevSpotifyRun", "HadPrevSpotifyRun");
        assert_eq!(read()?, Some("old".into()));
        key.set_u32("HadPrevSpotifyRun", 0)?;
        assert!(read()?.is_none());
        key.set_u32("HadPrevSpotifyRun", 1)?;
        assert_eq!(read()?, Some("old".into()));
        key.set_string("PrevSpotifyRun", "")?;
        assert!(read()?.is_none());
        Ok(())
    }

    #[test]
    fn repair_missing_listing_preserves_the_new_handler_and_store_choice() -> Result<()> {
        let tx = Transaction::new()?;
        let root = CURRENT_USER
            .options()
            .transaction(&tx)
            .read()
            .write()
            .create()
            .open(format!(r"Software\SpotirustRepair-{}", std::process::id()))?;
        let create = |path: &str| {
            root.options()
                .transaction(&tx)
                .read()
                .write()
                .create()
                .open(path)
        };
        let exe = r"C:\Program Files\Spotirust\Spotirust.exe";
        let choice = create(
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\spotify\UserChoice",
        )?;
        choice.set_string("ProgId", "AppXExample")?;
        let registered = || listed(exe, |path, name| get(&create(path)?, name));
        register_from_ui(&root, &tx, exe)?;
        assert!(registered()?);
        let apps = create(APPS)?;
        apps.remove_value("Spotirust")?;
        let cmd = create(CMD)?;
        cmd.set_string("", "new handler")?;
        edit(&root, &tx, exe, Operation::RegisterLinks)?;
        assert!(!registered()?);
        assert_eq!(cmd.get_string("")?, "new handler");
        register_from_ui(&root, &tx, exe)?;
        assert!(registered()?);
        assert_eq!(cmd.get_value("")?, command(exe));
        edit(&root, &tx, exe, Operation::RestoreAll)?;
        assert!(!registered()?);
        assert_eq!(cmd.get_string("")?, "new handler");
        assert_eq!(choice.get_string("ProgId")?, "AppXExample");
        assert!(get(&create(RUN)?, "Spotirust")?.is_none());
        Ok(())
    }

    #[test]
    fn roundtrip_is_scoped_and_preserves_types() -> Result<()> {
        // Transaction deliberately never committed. Even the test root is temporary.
        let tx = Transaction::new()?;
        let root = CURRENT_USER
            .options()
            .transaction(&tx)
            .read()
            .write()
            .create()
            .open(format!(r"Software\SpotirustTest-{}", std::process::id()))?;
        let create = |p: &str| {
            root.options()
                .transaction(&tx)
                .read()
                .write()
                .create()
                .open(p)
        };
        let cmd = create(CMD)?;
        cmd.set_expand_string("", r#""%LOCALAPPDATA%\Spotifast\Клиент.exe" "%1""#)?;
        let before = cmd.get_value("")?;
        let apps = create(APPS)?;
        apps.set_string("Unrelated", "keep")?;
        let choice = create(
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\spotify\UserChoice",
        )?;
        choice.set_string("ProgId", "OtherPlayer")?;
        let run = create(RUN)?;
        run.set_string("Spotify", "old")?;
        run.set_string("Spotirust", "unrelated")?;
        let exe = r"C:\test\Spotirust.exe";
        edit(&root, &tx, exe, Operation::RestoreAll)?;
        assert_eq!(run.get_string("Spotirust")?, "unrelated");
        edit(&root, &tx, exe, Operation::Replace)?;
        assert_eq!(cmd.get_value("")?, command(exe));
        assert!(get(&run, "Spotify")?.is_none());
        assert_eq!(apps.get_string("Spotirust")?, CAPS);
        assert_eq!(create(URLS)?.get_string("spotify")?, PROG_ID);
        assert_eq!(create(PROG_CMD)?.get_value("")?, command(exe));
        assert_eq!(choice.get_string("ProgId")?, "OtherPlayer");
        edit(&root, &tx, exe, Operation::Replace)?;
        edit(&root, &tx, exe, Operation::RestoreLinks)?;
        assert_eq!(cmd.get_value("")?, before);
        assert!(get(&run, "Spotify")?.is_none());
        assert!(get(&create(BACKUP)?, "Owner.Startup")?.is_some());
        edit(&root, &tx, exe, Operation::RegisterLinks)?;
        assert!(get(&run, "Spotify")?.is_none());
        let other = r"C:\other\Spotirust.exe";
        assert!(edit(&root, &tx, other, Operation::RegisterLinks).is_err());
        edit(&root, &tx, other, Operation::RestoreAll)?;
        assert_eq!(cmd.get_value("")?, command(exe));
        assert_eq!(apps.get_string("Spotirust")?, CAPS);
        edit(&root, &tx, exe, Operation::RestoreAll)?;
        assert_eq!(run.get_string("Spotify")?, "old");
        assert_eq!(run.get_string("Spotirust")?, "unrelated");
        edit(&root, &tx, exe, Operation::Replace)?;
        run.set_string("Spotify", "new")?;
        edit(&root, &tx, exe, Operation::RestoreAll)?;
        assert_eq!(cmd.get_value("")?, before);
        assert!(get(&apps, "Spotirust")?.is_none());
        assert!(get(&create(PROG_CMD)?, "")?.is_none());
        assert!(get(&create(URLS)?, "spotify")?.is_none());
        assert_eq!(apps.get_string("Unrelated")?, "keep");
        assert_eq!(choice.get_string("ProgId")?, "OtherPlayer");
        assert_eq!(run.get_string("Spotify")?, "new");
        assert_eq!(run.get_string("Spotirust")?, "unrelated");
        edit(&root, &tx, exe, Operation::RegisterLinks)?;
        cmd.set_string("", "new owner")?;
        edit(&root, &tx, exe, Operation::RestoreLinks)?;
        assert_eq!(cmd.get_string("")?, "new owner");
        assert!(get(&create(BACKUP)?, "Owner.Links")?.is_none());
        edit(&root, &tx, exe, Operation::RegisterLinks)?;
        assert_eq!(cmd.get_value("")?, command(exe));
        edit(&root, &tx, exe, Operation::RestoreLinks)?;
        assert_eq!(cmd.get_string("")?, "new owner");
        Ok(())
    }
}
