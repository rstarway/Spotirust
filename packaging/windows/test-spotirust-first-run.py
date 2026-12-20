"""Launch the packaged player with an empty profile on a private Windows desktop."""
import argparse
import filecmp
import hashlib
import json
import mmap
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import uuid
import zipfile

import win32api
import win32con
import win32event
import win32file
import win32job
import win32process
import win32service


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def disk_sha256(path):
    """Read local release files independently of the Windows file cache."""
    digest = hashlib.sha256()
    remaining = path.stat().st_size
    handle = win32file.CreateFile(str(path), win32con.GENERIC_READ, win32con.FILE_SHARE_READ,
                                  None, win32con.OPEN_EXISTING, win32con.FILE_FLAG_NO_BUFFERING,
                                  None)
    try:
        with mmap.mmap(-1, 1024 * 1024) as block:
            # Windows aligns the anonymous mapping to its allocation granularity.
            while remaining:
                _, chunk = win32file.ReadFile(handle, block)
                size = len(chunk)
                if size != min(remaining, len(block)):
                    raise RuntimeError(f"Short or inconsistent read of {path.name}")
                digest.update(chunk)
                del chunk
                remaining -= size
    finally:
        handle.Close()
    return digest.hexdigest()


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    result = digest.hexdigest()
    if result != disk_sha256(path):
        raise RuntimeError(f"Cached and unbuffered reads differ for {path.name}. Stop packaging.")
    return result


def verify_checksums(dist):
    lines = (dist / "Spotirust-SHA256.txt").read_text(encoding="utf-8-sig").splitlines()
    names = ("Spotirust.exe", "Spotirust-Portable.zip", "Spotirust-Setup.exe")
    expected = {name: sha256(dist / name) for name in names}
    if sorted(lines) != sorted(f"{digest}  {name}" for name, digest in expected.items()):
        raise RuntimeError("candidate files do not match Spotirust-SHA256.txt")
    return expected


def stage_packages(dist, destination, version, expected):
    """Keep local test files out of the release and verify the actual copies."""
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as temp:
        ready = Path(temp) / "packages"
        ready.mkdir()
        lines = []
        for suffix in ("Setup.exe", "Portable.zip"):
            source = f"Spotirust-{suffix}"
            target = ready / f"Spotirust-{version}-Windows-x64-{suffix}"
            shutil.copyfile(dist / source, target)
            if sha256(target) != expected[source]:
                raise RuntimeError(f"{source} changed during verification or copying")
            lines.append(f"{expected[source]}  {target.name}\n")
        (ready / "SHA256SUMS.txt").write_text("".join(lines), encoding="utf-8", newline="\n")
        # Windows rename fails if the destination already exists.
        ready.rename(destination)
    print(f"PASS staged installer, portable ZIP and SHA256SUMS.txt in {destination}")


def package_version():
    metadata = subprocess.check_output(
        ["cargo", "metadata", "--locked", "--offline", "--no-default-features",
         "--no-deps", "--format-version", "1"], cwd=ROOT, creationflags=subprocess.CREATE_NO_WINDOW)
    package, = [item for item in json.loads(metadata)["packages"]
                if Path(item["manifest_path"]) == ROOT / "Cargo.toml"]
    return package["version"]


def verify_cli(binary, version):
    def output(flag):
        return subprocess.check_output(
            [binary, flag], cwd=binary.parent, timeout=15, encoding="utf-8",
            creationflags=subprocess.CREATE_NO_WINDOW).strip()

    if output("--version") != f"Spotirust {version}" or "Usage: Spotirust " not in output("--help"):
        raise RuntimeError(f"unexpected version or help for {binary.name}")


def build_receiver():
    result = subprocess.run(
        ["cargo", "test", "--locked", "--no-default-features", "--test", "windows_handoff",
         "--no-run", "--message-format=json"], cwd=ROOT, stdout=subprocess.PIPE,
        creationflags=subprocess.CREATE_NO_WINDOW)
    entries = [json.loads(line) for line in result.stdout.splitlines()]
    for item in entries:
        if item["reason"] == "compiler-message":
            print(item["message"]["rendered"], file=sys.stderr)
    result.check_returncode()
    exe, = [item["executable"] for item in entries if item.get("executable")
            and item["target"]["name"] == "windows_handoff"]
    return exe


def worker(name, app):
    current = win32service.GetThreadDesktop(win32api.GetCurrentThreadId())
    if (not name.startswith("SpotirustQA-") or
            win32service.GetUserObjectInformation(current, win32con.UOI_NAME) != name):
        raise RuntimeError("expected an isolated desktop")
    # First run creates the disposable profile. Only after the player exits
    # can the receiver own that same instance slot and inspect each command.
    with (app / "report.log").open("xb") as report:
        for case in ("first_run::signed_out_window", "isolated_receiver"):
            result = subprocess.run(
                [app / "receiver.exe", "--ignored", "--exact", case, "--nocapture"],
                cwd=app, stdout=report, stderr=subprocess.STDOUT,
                creationflags=subprocess.CREATE_NO_WINDOW, timeout=180)
            if result.returncode:
                return result.returncode
    return 0


def verify_payload(app, expected):
    for name, source in expected.items():
        if not filecmp.cmp(app / name, source, shallow=False):
            raise RuntimeError(f"unexpected package payload for {name}")


def exercise(app, receiver, language):
    if (app / "spotifast-data").exists():
        raise RuntimeError("expected a fresh profile")
    shutil.copyfile(receiver, app / "receiver.exe")
    (app / "spotifast-portable.txt").write_text("spotifast-portable-v1", encoding="ascii")
    (app / "test-language").write_text(language, encoding="ascii")
    name = "SpotirustQA-" + uuid.uuid4().hex
    desktop = win32service.CreateDesktop(name, 0, win32con.GENERIC_ALL, None)
    job = win32job.CreateJobObject(None, name + "-job")
    try:
        kind = win32job.JobObjectExtendedLimitInformation
        limits = win32job.QueryInformationJobObject(job, kind)
        limits["BasicLimitInformation"]["LimitFlags"] |= win32job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        win32job.SetInformationJobObject(job, kind, limits)
        info = win32process.STARTUPINFO()
        info.lpDesktop = name
        args = [sys.executable, str(Path(__file__).resolve()), "--worker", name, str(app)]
        handle, thread, _, _ = win32process.CreateProcess(
            sys.executable, subprocess.list2cmdline(args), None, None, False,
            win32con.CREATE_NO_WINDOW | win32con.CREATE_SUSPENDED, None, str(app), info)
        try:
            win32job.AssignProcessToJobObject(job, handle)
            win32process.ResumeThread(thread)
            if win32event.WaitForSingleObject(handle, 190000) == win32event.WAIT_TIMEOUT:
                raise TimeoutError("first run timed out")
            log = (app / "report.log").read_text(encoding="utf-8")
            if win32process.GetExitCodeProcess(handle) or log.count("test result: ok. 1 passed;") != 2:
                print(log, flush=True)
                raise RuntimeError("first run or link handoff failed")
            for line in log.splitlines():
                if line.startswith("QA ") or "Failed to parse" in line:
                    print(language, line, flush=True)
        finally:
            if win32event.WaitForSingleObject(handle, 0) == win32event.WAIT_TIMEOUT:
                win32process.TerminateProcess(handle, 1)
            thread.Close()
            handle.Close()
    finally:
        job.Close()
        desktop.CloseDesktop()


def main(dist, stage=None):
    dist = dist.resolve(strict=True)
    if stage is not None and stage.exists():
        raise FileExistsError(f"Choose a new staging directory: {stage}")
    checksums = verify_checksums(dist)
    subprocess.run([sys.executable, HERE / "notices.py", "--check"], cwd=ROOT, check=True)
    binary = dist / "Spotirust.exe"
    expected = {
        binary.name: binary,
        "LICENSE.txt": ROOT / "LICENSE",
        "THIRD-PARTY-NOTICES.txt": ROOT / "THIRD-PARTY-NOTICES.txt",
    }
    version = package_version()
    setup = runpy.run_path(str(HERE / "test-spotirust-setup.py"))
    with tempfile.TemporaryDirectory(prefix="SpotirustFirstRun-") as directory:
        work = Path(directory)
        portable = work / "Extracted ZIP" / "dist"
        with zipfile.ZipFile(dist / "Spotirust-Portable.zip") as archive:
            if sorted(archive.namelist()) != sorted(expected):
                raise RuntimeError("unexpected ZIP contents")
            archive.extractall(portable)
        verify_payload(portable, expected)
        installer_files = {**expected, "spotifast.ico": HERE / "spotifast.ico"}
        installer_files["spotirust-installer.txt"] = HERE / "spotirust-installer.txt"
        setup["verify_installer"](dist / "Spotirust-Setup.exe", work, installer_files)
        verify_cli(binary, version)
        verify_cli(portable / binary.name, version)
        print(f"PASS Spotirust {version} checksums, installer, ZIP and CLI in {dist}", flush=True)
        receiver = build_receiver()
        # Check the exact command delivered by the extracted binary before
        # testing the visible pending-link prompt in a signed-out window.
        handoff = subprocess.run(
            [receiver, "--ignored", "--exact", "packaged_windows_launch"],
            cwd=portable.parent, timeout=120, stdout=subprocess.PIPE,
            creationflags=subprocess.CREATE_NO_WINDOW)
        if handoff.returncode or b"test result: ok. 1 passed;" not in handoff.stdout:
            print(handoff.stdout.decode("utf-8", errors="replace"), flush=True)
            raise RuntimeError("packaged navigation test failed or did not run")
        print("PASS exact navigation commands from extracted ZIP", flush=True)
        exercise(portable, receiver, "ru")
        app = work / ("Spotirust QA " + uuid.uuid4().hex)
        installer = setup["stage"](work, app, None, payload_only=binary)
        flags = ("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART")
        setup["run"](installer, *flags, "/TASKS=keepintegration", "/DIR=" + str(app))
        try:
            # Use the same harness even if Cargo rebuilds it between runs.
            verify_payload(app, installer_files)
            exercise(app, portable / "receiver.exe", "en")
        finally:
            setup["remove_payload"](app, flags)
    print("PASS signed-out launches, restart, navigation-only handoff, dismissal and removal")
    if stage is not None:
        stage_packages(dist, stage, version, checksums)


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--worker":
        sys.exit(worker(sys.argv[2], Path(sys.argv[3])))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, default=ROOT / "dist",
                        help="trusted build directory produced by build-spotirust.ps1")
    parser.add_argument("--stage", type=Path,
                        help="copy verified packages to a new directory after all tests pass")
    options = parser.parse_args()
    main(options.dist, options.stage)
