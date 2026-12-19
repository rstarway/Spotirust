//! Run from an isolated copy named Spotirust.exe beside the installer marker.
//! Exercise the real updater against a local copy of the signed release.
//! Normally stops before handing off. Only the isolated Windows rehearsal
//! builds this example with a one-use key and requests an actual relaunch.
use anyhow::{Context, Result, bail, ensure};
use fastframe_update::{Request, Response, Transport, Updater};
use serde_json::json;
use spotifast::updates::{CONFIG, VERSION};
use std::io::Cursor;
use std::path::PathBuf;

struct Feed {
    dir: PathBuf,
    corrupt: &'static str,
}

impl Transport for Feed {
    fn get(&self, req: &Request<'_>) -> Result<Response> {
        let api = "https://api.github.com/repos/rstarway/Spotirust/releases";
        let base = format!("https://github.com/rstarway/Spotirust/releases/download/v{VERSION}");
        let installer = format!("spotirust-v{VERSION}-x86_64-pc-windows-msvc-setup.exe");
        let files = ["checksums.txt", "checksums.txt.sig", installer.as_str()];
        let body = if req.url.starts_with(&format!("{api}?")) {
            serde_json::to_vec(&json!([{"tag_name":format!("v{VERSION}"),"prerelease":true}]))?
        } else if req.url == format!("{api}/tags/v{VERSION}") {
            let mut assets = Vec::new();
            for name in files {
                assets.push(
                    json!({"name":name, "size":self.dir.join(name).metadata()?.len(),
                    "browser_download_url":format!("{base}/{name}")}),
                );
            }
            serde_json::to_vec(
                &json!({"tag_name":format!("v{VERSION}"), "prerelease":true,"assets":assets}),
            )?
        } else if let Some(name) = files
            .iter()
            .find(|name| req.url == format!("{base}/{name}"))
        {
            let mut bytes = std::fs::read(self.dir.join(name))?;
            if self.corrupt == *name || (self.corrupt == "setup" && *name == installer) {
                bytes[0] ^= 1;
            }
            bytes
        } else {
            bail!("Unexpected request {}", req.url)
        };
        Ok(Response::ok(Cursor::new(body)))
    }
}

fn main() -> Result<()> {
    // The test key exists only in this example. Production builds always
    // use the embedded publisher key. A normal probe still verifies it.
    let rehearsal_key = option_env!("SPOTIRUST_REHEARSAL_KEY");
    if let Some(key) = rehearsal_key
        && std::env::args_os().nth(1).as_deref() == Some("--apply-update".as_ref())
    {
        let job =
            PathBuf::from(std::env::args_os().nth(2).context("Missing QA job")?).canonicalize()?;
        let stage = job.parent().context("Missing staging directory")?;
        ensure!(std::env::current_exe()?.canonicalize()?.parent() == Some(stage));
        let root = stage.ancestors().nth(2).context("Missing fixture")?;
        ensure!(
            std::fs::read_to_string(root.join("qa-key.txt"))? == key,
            "Wrong helper fixture"
        );
        fastframe_update::intercept(&CONFIG);
        bail!("Expected the update helper to take over");
    }
    ensure!(
        spotifast::updates::installed(),
        "Use a disposable installer folder"
    );
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .context("Expected signed folder")?,
    );
    let mut config = fastframe_update::UpdateConfig {
        current_version: "0.1.0-beta.2",
        ..CONFIG
    };
    let rehearse = std::env::args_os().nth(2).as_deref() == Some("--rehearse".as_ref());
    if rehearse {
        let key = rehearsal_key.context("Build the example with the isolated rehearsal script")?;
        let root = dir.parent().context("Expected a disposable fixture")?;
        ensure!(
            std::fs::read_to_string(root.join("qa-key.txt"))? == key,
            "Wrong fixture"
        );
        ensure!(
            std::env::current_exe()?.canonicalize()?
                == root.join("app/Spotirust.exe").canonicalize()?
        );
        config.current_version = "0.1.0-beta.2.1";
        config.publisher_key = Some(key);
    }
    for corrupt in ["checksums.txt.sig", "checksums.txt", "setup", ""] {
        let updater = Updater::new(
            config,
            Feed {
                dir: dir.clone(),
                corrupt,
            },
        );
        let release = updater.check()?.context("No beta found")?;
        let verified = updater.verify(&release);
        if corrupt.starts_with("checksums") {
            ensure!(
                verified.is_err(),
                "Accepted a corrupt manifest or signature"
            );
            continue;
        }
        let verified = verified?;
        ensure!(
            updater.installable(&verified).is_ok(),
            "Missing Windows installer"
        );
        let download = updater.download(&release, |_, _| {});
        if corrupt == "setup" {
            ensure!(download.is_err(), "Accepted a corrupt setup");
            ensure!(updater.kept()?.is_none());
        } else {
            ensure!(download?.version() == VERSION);
            let kept = updater.kept()?.context("Missing verified download")?;
            ensure!(kept.version() == VERSION);
            if rehearse {
                return updater.handoff(kept, Vec::new());
            }
        }
    }
    Ok(())
}
