//! Windows process boundary test. Only the receiver runs in the test harness.
//! The client is an unmodified executable and never needs an account.
#![cfg(windows)]

use spotifast::backend::Waker;
use spotifast::paths::AppDirs;
use spotifast::single_instance::{self, ControlCommand, Outcome};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

#[path = "windows_handoff/first_run.rs"]
mod first_run;

struct OwnedDirectory(PathBuf);

impl OwnedDirectory {
    fn create(path: PathBuf) -> Self {
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for OwnedDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(exe: &Path, args: &[&str], timeout: Duration) -> Output {
    let mut child = Command::new(exe)
        .args(args)
        .current_dir(exe.parent().unwrap())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            panic!("launch timed out: {args:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    child.wait_with_output().unwrap()
}

fn exercise(binary: &Path) {
    let root = OwnedDirectory::create(
        std::env::temp_dir().join(format!("Spotirust links {:032x}", rand::random::<u128>())),
    );
    let receiver = root.0.join("receiver.exe");
    fs::copy(std::env::current_exe().unwrap(), &receiver).unwrap();
    fs::copy(binary, root.0.join("Spotirust.exe")).unwrap();
    // Only this disposable pair uses a portable marker. Shipping builds
    // normally share a per-user instance.
    fs::write(
        root.0.join("spotifast-portable.txt"),
        "spotifast-portable-v1",
    )
    .unwrap();
    let result = run(
        &receiver,
        &["--ignored", "--exact", "isolated_receiver", "--nocapture"],
        Duration::from_secs(90),
    );
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"));
}

#[test]
fn windows_launch_delivers_navigation_only() {
    exercise(Path::new(env!("CARGO_BIN_EXE_spotifast")));
}

#[test]
#[ignore = "requires a locally built release package in dist"]
fn packaged_windows_launch() {
    exercise(Path::new("dist/Spotirust.exe"));
}

/// Opt-in only. Hold the normal Windows slot briefly while both unmodified
/// packages deliver to a test receiver. Never ask an existing player to show.
#[test]
#[ignore = "requires two verified packages and an idle Windows profile"]
fn shared_install_and_zip() {
    let binaries = ["SPOTIRUST_QA_INSTALLED", "SPOTIRUST_QA_EXTRACTED"].map(|key| {
        let path = PathBuf::from(std::env::var_os(key).expect("missing QA executable"));
        assert!(path.is_absolute() && path.is_file());
        assert_eq!(path.file_name().unwrap(), "Spotirust.exe");
        assert!(!path.with_file_name("spotifast-portable.txt").exists());
        path.canonicalize().unwrap()
    });
    assert_ne!(binaries[0], binaries[1]);
    assert_eq!(AppDirs::instance_scope(), None);
    let Outcome::Only(receiver) = single_instance::acquire(&Waker::default(), None, true) else {
        panic!("Close the player before checking the shared Windows slot");
    };
    let marker = format!("fixture-{:032x}", rand::random::<u128>());
    *receiver.now_playing_slot().lock().unwrap() = marker.clone();
    let queue = receiver.commands();
    for exe in &binaries {
        let probe = run(exe, &["now-playing", "--raw"], Duration::from_secs(10));
        assert!(probe.status.success());
        assert!(String::from_utf8_lossy(&probe.stdout).trim() == marker);
    }
    for exe in &binaries {
        for args in [
            &["spotify:playlist:AbC123"][..],
            &[
                "--route-web",
                "https://open.spotify.com/playlist/AbC123?si=shared",
            ],
        ] {
            let output = run(exe, args, Duration::from_secs(10));
            assert!(output.status.success());
            let commands = std::mem::take(&mut *queue.lock().unwrap());
            assert!(
                matches!(commands.as_slice(), [ControlCommand::OpenLink(uri)]
                if uri == "spotify:playlist:AbC123")
            );
        }
    }
}

fn isolated_pair() -> (PathBuf, OwnedDirectory) {
    let this = std::env::current_exe().unwrap();
    assert_eq!(this.file_name().unwrap(), "receiver.exe");
    let exe = this.with_file_name("Spotirust.exe");
    let scope = AppDirs::instance_scope().expect("a portable test scope is required");
    let parent = AppDirs::installed().state.join("instance");
    fs::create_dir_all(&parent).unwrap();
    let slot = fastframe_instance::Slot::at(&parent, "spotifast").scoped(&scope);
    (exe, OwnedDirectory::create(slot.dir().to_owned()))
}

#[test]
#[ignore = "runs inside the isolated test directory"]
fn isolated_receiver() {
    let (exe, _owned_slot) = isolated_pair();
    let Outcome::Only(first) = single_instance::acquire(&Waker::default(), None, false) else {
        panic!("expected an isolated receiver");
    };
    // Prove the packaged client reaches this receiver before any link launch.
    *first.now_playing_slot().lock().unwrap() = "fixture-ready".into();
    let launch = |args: &[&str]| run(&exe, args, Duration::from_secs(15));
    let probe = launch(&["now-playing", "--raw"]);
    assert!(probe.status.success(), "{probe:?}");
    assert_eq!(
        String::from_utf8_lossy(&probe.stdout).trim(),
        "fixture-ready"
    );
    let queue = first.commands();
    let check = |args: &[&str], code: i32, expected: &[ControlCommand]| {
        let output = launch(args);
        assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
        let received = std::mem::take(&mut *queue.lock().unwrap());
        assert_eq!(received, expected, "{args:?}");
    };
    check(&[], 0, &[ControlCommand::Show]);
    check(&["--start-hidden"], 0, &[]);
    for (input, uri) in [
        (
            "https://open.spotify.com/search/Radiohead/artists",
            "spotify://search/Radiohead/artists",
        ),
        ("spotify:playlist:AbC123", "spotify:playlist:AbC123"),
        ("SPOTIFY://playlist/AbC123", "spotify:playlist:AbC123"),
        (
            "HTTPS://OPEN.SPOTIFY.COM/playlist/AbC123?si=shared",
            "spotify:playlist:AbC123",
        ),
        (
            "HTTPS://SPOTI.FI/AbC123?si=shared",
            "https://spoti.fi/AbC123",
        ),
        (
            "https://open.spotify.com/intl-ru/search/AC%2FDC/tracks?si=fixture",
            "spotify://search/AC%2FDC/tracks",
        ),
        (
            "spotify://search/Bj%C3%B6rk/albums",
            "spotify://search/Bj%C3%B6rk/albums",
        ),
        (
            "https://open.spotify.com/search/my%2Ftracks",
            "spotify:search:my%2Ftracks",
        ),
        ("Spotify:search:AC%2FDC", "spotify:search:AC%2FDC"),
        (
            "https://open.spotify.com/intl-ru/playlist/AbC123?si=test",
            "spotify:playlist:AbC123",
        ),
        ("spotify://track/AbC123", "spotify:track:AbC123"),
        (
            "https://open.spotify.com/album/AbC123",
            "spotify:album:AbC123",
        ),
        (
            "https://open.spotify.com/artist/AbC123",
            "spotify:artist:AbC123",
        ),
        (
            "https://open.spotify.com/show/AbC123",
            "spotify:show:AbC123",
        ),
        (
            "https://open.spotify.com/episode/AbC123?t=12",
            "spotify:episode:AbC123",
        ),
        (
            "https://open.spotify.com/collection/tracks",
            "spotify:collection:tracks",
        ),
        (
            "https://open.spotify.com/search/AC%2FDC",
            "spotify:search:AC%2FDC",
        ),
        (
            "https://spotify.link/AbC123?si=test",
            "https://spotify.link/AbC123",
        ),
        ("https://spoti.fi/AbC12?si=x", "https://spoti.fi/AbC12"),
        (
            "https://spotify.app.link/AbC_12#share",
            "https://spotify.app.link/AbC_12",
        ),
        (
            "spotify:search:Кино 1989",
            "spotify:search:%D0%9A%D0%B8%D0%BD%D0%BE%201989",
        ),
        (
            "https://open.spotify.com/user/alice-id",
            "spotify:user:alice-id",
        ),
        ("spotify:user:zo%C3%A9~3", "spotify:user:zoé~3"),
        (
            "https://open.spotify.com/intl-fr/user/zo%C3%A9~3?si=test",
            "spotify:user:zoé~3",
        ),
        (
            "https://open.spotify.com/intl-ru/user/me/playlist/AbC123?si=shared",
            "spotify:playlist:AbC123",
        ),
    ] {
        check(&[input], 0, &[ControlCommand::OpenLink(uri.into())]);
        if input.to_ascii_lowercase().starts_with("https://") {
            check(
                &["--route-web", input],
                0,
                &[ControlCommand::OpenLink(uri.into())],
            );
        }
    }
    check(
        &["--start-hidden", "spotify:playlist:AbC123"],
        0,
        &[ControlCommand::OpenLink("spotify:playlist:AbC123".into())],
    );
    check(&["--route-web", "spotify:playlist:AbC123"], 2, &[]);
    check(
        &["--route-web", "https://example.org", "--start-hidden"],
        2,
        &[],
    );
    let rejected = launch(&["https://open.spotify.com/unsupported?si=private-marker"]);
    assert_eq!(rejected.status.code(), Some(2));
    assert!(queue.lock().unwrap().is_empty());
    for stream in [&rejected.stdout, &rejected.stderr] {
        assert!(!String::from_utf8_lossy(stream).contains("private-marker"));
    }
    check(&["spotify:playlist:"], 2, &[]);
    check(&["spotify:user:bad%252Fname"], 2, &[]);
    check(&["spotify:user:bad%3Aname"], 2, &[]);
    check(
        &["HTTPS://open.spotify.com.example.org/playlist/AbC123"],
        2,
        &[],
    );
    check(&["HTTP://spoti.fi/AbC123"], 2, &[]);
    check(&["https://example.org/track/AbC123"], 2, &[]);
}
