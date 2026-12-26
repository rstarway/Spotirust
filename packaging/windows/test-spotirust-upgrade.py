"""Exercise in-place Windows upgrades with real binaries and isolated Inno registration."""
import argparse
import hashlib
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
# Pin the released portable executable to its matching installer script.
# Use blob IDs so the same test works across repositories with different histories.
BASELINES = {
    "57de105b8c6b83c3a79edbbbf89a7f34a12568ed7e9e22e66d12f719a7370d4b":
        ("Beta 1", "cc30f8d35a716ade137214d3fc107205fd3672c6"),
    "73edc8b71d784fedeba89b41d07005ca3683d03c37b96611fc857d52be5fc528":
        ("Beta 2", "939be29c648519525e27adf7eabc8dca6fe0cf83"),
    "e878c4681a7bd4cc5bbb12e45e3102d574470f164c162808b6816b025b80cccc":
        ("Beta 2.1", "939be29c648519525e27adf7eabc8dca6fe0cf83"),
    "9182257383d419e4ef2660ebf7d147cbf1d43b985c8a21e3497fdc9528137149":
        ("0.2.0 Beta 1", "d1d7622c0510992150d4623417a4f56f8c2d4a8f"),
    "3df0b735ac8b2f3800fac0049786f8e7c5f3d947cf576962462aa9186898b250":
        ("0.2.0", "d1d7622c0510992150d4623417a4f56f8c2d4a8f"),
}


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
    if "// Start of replacement preflight." in source:
        preflight = source.split("// Start of replacement preflight.", 1)[1]
        code += "\n" + preflight[preflight.index("type\n"):preflight.index("// End of replacement preflight.")]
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


def snapshot(app):
    return {p.name: hashlib.sha256(p.read_bytes()).digest()
            for p in app.iterdir() if p.is_file()}


def registration(key):
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as entry:
        values = {}
        for i in range(winreg.QueryInfoKey(entry)[1]):
            name, value, kind = winreg.EnumValue(entry, i)
            values[name] = (value, kind)
        return values


def test(old, new):
    digest = hashlib.sha256(old.read_bytes()).hexdigest()
    if digest not in BASELINES:
        raise ValueError("Expected a known released Windows executable")
    if hashlib.sha256(new.read_bytes()).hexdigest() == digest:
        raise ValueError("The candidate must differ from the installed executable")
    label, blob = BASELINES[digest]
    source = subprocess.check_output(["git", "cat-file", "blob", blob],
                                     cwd=ROOT).decode("utf-8-sig")
    current = (HERE / "spotirust.iss").read_text(encoding="utf-8-sig")
    def appid(text):
        return next(line for line in text.splitlines() if line.startswith("AppId="))
    if appid(source) != appid(current):
        raise AssertionError(f"{label} AppId changed")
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
                raise AssertionError(f"{label} fixture failed")
            icon.unlink()
            personal = app / "user-file"
            personal.write_bytes(b"keep")
            # A hidden or unrelated file lock must block *before* any payload
            # changes. Preserve the registered destination for the retry.
            log = base / "blocked.log"
            original = snapshot(app)
            before_lock = registration(key)
            with exe.open("rb"):
                result = subprocess.run([after, *FLAGS, "/LOG=" + str(log)], timeout=90,
                                        creationflags=subprocess.CREATE_NO_WINDOW)
            messages = log.read_text(encoding="utf-8-sig", errors="replace")
            if not result.returncode or "replacement blocked before file changes" not in messages:
                raise AssertionError(messages[-1500:])
            if snapshot(app) != original or icon.exists() or default.exists():
                raise AssertionError("Setup changed the installation while the file was locked")
            if registration(key) != before_lock:
                raise AssertionError("Setup changed the uninstall entry while the file was locked")
            print("PASS", label, "lock left files and registration intact")
            run(after, *FLAGS)
            if default.exists() or exe.read_bytes() != new.read_bytes():
                raise AssertionError(f"Upgrade did not replace {label} in place")
            if icon.exists() or personal.read_bytes() != b"keep":
                raise AssertionError("Upgrade changed user data or recreated a removed shortcut")
            if (app / "spotirust-installer.txt").read_bytes() != (HERE / "spotirust-installer.txt").read_bytes():
                raise AssertionError("Missing installer marker")
            version, _ = registration(key)["DisplayVersion"]
            reported = subprocess.check_output(
                [exe, "--version"], cwd=app, timeout=15, encoding="utf-8",
                creationflags=subprocess.CREATE_NO_WINDOW).strip()
            if not version or reported != f"Spotirust {version}":
                raise AssertionError(f"DisplayVersion {version!r} does not match {reported!r}")
            print("PASS", label, "upgraded in place to", version)
        finally:
            for path in (app, default):
                if list(path.glob("unins*.exe")):
                    TOOLS["remove_payload"](path, FLAGS)
        if exe.exists() or personal.read_bytes() != b"keep":
            raise AssertionError("Unexpected uninstall result")
        try:
            registration(key)
        except FileNotFoundError:
            pass
        else:
            raise AssertionError("Uninstall left the registration behind")
        print("PASS single uninstall cleared registration and preserved unrelated data")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    args = parser.parse_args()
    test(args.old.resolve(strict=True), args.new.resolve(strict=True))
