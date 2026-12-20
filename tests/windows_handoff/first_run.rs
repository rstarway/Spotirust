//! Check the real signed-out screen, on the fixture's private desktop only.
use super::{isolated_pair, run};
use std::fs;
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use windows::Win32::System::{Com::*, Variant::VARIANT};
use windows::Win32::UI::{Accessibility::*, WindowsAndMessaging::*};
use windows::core::BSTR;

struct Player(Child);

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn idle(player: &mut Player, phase: &str) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::{
        ProcessStatus::{
            K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2,
        },
        Threading::GetProcessTimes,
    };

    let handle = player.0.as_raw_handle();
    let cpu = || {
        let [mut created, mut exit, mut kernel, mut user] = [FILETIME::default(); 4];
        // SAFETY: the child owns the open process handle throughout sampling.
        assert_ne!(
            unsafe { GetProcessTimes(handle, &mut created, &mut exit, &mut kernel, &mut user) },
            0
        );
        let ticks = |v: FILETIME| (u64::from(v.dwHighDateTime) << 32) | u64::from(v.dwLowDateTime);
        ticks(kernel) + ticks(user)
    };
    std::thread::sleep(Duration::from_secs(2));
    let start = Instant::now();
    let initial = cpu();
    std::thread::sleep(Duration::from_secs(5));
    let percent = (cpu() - initial) as f64 / 100_000.0 / start.elapsed().as_secs_f64();
    assert!(player.0.try_wait().unwrap().is_none());
    let cb = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    let mut memory = PROCESS_MEMORY_COUNTERS_EX2 {
        cb,
        ..Default::default()
    };
    // Older Windows versions may support only the shorter counters.
    let read = |memory: &mut PROCESS_MEMORY_COUNTERS_EX2| {
        // SAFETY: both layouts share a prefix and cb never exceeds this buffer.
        unsafe { K32GetProcessMemoryInfo(handle, std::ptr::from_mut(memory).cast(), memory.cb) }
    };
    if read(&mut memory) == 0 {
        memory.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        assert_ne!(read(&mut memory), 0);
    }
    let mib = |bytes: usize| bytes as f64 / 1048576.0;
    let private = if memory.cb == cb && memory.PrivateWorkingSetSize > 0 {
        format!("{:.2} MiB", mib(memory.PrivateWorkingSetSize))
    } else {
        "unavailable".to_owned()
    };
    println!(
        "QA {phase}: WS {:.2} MiB, private WS {private}, private commit {:.2} MiB, CPU {percent:.2}% of one core",
        mib(memory.WorkingSetSize),
        mib(memory.PrivateUsage)
    );
}

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: constructed once on this test thread after successful initialization.
        unsafe { CoUninitialize() };
    }
}

fn window(api: &IUIAutomation, pid: u32) -> Option<IUIAutomationElement> {
    // SAFETY: COM is initialized on this thread. Limit the search to
    // top-level elements of the process we just launched.
    unsafe {
        let filter = api
            .CreatePropertyCondition(UIA_ProcessIdPropertyId, &VARIANT::from(pid as i32))
            .ok()?;
        let elements = api
            .GetRootElement()
            .ok()?
            .FindAll(TreeScope_Children, &filter)
            .ok()?;
        for i in 0..elements.Length().ok()? {
            let el = elements.GetElement(i).ok()?;
            if el.CurrentControlType().ok()? == UIA_WindowControlTypeId
                && !el.CurrentIsOffscreen().ok()?.as_bool()
            {
                return Some(el);
            }
        }
        None
    }
}

fn labelled(
    api: &IUIAutomation,
    root: &IUIAutomationElement,
    name: &str,
) -> Option<IUIAutomationElement> {
    // SAFETY: both objects belong to this apartment. The query only
    // checks for a label inside the test window and invokes no control.
    unsafe {
        let value = VARIANT::from(BSTR::from(name));
        let filter = api
            .CreatePropertyCondition(UIA_NamePropertyId, &value)
            .unwrap();
        root.FindFirst(TreeScope_Descendants, &filter).ok()
    }
}

fn wait_for(player: &mut Player, what: &str, check: impl Fn() -> bool) {
    let started = Instant::now();
    loop {
        assert!(
            player.0.try_wait().unwrap().is_none(),
            "player exited while waiting for {what}"
        );
        if check() {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(25),
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[test]
#[ignore = "requires test-spotirust-first-run.py and a disposable profile"]
fn signed_out_window() {
    let (exe, _slot) = isolated_pair();
    let dir = exe.parent().unwrap();
    let language = fs::read_to_string(dir.join("test-language")).unwrap();
    let (connect, ignore) = match language.as_str() {
        "ru" => ("Подключить Spotify", "Не открывать ссылку"),
        "en" => ("Connect Spotify", "Ignore link"),
        _ => panic!("unknown test language"),
    };
    // An existing directory skips profile adoption. Do not copy saved
    // window state, account registration or user settings on first run.
    let data = dir.join("spotifast-data");
    fs::create_dir(&data).unwrap();
    for sub in ["config", "state", "cache"] {
        fs::create_dir(data.join(sub)).unwrap();
    }
    fs::write(data.join("state/app.ron"), "{}").unwrap();
    let mut profile = serde_json::json!({
        "language": language,
        "keep_playing_in_background": false
    });
    // Cover a fresh profile and an inherited Spotifast default.
    if language == "ru" {
        profile["custom_titlebar"] = false.into();
    }
    fs::write(data.join("config/settings.json"), profile.to_string()).unwrap();
    // SAFETY: initialize and release on this thread. The UIA client drops first.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
    let _apartment = Apartment;
    // SAFETY: standard Windows UI Automation client in the current apartment.
    let api: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap() };
    for args in [
        &["--start-hidden", "spotify:playlist:AbC123"][..],
        &[
            "--route-web",
            "https://open.spotify.com/search/Radiohead/artists",
        ],
        &[],
    ] {
        let start = Instant::now();
        let mut player = Player(
            Command::new(&exe)
                .args(args)
                .current_dir(dir)
                .spawn()
                .unwrap(),
        );
        let pid = player.0.id();
        wait_for(&mut player, "main window", || window(&api, pid).is_some());
        let root = window(&api, pid).unwrap();
        let ready = || labelled(&api, &root, connect).is_some();
        let pending = || labelled(&api, &root, ignore);
        wait_for(&mut player, connect, ready);
        // Winit keeps WS_CAPTION and overrides WM_NCCALCSIZE. Measure the
        // actual client area on this fresh, non-maximized test desktop.
        let mut outer = windows::Win32::Foundation::RECT::default();
        let mut client = windows::Win32::Foundation::RECT::default();
        // SAFETY: UIA identified the running test window. Both outputs are writable.
        unsafe {
            let hwnd = root.CurrentNativeWindowHandle().unwrap();
            assert!(!hwnd.is_invalid());
            GetWindowRect(hwnd, &mut outer).unwrap();
            GetClientRect(hwnd, &mut client).unwrap();
        }
        let frame = (outer.bottom - outer.top) - (client.bottom - client.top);
        assert!(
            frame.abs() <= 2,
            "unexpected system frame height: {frame}px"
        );
        println!(
            "QA {args:?} sign-in detected at {} ms",
            start.elapsed().as_millis()
        );
        let launch = |args: &[&str]| run(&exe, args, Duration::from_secs(10));
        let stopped = || {
            let out = launch(&["now-playing", "--raw"]);
            assert!(out.status.success());
            assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "stopped");
        };
        stopped();
        if args.is_empty() {
            assert!(pending().is_none(), "pending link survived a restart");
            let profile = std::env::var("SPOTIRUST_QA_MEASURE").as_deref() == Ok("1");
            let playlist = "https://open.spotify.com/playlist/AbC123?si=fixture";
            let links = [
                playlist,
                playlist, // Reopening the exact same link after dismissal must work.
                "spotify:artist:4Z8W4fKeB5YxbusRsdQVPb",
                "https://open.spotify.com/intl-ru/album/6dVIqQ8qmQ5GBnJ9shOYGE?si=test",
                "spotify:search:Кино 1989",
                "spotify:collection:tracks",
                "https://open.spotify.com/intl-ru/search/AC%2FDC/tracks?si=fixture",
                "spotify:track:AbC123",
                "https://open.spotify.com/show/AbC123",
                "spotify:episode:AbC123",
                "spotify:user:zo%C3%A9~3",
                "https://open.spotify.com/intl-fr/user/zo%C3%A9~3?si=test",
            ];
            // Keep the measured workload identical to previous release runs.
            let workload = if profile {
                &[playlist; 20][..]
            } else {
                &links[..]
            };
            if profile {
                idle(&mut player, "before");
            }
            for (index, &link) in workload.iter().enumerate() {
                let i = index + 1;
                let begin = Instant::now();
                // Repeat the same playlist through the Windows router after
                // dismissing a direct link. Keep profiling runs comparable.
                let output = if !profile && index == 1 {
                    launch(&["--route-web", link])
                } else {
                    launch(&[link])
                };
                assert!(output.status.success(), "handoff failed: {link}");
                let forwarded = begin.elapsed();
                wait_for(&mut player, ignore, || pending().is_some());
                let detected = begin.elapsed();
                if !profile {
                    if index == 0 {
                        assert_eq!(launch(&["spotify:playlist:"]).status.code(), Some(2));
                        assert!(pending().is_some(), "invalid URI cleared a pending link");
                    }
                    stopped();
                }
                // SAFETY: invoke only the localized dismissal action in our child.
                unsafe {
                    let dismiss: IUIAutomationInvokePattern = pending()
                        .unwrap()
                        .GetCurrentPatternAs(UIA_InvokePatternId)
                        .unwrap();
                    let invoke = Instant::now();
                    dismiss.Invoke().unwrap();
                    if profile {
                        println!(
                            "QA cycle {i}: client {} ms, detected {} ms, UIA Invoke {} ms",
                            forwarded.as_millis(),
                            detected.as_millis(),
                            invoke.elapsed().as_millis()
                        );
                    }
                }
                wait_for(&mut player, "dismissal", || ready() && pending().is_none());
            }
            println!("QA {} forwarded links dismissed", workload.len());
            if profile {
                idle(&mut player, "after");
            } else {
                let rejected = launch(&["https://example.org/track/AbC123"]);
                assert_eq!(rejected.status.code(), Some(2));
                assert!(ready() && pending().is_none(), "unexpected link prompt");
            }
        } else {
            wait_for(&mut player, ignore, || pending().is_some());
            println!("QA cold link pending");
        }
        stopped();
        // SAFETY: close only the top-level window belonging to our live child.
        unsafe {
            let hwnd = root.CurrentNativeWindowHandle().unwrap();
            let mut owner = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut owner));
            assert_eq!(owner, pid);
            PostMessageW(Some(hwnd), WM_CLOSE, Default::default(), Default::default()).unwrap();
        }
        let start = Instant::now();
        while player.0.try_wait().unwrap().is_none() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "close did not exit"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(player.0.wait().unwrap().success());
    }
}
