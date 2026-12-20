"""Run the Windows installer lifecycle against a throwaway registry subtree.

Build the real registration code as a small example. Use a staged Inno script
with an isolated AppId, no shortcuts, no application launch or shell updates,
and no installer inventory entry. Never invoke a production installer here.
"""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import uuid
import winreg as reg

ROOT = Path(__file__).resolve().parents[2]
WINDOWS = ROOT / "packaging/windows"
ISCC = Path(os.environ["LOCALAPPDATA"]) / "Programs/Inno Setup 6/ISCC.exe"
CMD = r"Software\Classes\spotify\shell\open\command"
CLASS = r"Software\Classes\spotify"
ICON = CLASS + r"\DefaultIcon"
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
CHOICE = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\spotify\UserChoice"
APPS = r"Software\RegisteredApplications"
PROG = r"Software\Classes\Spotirust.spotify\shell\open\command"
BACKUP = r"Software\Spotirust\Backup"


def run(*args, expected=0):
    result = subprocess.run(args, cwd=ROOT, timeout=1800 if args[0] == "cargo" else 120,
                            creationflags=subprocess.CREATE_NO_WINDOW)
    if result.returncode != expected:
        raise AssertionError(f"{args[0]} returned {result.returncode}, expected {expected}")


def stage(work, app, scope, *, payload_only=None, rehearsal=False):
    # Recreate the relative source paths expected by the production script.
    win = work / "packaging/windows"
    dest = work / "target/release"
    win.mkdir(parents=True)
    dest.mkdir(parents=True)
    shutil.copyfile(payload_only or ROOT / "target/debug/examples/windows_setup_probe.exe",
                    dest / "spotifast.exe")
    for name in ("LICENSE", "THIRD-PARTY-NOTICES.txt"):
        shutil.copyfile(ROOT / name, work / name)
    for asset in ("spotifast.ico", "spotify_icon.png", "spotirust-installer.txt"):
        shutil.copyfile(WINDOWS / asset, win / asset)
    src = (WINDOWS / "spotirust.iss").read_text(encoding="utf-8-sig")
    # Only a fresh, accepted installation may offer an automatic handoff.
    finish = src.split("procedure CurPageChanged(", 1)[1].split("function AskLinkMode", 1)[0]
    if ("if OfferedWeb and not OpenedSettings and not WizardSilent then" not in finish
            or "OpenedSettings := True;" not in finish
            or "ChooseWebLinks(nil)" not in finish
            or "OfferedWeb := Result <> '';" not in src
            or "if WizardSilent or not WebReady then Exit;" not in src
            or "SiteButton.OnClick := @ChooseSite;" not in src
            or src.count("ms-settings:appsforwebsites") != 2):
        raise AssertionError("Unexpected consent or website handoff")
    uninstall = src.split("function ConfirmWebRemoval(", 1)[1].split("procedure CurUninstallStepChanged", 1)[0]
    if ("if UninstallSilent then Exit;" not in uninstall
            or "if Answer <> IDYES then Exit;" not in uninstall
            or "ms-settings:defaultapps" not in uninstall.split("if Answer <> IDYES then Exit;", 1)[1]):
        raise AssertionError("Opening browser settings on removal must require consent")
    before, rest = src.split("[Icons]\n")
    _, code = rest.split("[Code]\n")
    if payload_only is not None:
        # A first-run fixture installs the actual executable. Never run
        # its integration commands during installation or removal.
        code = ""
        before = before.replace(" Check: OfferDesktopIcon;", "")
    if rehearsal:
        if payload_only is None or scope is not None:
            raise ValueError("Update rehearsal needs an isolated payload")
        # Only the relaunched app sees the portable marker. The old probe
        # must still be detected as a Windows installation during handoff.
        marker = win / "spotifast-portable.txt"
        marker.write_text("spotifast-portable-v1", encoding="ascii")
        before += 'Source: "spotifast-portable.txt"; DestDir: "{app}"; Flags: ignoreversion\n'
        section = src.split("// Start of replacement preflight.", 1)[1]
        code = section[section.index("type\n"):section.index("// End of replacement preflight.")]
    replacements = {
        "AppId": "SpotirustQA-" + app.name[-32:],
        "DefaultDirName": str(app),
        "CloseApplications": "no",
        "ChangesAssociations": "no",
    }
    out = []
    for line in before.splitlines():
        key = line.partition("=")[0]
        if key in replacements:
            line = key + "=" + replacements.pop(key)
        if not payload_only and line.startswith("#define NumericVersion "):
            line = '#define NumericVersion "0.1.0.0"'
        if not payload_only and line.startswith("#define MyAppVersion "):
            line = '#define MyAppVersion "0.1.0"'
        out.append(line)
    if replacements:
        raise RuntimeError(f"unrecognized installer layout: {replacements}")
    out.insert(out.index("[Setup]") + 1, "CreateUninstallRegKey=no")
    if payload_only is None:
        if not scope:
            raise RuntimeError("missing registry scope")
        code = code.replace("HKCU, 'Software\\", "HKCU, '" + scope + "\\Software\\")
        # No fixture may launch Settings, even if a future change misses a guard.
        start = code.index("procedure OpenSettings(")
        end = code.index("procedure ChoosePlayer(", start)
        code = code[:start] + """
var
  QAChoice, QAOpened, QARemaining: Integer;
procedure OpenSettings(const Address, Help: string);
begin
  if Help <> 'BrowserManual' then RaiseException('Unexpected Settings launch');
  QAOpened := QAOpened + 1;
end;
""" + code[end:]
        # Exercise the interactive choice mapping without displaying a dialog.
        # This parameter exists only in the isolated installer.
        start = code.index("case TaskDialogMsgBox(")
        end = code.index(") of", start)
        code = (code[:start] + "case StrToInt(ExpandConstant('{param:QAANSWER|0}')" + code[end:])
        code = code.replace("if WizardSilent then",
                            "if WizardSilent and (ExpandConstant('{param:QAANSWER|}') = '') then")
        # Run the real removal decision for all choices without changing defaults.
        start = code.index("    Answer := TaskDialogMsgBox(")
        end = code.index("    if Answer = IDNO", start)
        code = code[:start] + "    Answer := QAChoice;\n" + code[end:]
        start = code.index("    if MsgBox(CustomMessage('Recheck')")
        end = code.index("    Result := True;", start)
        code = code[:start] + """
    if QAOpened > 2 then RaiseException('Repeated removal prompt');
    Http := False;
    Https := QARemaining > 0;
    QARemaining := QARemaining - 1;
""" + code[end:]
        code = code.replace("  if UninstallSilent then Exit;", """
  QAChoice := IDYES;
  QAOpened := 0;
  QARemaining := 1;
  if not ConfirmWebRemoval(False, False) then RaiseException('Unexpected prompt');
  if QAOpened <> 0 then RaiseException('Unexpected browser settings');
  if not ConfirmWebRemoval(True, True) then RaiseException('Restore failed');
  if QAOpened <> 2 then RaiseException('HTTPS recheck failed');
  QAOpened := 0;
  QAChoice := IDCANCEL;
  if ConfirmWebRemoval(True, False) or (QAOpened <> 0) then RaiseException('Cancel failed');
  QAChoice := IDNO;
  if not ConfirmWebRemoval(True, True) or (QAOpened <> 0) then RaiseException('Removal failed');
  if UninstallSilent then Exit;""")
        # Lay out the real finish controls without opening the user's desktop.
        code = code.replace("and RegisteredLinks and not WizardSilent then",
                            "and RegisteredLinks then")
        code = code.replace("WebReady := ApplyIntegration('--register-web-router');", """
    WebReady := ApplyIntegration('--register-web-router');
  if OfferedWeb then
  begin
    CurPageChanged(wpFinished);
    if WebReady then
    begin
      if WebButton = nil then RaiseException('Missing web button');
      if (SiteButton = nil) or (PlayerButton = nil) then RaiseException('Missing settings controls');
      if WebButton.Left + WebButton.Width > PlayerButton.Left then RaiseException('Overlapping buttons');
      if WebButton.Top + WebButton.Height > SiteButton.Top then RaiseException('Overlapping rows');
      if SiteButton.Top + SiteButton.Height > WizardForm.RunList.Top then
        RaiseException('Overlapping finish controls');
      if WizardForm.RunList.Height < ScaleY(20) then
        RaiseException('No space for launch checkbox');
    end;
  end;""")
    for line in code.splitlines():
        if "HKCU" in line and scope not in line:
            raise RuntimeError("unscoped registry operation")
    script = win / "test.iss"
    script.write_text("\n".join(out) + "\n[Code]\n" + code, encoding="utf-8-sig")
    run(ISCC, "/Q", script)
    return work / "dist/Spotirust-Setup.exe"


def remove_payload(app, flags):
    uninstaller, = app.glob("unins*.exe")
    run(uninstaller, *flags)
    for _ in range(50):
        if not (app / "Spotirust.exe").exists() and not uninstaller.exists():
            return
        time.sleep(0.1)
    remaining = [p.name for p in (app / "Spotirust.exe", uninstaller) if p.exists()]
    raise AssertionError(f"uninstall incomplete, remaining files: {remaining}")


def clean(scope):
    # Delete only the randomly named test tree, never its parent.
    def remove(path):
        with reg.OpenKey(reg.HKEY_CURRENT_USER, path) as key:
            children = [reg.EnumKey(key, i) for i in range(reg.QueryInfoKey(key)[0])]
        for child in children:
            remove(path + "\\" + child)
        reg.DeleteKey(reg.HKEY_CURRENT_USER, path)
    prefix = "Software\\SpotirustSetupQA-"
    if not scope.startswith(prefix) or uuid.UUID(scope[len(prefix):]).hex != scope[len(prefix):]:
        raise RuntimeError("bad fixture name")
    remove(scope)


def verify_installer(setup, work, expected):
    """Read payload digests in verification mode, before the wizard can install files."""
    log = work / "payload check.log"
    run(setup, "/SPOTIRUSTVERIFY=1", "/SP-", "/LANG=english", "/NOCLOSEAPPLICATIONS",
        "/NORESTART", "/LOG=" + str(log), expected=1)
    output = log.read_text(encoding="utf-8-sig").lower().splitlines()
    for name, source in expected.items():
        digest = hashlib.sha256(source.read_bytes()).hexdigest()
        marker = f" spotirust payload {name} {digest}".lower()
        if sum(line.endswith(marker) for line in output) != 1:
            raise AssertionError(f"unverified setup payload: {name}")


def exercise(root, setup, app):
    def get(path, name=""):
        try:
            with reg.OpenKey(root, path) as key:
                return reg.QueryValueEx(key, name)
        except FileNotFoundError:
            return None

    def put(path, name, value, kind=reg.REG_SZ):
        with reg.CreateKey(root, path) as key:
            reg.SetValueEx(key, name, 0, kind, value)

    def clear(path, name):
        with reg.OpenKey(root, path, 0, reg.KEY_SET_VALUE) as key:
            reg.DeleteValue(key, name)

    def check(path, name="", value=None, kind=reg.REG_SZ):
        actual = get(path, name)
        expected = (value, kind) if value is not None else None
        if actual != expected:
            raise AssertionError(f"{path} {name} expected {expected}, got {actual}")

    flags = ("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART")
    exe = app / "Spotirust.exe"
    command = f'"{exe}" "%1"'
    payload = (
        (exe, ROOT / "target/debug/examples/windows_setup_probe.exe"),
        (app / "LICENSE.txt", ROOT / "LICENSE"),
        (app / "THIRD-PARTY-NOTICES.txt", ROOT / "THIRD-PARTY-NOTICES.txt"),
        (app / "spotifast.ico", WINDOWS / "spotifast.ico"),
        (app / "spotirust-installer.txt", WINDOWS / "spotirust-installer.txt"),
    )

    # Verify the installer itself without entering the installation path.
    verify_installer(setup, app.parent, {target.name: source for target, source in payload})
    if app.exists():
        raise AssertionError("payload verification started installation")
    check(CMD)
    check(RUN, "Spotirust")
    print("PASS installer payload check leaves files and settings untouched")

    def install(tasks=None):
        opts = [] if tasks is None else ["/TASKS=" + tasks]
        run(setup, *flags, "/NOCLOSEAPPLICATIONS", "/LANG=english",
            "/DIR=" + str(app), *opts)
        for installed, source in payload:
            if installed.read_bytes() != source.read_bytes():
                raise AssertionError(f"installed file differs: {installed.name}")

    def uninstall(expected_startup=None, startup_kind=reg.REG_SZ):
        remove_payload(app, flags)
        remaining = [path.name for path, _ in payload if path.exists()]
        if remaining:
            raise AssertionError(f"uninstall incomplete, remaining files: {remaining}")
        for group in ("Links", "Capabilities", "Startup"):
            check(BACKUP, "Owner." + group)
        check(APPS, "Spotirust")
        check(PROG)
        check(RUN, "Spotirust", expected_startup, startup_kind)

    install()
    check(CMD)
    check(RUN, "Spotirust")
    personal = app / "user-notes.txt"
    personal.write_bytes(b"keep")
    uninstall()
    if personal.read_bytes() != b"keep":
        raise AssertionError("uninstall changed an unrelated file")
    print("PASS clean install and removal without opt-in")

    def answer(button, language="russian"):
        run(setup, *flags, "/NOCLOSEAPPLICATIONS", f"/LANG={language}",
            "/DIR=" + str(app), f"/QAANSWER={button}")

    answer(2)  # IDCANCEL
    check(CMD)
    check(RUN, "Spotirust")
    answer(6)  # An update must skip the offer.
    check(CMD)
    uninstall()
    answer(6)  # IDYES
    check(CMD, value=command)
    check(PROG, value=command)
    check(RUN, "Spotirust")
    answer(7)
    check(RUN, "Spotirust")
    uninstall()
    answer(7, "english")  # Explicit combined links and startup option
    check(CMD, value=command)
    check(RUN, "Spotirust", f'"{exe}" --start-hidden')
    uninstall()
    print("PASS first-install choices and upgrade preservation")

    install("spotifyproto")
    check(CMD, value=command)
    check(PROG, value=command)
    check(RUN, "Spotirust")
    uninstall()
    check(CMD)
    print("PASS link registration with no prior player")

    if os.environ.get("SPOTIRUST_QA_WEB") == "1":
        # Read the host's browser associations, but write only under the fixture.
        web = r"Software\Classes\Spotirust.Web\shell\open\command"
        caps = r"Software\Spotirust\WebCapabilities"
        urls = caps + r"\URLAssociations"
        install("spotifyproto")
        run(exe, "--register-web-router")
        check(APPS, "Spotirust Links", caps)
        check(web, value=f'"{exe}" --route-web "%1"')
        for scheme in ("http", "https"):
            check(urls, scheme, "Spotirust.Web")
            if not get(caps, scheme):
                raise AssertionError("missing previous browser")
        check(CMD, value=command)
        check(RUN, "Spotirust")
        install()
        check(web, value=f'"{exe}" --route-web "%1"')
        reg.SetValueEx(root, "ActiveRouter", 0, reg.REG_SZ, "yes")
        run(exe, "--remove-web-router", expected=1)
        check(web, value=f'"{exe}" --route-web "%1"')
        check(APPS, "Spotirust Links", caps)
        reg.DeleteValue(root, "ActiveRouter")
        run(exe, "--remove-web-router")
        check(web)
        check(APPS, "Spotirust Links")
        check(CMD, value=command)
        run(exe, "--register-web-router")
        uninstall()
        check(web)
        check(APPS, "Spotirust Links")
        for scheme in ("http", "https"):
            check(caps, scheme)
            check(urls, scheme)
        print("PASS optional web routing, separate removal, upgrade and uninstall")

    old = r'"%APPDATA%\Spotify\Spotify.exe" --uri="%1"'
    put(CMD, "", old, reg.REG_EXPAND_SZ)
    put(RUN, "Spotify", "original startup")
    put(CHOICE, "ProgId", "AppXExample")
    install("spotifyproto")
    check(CMD, value=command)
    check(RUN, "Spotify", "original startup")
    check(CHOICE, "ProgId", "AppXExample")
    install("replacespotify")
    check(RUN, "Spotify")
    check(RUN, "Spotirust", f'"{exe}" --start-hidden')
    install("replacespotify")
    uninstall()
    check(CMD, "", old, reg.REG_EXPAND_SZ)
    check(RUN, "Spotify", "original startup")
    check(CHOICE, "ProgId", "AppXExample")
    print("PASS upgrade, repeated replacement and typed rollback")

    install("replacespotify")
    run(exe, "--restore-spotirust")
    install()
    check(CMD, "", old, reg.REG_EXPAND_SZ)
    check(RUN, "Spotify", "original startup")
    check(RUN, "Spotirust")
    check(APPS, "Spotirust")
    uninstall()
    print("PASS reinstall respects an earlier opt-out")

    # The same fixture ID in a different folder models a second copy.
    install("replacespotify")
    other = app.parent / "Second copy" / app.name / exe.name
    other.parent.mkdir(parents=True)
    shutil.copyfile(exe, other)
    run(other, "--register-spotirust", expected=1)
    run(other, "--restore-spotirust")
    check(CMD, value=command)
    check(PROG, value=command)
    check(RUN, "Spotirust", f'"{exe}" --start-hidden')
    uninstall()
    check(CMD, "", old, reg.REG_EXPAND_SZ)
    check(RUN, "Spotify", "original startup")
    print("PASS a second copy cannot take or remove the first registration")

    # Fail in the last group, after link writes. The transaction must roll
    # back both the new handler and the journal of the attempted changes.
    install()
    put(BACKUP, "Owner.Startup", str(other))
    run(exe, "--replace-spotify", expected=1)
    check(CMD, "", old, reg.REG_EXPAND_SZ)
    check(PROG)
    check(APPS, "Spotirust")
    check(BACKUP, "Owner.Links")
    check(BACKUP, "Owner.Capabilities")
    check(BACKUP, "Owner.Startup", str(other))
    check(RUN, "Spotify", "original startup")
    check(RUN, "Spotirust")
    run(other, "--restore-spotirust")
    uninstall()
    print("PASS a late startup ownership conflict rolls back link changes")

    install("replacespotify")
    put(CMD, "", "new owner")
    put(RUN, "Spotify", "changed startup")
    install()
    uninstall()
    check(CMD, value="new owner")
    check(RUN, "Spotify", "changed startup")
    check(CHOICE, "ProgId", "AppXExample")
    print("PASS keep external changes after reinstall and removal")

    # Settings writes either command directly, even on a default install.
    # Removing a copy must retire its own startup entry in both modes.
    for suffix in ("", " --start-hidden"):
        install()
        put(RUN, "Spotirust", f'"{exe}"{suffix}')
        run(exe, "--restore-spotirust")
        check(RUN, "Spotirust", f'"{exe}"{suffix}')
        uninstall()
        check(RUN, "Spotify", "changed startup")
        check(CMD, value="new owner")
    print("PASS remove startup set in Settings without installer opt-in")

    previous = r'"%LOCALAPPDATA%\Second copy\Spotirust.exe"'
    put(RUN, "Spotirust", previous, reg.REG_EXPAND_SZ)
    install("replacespotify")
    put(RUN, "Spotirust", f'"{exe}"')
    uninstall(previous, reg.REG_EXPAND_SZ)
    check(RUN, "Spotify", "changed startup")
    print("PASS restore a previous copy after switching to windowed startup")

    for external in (f'"{other}" --start-hidden', f'"{exe}" --custom'):
        install("replacespotify")
        put(RUN, "Spotirust", external)
        uninstall(external)
        check(RUN, "Spotify", "changed startup")
        check(CHOICE, "ProgId", "AppXExample")
    print("PASS preserve other startup commands on removal")

    # Older installers recorded only presence flags, without an owner path.
    # The other copy must leave that journal available to its original owner.
    install()
    clear(RUN, "Spotify")
    put(RUN, "Spotirust", f'"{exe}" --start-hidden')
    put(CMD, "", command)
    put(CLASS, "", "URL:Spotify Protocol")
    put(CLASS, "URL Protocol", "")
    put(ICON, "", f'"{app / "spotifast.ico"}",0')
    for name in ("HasProtocolBackup", "HadPrevProtocol", "HadPrevIcon",
                 "HasAutostartBackup", "HadPrevSpotifyRun"):
        put(BACKUP, name, 1, reg.REG_DWORD)
    put(BACKUP, "PrevProtocolCmd", old)
    put(BACKUP, "PrevProtocolIcon", "previous icon")
    put(BACKUP, "PrevSpotifyRun", "previous startup")
    run(other, "--restore-spotirust")
    check(RUN, "Spotify")
    check(BACKUP, "PrevSpotifyRun", "previous startup")
    check(CMD, value=command)
    install("replacespotify")
    uninstall()
    check(CMD, value=old)
    check(CLASS, value="URL:Spotify Protocol")
    check(CLASS, "URL Protocol", "")
    check(ICON, value="previous icon")
    check(RUN, "Spotify", "previous startup")
    check(CHOICE, "ProgId", "AppXExample")
    check(BACKUP, "HasProtocolBackup")
    check(BACKUP, "HasAutostartBackup")
    print("PASS migrate only the owning copy's legacy protocol and startup")


if __name__ == "__main__":
    argparse.ArgumentParser(description=__doc__).parse_args()
    run("cargo", "build", "--no-default-features", "--locked", "--example",
        "windows_setup_probe", "--target-dir", ROOT / "target")
    with tempfile.TemporaryDirectory(prefix="SpotirustSetup-") as workdir:
        work = Path(workdir).resolve(strict=True)
        if work.parent != Path(tempfile.gettempdir()).resolve(strict=True):
            raise RuntimeError("unexpected temporary directory")
        token = uuid.uuid4().hex
        app = work / ("Spotirust QA " + token)
        scope = "Software\\SpotirustSetupQA-" + token
        setup = stage(work, app, scope)
        try:
            with reg.CreateKey(reg.HKEY_CURRENT_USER, scope) as root:
                reg.SetValueEx(root, "Fixture", 0, reg.REG_SZ, token)
                exercise(root, setup, app)
        finally:
            clean(scope)
