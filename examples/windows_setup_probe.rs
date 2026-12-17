//! Installer test payload. Never launches a player or edits live associations.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(all(windows, not(test)))]
#[allow(dead_code)]
#[path = "../src/integration.rs"]
mod integration;

#[cfg(all(windows, not(test)))]
#[allow(dead_code)]
#[path = "../src/opener.rs"]
mod opener;

#[cfg(all(windows, not(test)))]
fn main() -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    use windows_registry::{CURRENT_USER, Transaction};

    let exe = std::env::current_exe()?;
    let dir = exe.parent().context("missing installation directory")?;
    let id = dir
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("Spotirust QA "))
        .context("only run from the installer test fixture")?;
    ensure!(id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()));
    let operation = integration::installer_args(std::env::args_os().skip(1))
        .context("expected one installer command")?;
    let tx = Transaction::new()?;
    let root = CURRENT_USER
        .options()
        .transaction(&tx)
        .read()
        .write()
        .open(format!(r"Software\SpotirustSetupQA-{id}"))?;
    ensure!(root.get_string("Fixture")? == id);
    integration::edit_with_router_status(
        &root,
        &tx,
        exe.to_str().context("invalid path")?,
        operation,
        || {
            root.get_string("ActiveRouter")
                .is_ok_and(|value| value == "yes")
        },
    )?;
    tx.commit()?;
    Ok(())
}

#[cfg(not(windows))]
fn main() {}
