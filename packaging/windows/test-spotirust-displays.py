"""Measure a packaged Windows player on a private or visible desktop with synthetic input.

Uses the same Python environment as qa_mcp.py. No pointer injection, protocol
registration, desktop switch or access to the installed player's data.
"""
import argparse
import ctypes
from ctypes import wintypes
import json
import mmap
import os
from pathlib import Path
import re
import runpy
import subprocess
import tempfile
import time
import zipfile

import pywintypes
import win32api
import win32con
import win32gui
import win32process

import qa_mcp

HERE = Path(__file__).resolve().parent
resident_pages = runpy.run_path(str(HERE / "test-spotirust-runtime.py"))["resident_pages"]
verify = runpy.run_path(str(HERE / "test-spotirust-first-run.py"))["verify_checksums"]
user = ctypes.windll.user32
user.GetDpiForWindow.argtypes = [ctypes.c_void_p]


class IconIdentifier(ctypes.Structure):
    _fields_ = [("size", wintypes.DWORD), ("hwnd", wintypes.HWND),
                ("uid", wintypes.UINT), ("guid", ctypes.c_byte * 16)]


def registered(icon):
    rect = wintypes.RECT()
    query = ctypes.windll.shell32.Shell_NotifyIconGetRect
    query.argtypes = [ctypes.POINTER(IconIdentifier), ctypes.POINTER(wintypes.RECT)]
    query.restype = ctypes.c_long
    return query(ctypes.byref(icon), ctypes.byref(rect)) == 0


def tray_icon(pid):
    icons = []

    def visit(hwnd, _):
        if (win32process.GetWindowThreadProcessId(hwnd)[1] == pid
                and win32gui.GetClassName(hwnd) == "tray_icon_app"):
            # In tray-icon 0.27 the public ID consumes counter 1 and the
            # first native icon uses 2. Review this when updating the crate.
            icons.append(IconIdentifier(ctypes.sizeof(IconIdentifier), hwnd, 2))
        return True

    win32gui.EnumWindows(visit, None)
    if len(icons) != 1 or not registered(icons[0]):
        raise RuntimeError("Expected one Explorer tray icon for the test player")
    return icons[0]


def window_on(desktop, process):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        try:
            if process is None:
                windows = desktop.EnumDesktopWindows()
            else:
                if process.poll() is not None:
                    raise RuntimeError("The test player exited before drawing a window")
                windows = []

                def visit(hwnd, _):
                    if win32process.GetWindowThreadProcessId(hwnd)[1] == process.pid:
                        windows.append(hwnd)
                    return True

                win32gui.EnumWindows(visit, None)
        except pywintypes.error as error:
            if error.winerror:
                raise
            windows = []
        visible = [int(w) for w in windows if win32gui.IsWindowVisible(w)
                   and win32gui.GetClientRect(w)[2] >= 600]
        if len(visible) == 1:
            return visible[0]
        time.sleep(0.1)
    raise RuntimeError("Missing or ambiguous test application window")


def exercise(desktop, exe, scales, process=None):
    hwnd = window_on(desktop, process)
    pid = win32process.GetWindowThreadProcessId(hwnd)[1]
    handle = win32api.OpenProcess(win32con.PROCESS_QUERY_INFORMATION | win32con.PROCESS_VM_READ,
                                  False, pid)
    try:
        if Path(win32process.GetModuleFileNameEx(handle, 0)).resolve() != exe.resolve():
            raise RuntimeError("Unexpected test player")
        time.sleep(2)
        areas = [win32api.GetMonitorInfo(m[0])["Work"] for m in win32api.EnumDisplayMonitors()]
        if not areas:
            raise RuntimeError("No displays")
        # Follow a real move back to the first display. Leave all OS settings alone.
        for left, top, right, bottom in areas + (areas[:1] if len(areas) > 1 else []):
            width, height = min(right - left - 12, 1250), min(bottom - top - 24, 800)
            win32gui.SetWindowPos(hwnd, 0, left + 6, top + 6, width, height,
                                  win32con.SWP_NOZORDER | win32con.SWP_NOACTIVATE)
            time.sleep(1.0)
            x, y, x2, y2 = win32gui.GetWindowRect(hwnd)
            if not (left <= (x + x2) // 2 < right and top <= (y + y2) // 2 < bottom):
                raise RuntimeError("Window missed the requested monitor")
            dpi = user.GetDpiForWindow(hwnd)
            if not dpi:
                raise RuntimeError("No DPI for the player")
            scales.add(dpi)
            # Queue client messages only for this exact temporary window.
            # Do not use SetCursorPos, SendInput, focus changes or global keys.
            # Keep a burst active across multiple draws on fast displays.
            for n in range(900):
                if win32process.GetWindowThreadProcessId(hwnd)[1] != pid:
                    raise RuntimeError("Test player exited during sampling")
                point = win32api.MAKELONG(60 + n % 220, 80 + n % 32)
                win32gui.PostMessage(hwnd, win32con.WM_MOUSEMOVE, 0, point)
                time.sleep(0.002)
            time.sleep(0.5)
            working = win32process.GetProcessMemoryInfo(handle)["WorkingSetSize"]
            entries = resident_pages(ctypes.c_void_p(int(handle)), working)
            private = sum(not (page & (1 << 8)) for page in entries) * mmap.PAGESIZE
            print(f"monitor={left},{top} window={x2-x}x{y2-y} dpi={dpi} "
                  f"private_mib={private/2**20:.2f} working_mib={working/2**20:.2f}", flush=True)
        if win32process.GetWindowThreadProcessId(hwnd)[1] != pid:
            raise RuntimeError("Test player exited before close")
        # A private desktop has no Explorer notification area.
        icon = tray_icon(pid) if process is not None else None
        win32gui.PostMessage(hwnd, win32con.WM_CLOSE, 0, 0)
        return icon
    finally:
        handle.Close()


def visible_run(exe, scales):
    info = subprocess.STARTUPINFO()
    info.dwFlags = subprocess.STARTF_USESHOWWINDOW
    info.wShowWindow = win32con.SW_SHOWNOACTIVATE
    log = exe.parent / "tray.log"
    with log.open("wb") as errors, subprocess.Popen(
            [exe], cwd=exe.parent, startupinfo=info, stderr=errors,
            creationflags=subprocess.CREATE_NO_WINDOW) as child:
        try:
            icon = exercise(None, exe, scales, child)
            if child.wait(timeout=15):
                raise RuntimeError("The test player exited abnormally")
        finally:
            if child.poll() is None:
                child.terminate()
    if b"Error removing system tray icon" in log.read_bytes():
        raise RuntimeError("Tray removal failed on the visible desktop")
    deadline = time.monotonic() + 4
    while registered(icon):
        if time.monotonic() > deadline:
            raise RuntimeError("Explorer kept the test icon after exit")
        time.sleep(0.1)
    print("PASS Explorer reported the test icon before close and removed it on exit")


def check_timings(log, scales):
    """Require independent UI samples at every scale reported by Windows."""
    for dpi in sorted(scales):
        for metric in ("input_to_output", "consecutive_input_frames"):
            sample = re.search(rf"window_timing metric={metric} count=(\d+) median_us=(\d+) "
                               rf"p95_us=(\d+) max_us=(\d+) dpi={dpi}\b", log)
            if not sample or int(sample[1]) < 30:
                raise RuntimeError(f"Too few active frames for {metric} at {dpi} DPI")
            print(sample[0])


def run(dist, require_mixed, visible):
    verify(dist)
    scales = set()
    with tempfile.TemporaryDirectory(prefix="SpotirustDisplays-") as work:
        app = Path(work)
        with zipfile.ZipFile(dist / "Spotirust-Portable.zip") as archive:
            if sorted(archive.namelist()) != ["LICENSE.txt", "Spotirust.exe", "THIRD-PARTY-NOTICES.txt"]:
                raise RuntimeError("Unexpected portable package")
            archive.extractall(app)
        exe = app / "Spotirust.exe"
        data = app / "spotifast-data"
        for name in ("config", "cache", "state"):
            (data / name).mkdir(parents=True)
        (app / "spotifast-portable.txt").write_text("spotifast-portable-v1")
        (data / "config/settings.json").write_text(json.dumps({
            "keep_playing_in_background": False, "language": "ru"
        }))
        (data / "state/app.ron").write_text("{}")
        os.environ["SPOTIRUST_QA_TIMINGS"] = "1"
        try:
            if visible:
                visible_run(exe, scales)
            else:
                qa_mcp.private_run(exe, [], work, lambda desktop: exercise(desktop, exe, scales), 15000)
        finally:
            # A failed run can leave the Windows job closing asynchronously.
            time.sleep(0.65)
        log = (data / "state/spotifast.log").read_text(encoding="utf-8", errors="replace")
        check_timings(log, scales)
    if len(scales) < 2:
        print("INCOMPLETE mixed DPI requires two different Windows display scales")
        if require_mixed:
            raise SystemExit(2)
    else:
        print("PASS observed different native DPI values on the same window")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, required=True)
    parser.add_argument("--require-mixed-dpi", action="store_true")
    parser.add_argument("--visible", action="store_true",
                        help="move a disposable signed-out window across the visible desktop")
    args = parser.parse_args()
    if not user.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4)):
        raise ctypes.WinError()
    run(args.dist.resolve(strict=True), args.require_mixed_dpi, args.visible)
