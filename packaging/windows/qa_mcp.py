# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp==1.30.0", "pywin32==312", "pillow==13.0.0"]
# ///
"""Local visual QA for the Windows demo. Use stdio only."""
from pathlib import Path
import subprocess
import tempfile
from typing import Literal
import uuid

import win32con
import win32event
import win32job
import win32process
import win32service
from mcp.server.fastmcp import FastMCP, Image

ROOT = Path(__file__).resolve().parents[2]
server = FastMCP("Spotirust QA")
Language = Literal["ru", "en"]
Screen = Literal["home", "settings", "menu", "liked", "playlist", "album", "artist",
                 "search", "queue", "login", "playing-next", "personalized-home",
                 "made-for-you", "top-mixes", "recent", "top-artists", "top-songs",
                 "new-releases", "artist-banner", "playlist-banner", "liked-by-artist", "profile",
                 "albums", "artists", "podcasts", "episodes", "profile-empty", "profile-library",
                 "artist-about", "artist-audience", "artist-playlists", "long-now-playing", "long-now-playing-wide",
                 "profile-following", "profile-search", "now-credits", "now-credits-local", "now-credits-narrow",
                 "artist-upcoming", "artist-limited", "artist-error"]
PAGES = {"menu": "home", "login": "home", "playing-next": "home",
         "playlist": "playlist:pl1", "playlist-banner": "playlist:pl1",
         "album": "album:alb0", "artist": "artist:art0",
         "personalized-home": "home", "made-for-you": "home:made-for-you",
         "top-mixes": "home:top-mixes", "recent": "home:recent",
         "top-artists": "home:top-artists", "artist-banner": "artist:art0",
         "liked-by-artist": "liked-artist:art0", "profile": "user:demo",
         "profile-empty": "user:demo", "profile-library": "user:demo", "artist-about": "artist:art0", "artist-audience": "artist:art0", "artist-playlists": "artist:art0",
         "long-now-playing": "home", "long-now-playing-wide": "home",
         "profile-search": "search", "profile-following": "user:demo", "now-credits": "home",
         "now-credits-local": "home", "now-credits-narrow": "home",
         "artist-upcoming": "artist:art0", "artist-limited": "artist:art0",
         "artist-error": "artist:art0"}
SURFACES = {"login": "signed-out", "profile": "profile-preview"}
for preset in ("playing-next", "personalized-home", "artist-banner", "playlist-banner",
               "profile-empty", "profile-library", "profile-following", "profile-search", "artist-about", "artist-audience", "artist-playlists",
               "artist-upcoming", "artist-limited", "artist-error", "long-now-playing",
               "long-now-playing-wide", "now-credits", "now-credits-local", "now-credits-narrow"):
    SURFACES[preset] = preset


def private_run(exe, arguments, folder, observe=None, timeout_ms=45000):
    """No desktop switch. Closing the job terminates only this test process tree."""
    name = "SpotirustQA-" + uuid.uuid4().hex
    desktop = win32service.CreateDesktop(name, 0, win32con.GENERIC_ALL, None)
    job = win32job.CreateJobObject(None, name + "-job")
    try:
        cls = win32job.JobObjectExtendedLimitInformation
        limits = win32job.QueryInformationJobObject(job, cls)
        limits["BasicLimitInformation"]["LimitFlags"] |= win32job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        win32job.SetInformationJobObject(job, cls, limits)
        info = win32process.STARTUPINFO()
        info.lpDesktop = name
        process, thread, _, _ = win32process.CreateProcess(
            str(exe), subprocess.list2cmdline([str(exe), *arguments]), None, None, False,
            win32con.CREATE_SUSPENDED | win32con.CREATE_NO_WINDOW, None, str(folder), info)
        try:
            win32job.AssignProcessToJobObject(job, process)
            win32process.ResumeThread(thread)
            if observe:
                observe(desktop)
            if win32event.WaitForSingleObject(process, timeout_ms) == win32event.WAIT_TIMEOUT:
                raise TimeoutError("The test window did not finish")
            code = win32process.GetExitCodeProcess(process)
            if code:
                raise RuntimeError(f"Test process exited with {code}")
        finally:
            thread.Close()
            process.Close()
    finally:
        job.Close()
        desktop.CloseDesktop()


@server.tool()
def preview(screen: Screen = "settings", language: Language = "ru",
            size: Literal["1024x700", "1280x800", "1380x1730", "1920x1080", "2560x1440", "3840x2160"] = "1280x800",
            light: bool = False,
            delay_ms: Literal[1700, 5000] = 1700,
            zoom_percent: Literal[100, 125, 150, 200, 250] = 100) -> Image:
    """Render at app zoom in a temporary profile. Windows display settings stay unchanged."""
    import json

    exe = ROOT / "target/spotirust-qa/spotirust-demo.exe"
    if not exe.exists():
        raise FileNotFoundError("Build the Windows demo first")
    with tempfile.TemporaryDirectory(prefix="SpotirustPreview-") as folder:
        shot = Path(folder) / "preview.png"
        if zoom_percent != 100:
            config = Path(folder) / "config"
            config.mkdir()
            (config / "settings.json").write_text(
                json.dumps({"zoom": zoom_percent / 100}), encoding="utf-8")
        args = ["--demo", "--demo-data", folder, "--demo-page", PAGES.get(screen, screen),
                "--demo-language", language, "--demo-size", size, "--demo-shot", str(shot),
                "--demo-shot-delay", str(delay_ms)]
        surfaces = ["light" if light else "system-dark"]
        if screen == "menu":
            args.extend(["--demo-click", "28,28"])
        if screen in SURFACES:
            surfaces.append(SURFACES[screen])
        args.extend(["--demo-show", ",".join(surfaces)])
        private_run(exe, args, folder)
        return Image(data=shot.read_bytes(), format="png")


def capture_window(hwnd):
    import ctypes
    import io
    import win32gui
    import win32ui
    from PIL import Image as Bitmap

    x, y, right, bottom = win32gui.GetClientRect(hwnd)
    width, height = right - x, bottom - y
    dc = win32gui.GetDC(hwnd)
    source = win32ui.CreateDCFromHandle(dc)
    target = source.CreateCompatibleDC()
    bitmap = win32ui.CreateBitmap()
    bitmap.CreateCompatibleBitmap(source, width, height)
    old = target.SelectObject(bitmap)
    try:
        if not ctypes.windll.user32.PrintWindow(hwnd, target.GetSafeHdc(), 3):
            raise RuntimeError("Unable to render the wizard")
        frame = Bitmap.frombuffer("RGB", (width, height), bitmap.GetBitmapBits(True),
                                  "raw", "BGRX", 0, 1)
        data = io.BytesIO()
        frame.save(data, format="PNG")
        return data.getvalue()
    finally:
        target.SelectObject(old)
        win32gui.DeleteObject(bitmap.GetHandle())
        target.DeleteDC()
        source.DeleteDC()
        win32gui.ReleaseDC(hwnd, dc)


@server.tool()
def installer_preview(language: Language = "ru", accept: bool = True,
                      theme: Literal["system", "light", "dark"] = "system") -> Image:
    """Preview Setup's final page in the disposable registry fixture."""
    import runpy
    import time
    import win32gui
    import winreg

    qa = runpy.run_path(str(Path(__file__).with_name("test-spotirust-setup.py")))
    with tempfile.TemporaryDirectory(prefix="SpotirustWizard-") as folder:
        work = Path(folder)
        token = uuid.uuid4().hex
        app = work / ("Spotirust QA " + token)
        scope = "Software\\SpotirustSetupQA-" + token
        setup = qa["stage"](work, app, scope)
        script = work / "packaging/windows/test.iss"
        src = script.read_text(encoding="utf-8-sig")
        if theme != "system":
            src = src.replace("WizardStyle=modern dynamic", "WizardStyle=modern " + theme)
            src = "\n".join(line for line in src.splitlines() if "DynamicDark=" not in line)
        # No shell launch or real player. Advance the fixture's own controls.
        src = src.replace("procedure CurPageChanged(", "procedure RenderFinish(")
        src = src.replace("CurPageChanged(wpFinished);", "RenderFinish(wpFinished);")
        src = src.replace("[Code]", """[Run]
Filename: "{app}\\Spotirust.exe"; Description: "{cm:LaunchApp}"; Flags: postinstall unchecked
[Code]""")
        src += """
procedure CurPageChanged(Page: Integer);
begin
  if Page = wpFinished then begin
    RenderFinish(Page);
    SaveStringToFile(ExpandConstant('{app}\\qa-window.txt'),
      IntToStr(WizardForm.Handle) + ' ' + IntToStr(WizardForm.NextButton.Handle), False);
  end else if Page <> wpInstalling then
    PostMessage(WizardForm.NextButton.Handle, $F5, 0, 0);
end;
"""
        script.write_text(src, encoding="utf-8-sig")
        qa["run"](qa["ISCC"], "/Q", script)
        shots = []

        def observe(desktop):
            marker = app / "qa-window.txt"
            for _ in range(200):
                time.sleep(0.1)
                if marker.exists():
                    break
            time.sleep(0.3)
            hwnd, finish = map(int, marker.read_text().split())
            if hwnd not in desktop.EnumDesktopWindows() or not win32gui.IsChild(hwnd, finish):
                raise RuntimeError("Wrong QA window")
            shots.append(capture_window(hwnd))
            win32gui.PostMessage(finish, win32con.BM_CLICK, 0, 0)

        try:
            with winreg.CreateKey(winreg.HKEY_CURRENT_USER, scope) as key:
                winreg.SetValueEx(key, "Fixture", 0, winreg.REG_SZ, token)
            args = ["/SP-", "/NORESTART", "/NOCLOSEAPPLICATIONS", "/DIR=" + str(app),
                    "/QAANSWER=" + ("6" if accept else "2"),
                    "/LANG=" + ("russian" if language == "ru" else "english")]
            private_run(setup, args, folder, observe)
            return Image(data=shots[0], format="png")
        finally:
            if (app / "Spotirust.exe").exists():
                qa["remove_payload"](app, ("/VERYSILENT", "/NORESTART", "/SUPPRESSMSGBOXES"))
            qa["clean"](scope)


@server.tool()
def link_status() -> dict[str, str]:
    """Read effective Windows associations without returning paths or opening links."""
    import ctypes as c
    import winreg

    protocol, fixed_id = 0x1000, 0x800
    executable, prog_id = 2, 20
    query = c.WinDLL("shlwapi").AssocQueryStringW
    query.argtypes = [c.c_uint, c.c_int, c.c_wchar_p, c.c_wchar_p, c.c_wchar_p, c.POINTER(c.c_uint)]
    query.restype = c.c_long

    def lookup(name, flags, kind):
        buf = c.create_unicode_buffer(32768)
        size = c.c_uint(len(buf))
        if query(flags, kind, name, None, buf, c.byref(size)) == 0:
            return buf.value
        return ""

    result = {}
    for scheme in ("spotify", "http", "https"):
        path = Path(lookup(scheme, protocol, executable))
        handler = lookup(scheme, protocol, prog_id)
        if path.name.casefold() == "spotirust.exe":
            state = "Spotirust" if path.is_file() else "missing Spotirust executable"
        elif handler.casefold() == "spotirust.web":
            state = "unexpected router executable"
        else:
            state = "other app" if handler or path.name else "unknown"
        result[scheme] = state
        if scheme == "spotify":
            continue
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Spotirust\WebCapabilities") as key:
                saved, kind = winreg.QueryValueEx(key, scheme)
        except OSError:
            result[scheme + "_fallback"] = "not recorded"
            continue
        valid = kind == winreg.REG_SZ and saved and saved.casefold() != "spotirust.web"
        previous = Path(lookup(saved, fixed_id, executable)) if valid else Path()
        result[scheme + "_fallback"] = (
            "executable found" if previous.is_absolute() and previous.is_file() else "unavailable"
        )
    return result


@server.tool()
def verify_handoff() -> str:
    """Check links in a disposable single-instance receiver without a browser or playback."""
    import runpy

    qa = runpy.run_path(str(Path(__file__).with_name("test-spotirust-first-run.py")))
    receiver = qa["build_receiver"]()
    if not (ROOT / "dist/Spotirust.exe").is_file():
        raise FileNotFoundError("Build the Windows package first")
    private_run(receiver, ["--ignored", "--exact", "packaged_windows_launch"], ROOT, timeout_ms=100000)
    return "Packaged player delivered navigation commands only. No live Discord click."


if __name__ == "__main__":
    server.run(transport="stdio")
