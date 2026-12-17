"""Exercise the Beta 1 upgrade with real binaries and isolated Inno registration."""
import argparse
from pathlib import Path
import runpy
import shutil
import subprocess
import tempfile
import uuid
import winreg

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
TOOLS = runpy.run_path(str(HERE / "test-spotirust-setup.py"))
run = TOOLS["run"]
FLAGS = ("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/NOCLOSEAPPLICATIONS")
OLD = "300798f78649ea89ff62739373cdce4218529ebe"


def compile_setup(folder, source, binary, token, default, desktop):
    windows = folder / "packaging/windows"
    dest = folder / "target/release"
    windows.mkdir(parents=True)
    dest.mkdir(parents=True)
    shutil.copyfile(binary, dest / "spotifast.exe")
    for item in ["LICENSE", "THIRD-PARTY-NOTICES.txt"]:
        shutil.copyfile(ROOT / item, folder / item)
    for item in ["spotifast.ico", "spotify_icon.png", "spotirust-installer.txt"]:
        shutil.copyfile(HERE / item, windows / item)
    # Keep Inno's real previous-install detection, but no real shell commands,
    # registry integration, app launch or user shortcuts.
    head, rest = source.split("[Icons]")
    icons = rest.split("[Run]")[0]
    code = ""
    if "function OfferDesktopIcon:" in source:
        code = "function OfferDesktopIcon:" + source.split("function OfferDesktopIcon:")[1].split("end;", 1)[0] + "end;"
    overrides = {"AppId": token, "DefaultDirName": str(default),
                 "CloseApplications": "no", "ChangesAssociations": "no"}
    lines = []
    for line in head.splitlines():
        key = line.partition("=")[0]
        if key in overrides:
            line = key + "=" + overrides.pop(key)
        lines.append(line)
    if overrides:
        raise RuntimeError("Unrecognized Setup section")
    icons = icons.replace("{autodesktop}", str(desktop)).replace("{autoprograms}", str(folder / "menu"))
    script = windows / "qa.iss"
    script.write_text("\n".join(lines) + "\n[Icons]" + icons + "\n[Code]\n" + code, encoding="utf-8-sig")
    run(TOOLS["ISCC"], "/Q", script)
    return folder / "dist/Spotirust-Setup.exe"


def test(old, new):
    source = subprocess.check_output(["git", "show", OLD + ":packaging/windows/spotirust.iss"],
                                     cwd=ROOT).decode("utf-8-sig")
    current = (HERE / "spotirust.iss").read_text(encoding="utf-8-sig")
    def appid(text):
        return next(line for line in text.splitlines() if line.startswith("AppId="))
    if appid(source) != appid(current):
        raise AssertionError("Beta 1 AppId changed")
    with tempfile.TemporaryDirectory(prefix="SpotirustUpgrade-") as tmp:
        base = Path(tmp)
        app = base / "Music Музыка" / "Spotirust"
        default = base / "Unused default"
        token = "SpotirustUpgrade-" + uuid.uuid4().hex
        key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall" + "\\" + token + "_is1"
        desktop = base / "desktop"
        desktop.mkdir()
        icon = desktop / "Spotirust.lnk"
        before = compile_setup(base / "old", source, old, token, default, desktop)
        after = compile_setup(base / "new", current, new, token, default, desktop)
        try:
            run(before, *FLAGS, "/DIR=" + str(app), "/TASKS=desktopicon")
            exe = app / "Spotirust.exe"
            if exe.read_bytes() != old.read_bytes() or not icon.exists():
                raise AssertionError("Beta 1 fixture failed")
            icon.unlink()
            personal = app / "user-file"
            personal.write_bytes(b"keep")
            run(after, *FLAGS)
            if default.exists() or exe.read_bytes() != new.read_bytes():
                raise AssertionError("Upgrade did not replace Beta 1 in place")
            if icon.exists() or personal.read_bytes() != b"keep":
                raise AssertionError("Upgrade changed user data or recreated a removed shortcut")
            if (app / "spotirust-installer.txt").read_bytes() != (HERE / "spotirust-installer.txt").read_bytes():
                raise AssertionError("Missing installer marker")
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as entry:
                version = winreg.QueryValueEx(entry, "DisplayVersion")[0]
                if version not in subprocess.check_output([exe, "--version"], text=True):
                    raise AssertionError("Wrong DisplayVersion")
            print("PASS Beta 1 upgraded in place to", version)
        finally:
            for path in (app, default):
                if list(path.glob("unins*.exe")):
                    TOOLS["remove_payload"](path, FLAGS)
        if exe.exists() or personal.read_bytes() != b"keep":
            raise AssertionError("Unexpected uninstall result")
        print("PASS single uninstall preserved unrelated data")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    args = parser.parse_args()
    test(args.old.resolve(strict=True), args.new.resolve(strict=True))
