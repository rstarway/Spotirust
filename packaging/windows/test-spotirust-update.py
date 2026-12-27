"""Exercise a Windows update without publishing or accessing the signing key.

Run with a trusted, locally built package. Requires x64 Python, pywin32,
cryptography, Rust and Inno Setup. The old process is the updater example.
The new process is the packaged player with a disposable portable profile.
With --publisher, verify a local signed release and stop before installation.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile
import time
import uuid

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey
import win32api
import win32con
import win32event
import win32gui
import win32job
import win32process
import win32service

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SETUP = runpy.run_path(str(HERE / "test-spotirust-setup.py"))
PACKAGE = runpy.run_path(str(HERE / "test-spotirust-first-run.py"))


# Deliberately different from defaults so a reset cannot pass this check.
PREFERENCES = {
    "language": "ru",
    "theme": "light",
    "keep_playing_in_background": False,
    "sidebar_width": 314,
    "queue_width": 396,
    "zoom": 1.25,
}


def check_preferences(app):
    path = app / "spotifast-data/config/settings.json"
    saved = json.loads(path.read_text(encoding="utf-8"))
    changed = [key for key, value in PREFERENCES.items()
               if saved.get(key) != value or isinstance(saved[key], bool) != isinstance(value, bool)]
    if changed:
        raise RuntimeError("Update changed preferences: " + ", ".join(changed))
    # A clean exit expands the sparse fixture. An untouched input file alone
    # would not prove the updated player used this profile.
    if "lyrics_width" not in saved:
        raise RuntimeError("The relaunched player did not save its preferences")
    print("PASS language, theme, zoom, panel widths and close behavior survived the update")


def fixture(work):
    app = work / "app"
    app.mkdir()
    # A missing data directory would try to adopt installed credentials.
    data = app / "spotifast-data"
    for folder in ("config", "cache", "state"):
        (data / folder).mkdir(parents=True)
    (data / "state/app.ron").write_text("{}", encoding="ascii")
    (data / "config/settings.json").write_text(json.dumps(PREFERENCES), encoding="ascii")
    shutil.copyfile(HERE / "spotirust-installer.txt", app / "spotirust-installer.txt")
    return app


def check_publisher(dist, version, checksums):
    """Check both release assets, then let the real updater stage the installer."""
    feed = dist / "signed"
    stem = f"spotirust-v{version}-x86_64-pc-windows-msvc"
    assets = {stem + "-setup.exe": "Spotirust-Setup.exe", stem + ".zip": "Spotirust-Portable.zip"}
    if {p.name for p in feed.iterdir()} != {*assets, "checksums.txt", "checksums.txt.sig"}:
        raise RuntimeError("Unexpected release file set")
    manifest = (feed / "checksums.txt").read_bytes()
    key = (ROOT / "assets/spotirust-update-key.hex").read_text(encoding="ascii")
    Ed25519PublicKey.from_public_bytes(bytes.fromhex(key)).verify(
        (feed / "checksums.txt.sig").read_bytes(), manifest)
    expected = "".join(f"{checksums[source]}  {name}\n" for name, source in assets.items())
    if manifest != expected.encode("ascii"):
        raise RuntimeError("Signed release differs from the tested build")
    for name, source in assets.items():
        if PACKAGE["sha256"](feed / name) != checksums[source]:
            raise RuntimeError(f"Payload mismatch: {name}")
    print("PASS publisher signature, setup and portable ZIP", version, flush=True)
    env = os.environ.copy()
    env.pop("SPOTIRUST_REHEARSAL_KEY", None)
    subprocess.run(["cargo", "build", "--locked", "--no-default-features", "--example",
                    "windows_update_probe", "--target-dir", str(ROOT / "target")],
                   cwd=ROOT, env=env, check=True)
    with tempfile.TemporaryDirectory(prefix="SpotirustPublisherQA-") as directory:
        app = fixture(Path(directory))
        exe = app / "Spotirust.exe"
        shutil.copyfile(ROOT / "target/debug/examples/windows_update_probe.exe", exe)
        subprocess.run([exe, feed], cwd=app, timeout=90, env=env, check=True,
                       creationflags=subprocess.CREATE_NO_WINDOW)
    print("PASS updater rejected altered data and staged the signed installer without launching it")


def prepare(work, binary, version):
    app = fixture(work)
    feed = work / "feed"
    feed.mkdir()
    pair = Ed25519PrivateKey.generate()
    public = pair.public_key().public_bytes_raw().hex()
    (work / "qa-key.txt").write_text(public, encoding="ascii")
    # The per-run public key is compiled into the example alone.
    subprocess.run(["cargo", "build", "--locked", "--no-default-features",
                    "--example", "windows_update_probe", "--target-dir", str(ROOT / "target")],
                   cwd=ROOT, env=dict(os.environ, SPOTIRUST_REHEARSAL_KEY=public), check=True)
    shutil.copyfile(ROOT / "target/debug/examples/windows_update_probe.exe", app / "Spotirust.exe")
    setup = SETUP["stage"](work, app, None, payload_only=binary, rehearsal=True)
    name = f"spotirust-v{version}-x86_64-pc-windows-msvc-setup.exe"
    setup = setup.rename(feed / name)
    manifest = f"{hashlib.sha256(setup.read_bytes()).hexdigest()}  {name}\n".encode()
    (feed / "checksums.txt").write_bytes(manifest)
    (feed / "checksums.txt.sig").write_bytes(pair.sign(manifest))
    return app, feed


def wait_for_receipt(app, version):
    deadline = time.monotonic() + 90
    while time.monotonic() < deadline:
        for report in app.glob("*/result.txt"):
            message = report.read_text(encoding="utf-8")
            if not message:
                continue
            if message != f"Updated to {version}" or not (report.parent / "started").exists():
                raise RuntimeError(f"Update failed: {message}")
            return
        time.sleep(0.1)
    for log in app.glob("*/helper.log"):
        print(log.read_text(encoding="utf-8", errors="replace")[-1500:])
    raise TimeoutError("The new player did not acknowledge the update")


def close_relaunched_player(desktop, job, exe):
    """Wait for a clean exit before asking Inno to remove the test files."""
    # The receipt can precede the first visible frame. Only address a window
    # on the disposable desktop, in this job, running this exact binary.
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        for hwnd in desktop.EnumDesktopWindows():
            if not win32gui.IsWindowVisible(hwnd) or win32gui.GetClientRect(hwnd)[2] < 600:
                continue
            pid = win32process.GetWindowThreadProcessId(hwnd)[1]
            access = win32con.SYNCHRONIZE | win32con.PROCESS_QUERY_INFORMATION | win32con.PROCESS_VM_READ
            process = win32api.OpenProcess(access, False, pid)
            try:
                if not win32job.IsProcessInJob(process, job):
                    continue
                image = Path(win32process.GetModuleFileNameEx(process, 0))
                if not image.samefile(exe) or win32process.GetWindowThreadProcessId(hwnd)[1] != pid:
                    continue
                win32gui.PostMessage(hwnd, win32con.WM_CLOSE, 0, 0)
                if win32event.WaitForSingleObject(process, 15000) != win32con.WAIT_OBJECT_0:
                    raise TimeoutError("Relaunched player did not exit after closing its window")
                if win32process.GetExitCodeProcess(process) != 0:
                    raise RuntimeError("Relaunched player exited abnormally")
                print("PASS normal player exit before uninstall", flush=True)
                return
            finally:
                process.Close()
        time.sleep(0.1)
    raise TimeoutError("Relaunched player did not show a window on the test desktop")


def exercise(app, feed, version, binary):
    name = "SpotirustQA-" + uuid.uuid4().hex
    desktop = win32service.CreateDesktop(name, 0, win32con.GENERIC_ALL, None)
    job = win32job.CreateJobObject(None, name + "-job")
    try:
        kind = win32job.JobObjectExtendedLimitInformation
        limits = win32job.QueryInformationJobObject(job, kind)
        limits["BasicLimitInformation"]["LimitFlags"] |= win32job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        win32job.SetInformationJobObject(job, kind, limits)
        exe = app / "Spotirust.exe"
        info = win32process.STARTUPINFO()
        info.lpDesktop = name
        args = [str(exe), str(feed), "--rehearse"]
        handle, thread, _, _ = win32process.CreateProcess(
            str(exe), subprocess.list2cmdline(args), None, None, False,
            win32con.CREATE_NO_WINDOW | win32con.CREATE_SUSPENDED, None, str(app), info)
        try:
            win32job.AssignProcessToJobObject(job, handle)
            win32process.ResumeThread(thread)
            if win32event.WaitForSingleObject(handle, 90000) == win32event.WAIT_TIMEOUT:
                raise TimeoutError("Old updater did not exit")
            if win32process.GetExitCodeProcess(handle):
                for log in app.glob("*/helper.log"):
                    print(log.read_text(encoding="utf-8", errors="replace")[-1500:])
                raise RuntimeError("The test feed or handoff failed")
            print("PASS rejected modified signature, manifest and installer, then handed off")
            wait_for_receipt(app, version)
            if PACKAGE["sha256"](exe) != PACKAGE["sha256"](binary):
                raise RuntimeError("The installed player differs from the release build")
            if not (app / "spotifast-portable.txt").is_file():
                raise RuntimeError("Missing portable marker")
            if not (app / "spotifast-data/state/spotifast.log").is_file():
                raise RuntimeError("No startup log in disposable profile")
            print("PASS installer replacement, player relaunch and first-frame receipt", version)
            close_relaunched_player(desktop, job, exe)
            check_preferences(app)
        finally:
            if win32event.WaitForSingleObject(handle, 0) == win32event.WAIT_TIMEOUT:
                win32process.TerminateProcess(handle, 1)
            thread.Close()
            handle.Close()
    finally:
        job.Close()
        desktop.CloseDesktop()


def main(dist, publisher):
    checksums = PACKAGE["verify_checksums"](dist)
    binary = dist / "Spotirust.exe"
    version = PACKAGE["package_version"]()
    if publisher:
        check_publisher(dist, version, checksums)
        return
    PACKAGE["verify_cli"](binary, version)
    with tempfile.TemporaryDirectory(prefix="SpotirustUpdateQA-") as directory:
        app, feed = prepare(Path(directory), binary, version)
        try:
            exercise(app, feed, version, binary)
        finally:
            if list(app.glob("unins*.exe")):
                SETUP["remove_payload"](app, ("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"))
                print("PASS removed the rehearsal installation", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, default=ROOT / "dist")
    parser.add_argument("--publisher", action="store_true",
                        help="verify dist/signed and stage the publisher build without installing it")
    args = parser.parse_args()
    main(args.dist.resolve(strict=True), args.publisher)
