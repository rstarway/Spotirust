"""Exercise the actual Inno replacement check against isolated test processes.

Pass the executable printed by cargo test --locked --no-default-features --lib --no-run.
No production client is started. The wizard has no registry, shortcut or launch actions.
"""
from pathlib import Path
import argparse
import os
import shutil
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
ISCC = Path(os.environ["LOCALAPPDATA"]) / "Programs/Inno Setup 6/ISCC.exe"
FLAGS = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"]


def compile_fixture(root):
    source = (HERE / "spotirust.iss").read_text(encoding="utf-8-sig")
    code = source.split("// Start of replacement preflight.", 1)[1]
    code = code[code.index("type\n"):code.index("// End of replacement preflight.")]
    (root / "replacement").write_bytes(b"replacement")
    script = root / "probe.iss"
    script.write_text(r"""#define MyAppExeName "Spotirust.exe"
[Setup]
AppName=Spotirust lock test
AppVersion=1
DefaultDirName={tmp}\unused
PrivilegesRequired=lowest
UsePreviousAppDir=no
Uninstallable=no
CreateUninstallRegKey=no
CloseApplications=no
OutputDir=.
OutputBaseFilename=probe
[CustomMessages]
AppBusy=Locked
[Files]
Source: "replacement"; DestDir: "{app}"; DestName: "Spotirust.exe"; Flags: ignoreversion
[Code]
""" + code, encoding="utf-8-sig")
    subprocess.run([ISCC, "/Q", script], check=True, timeout=30)
    return root / "probe.exe"


def stage(root, name, binary):
    folder = root / name
    folder.mkdir()
    dest = folder / "Spotirust.exe"
    shutil.copyfile(binary, dest)
    shutil.copyfile(HERE / "spotirust-installer.txt", folder / "spotirust-installer.txt")
    return dest


def launch(exe):
    log = exe.parent / "test.log"
    with log.open("wb") as stream:
        child = subprocess.Popen([exe, "--ignored", "--exact", "--nocapture",
                                  "terminate::installer::installed_child"],
                                 stdout=stream, stderr=subprocess.STDOUT,
                                 creationflags=subprocess.CREATE_NO_WINDOW)
    for _ in range(150):
        if b"READY" in log.read_bytes():
            return child
        if child.poll() is not None:
            break
        time.sleep(0.05)
    raise RuntimeError(log.read_text(errors="replace"))


def install(setup, exe, *extra, blocked=False):
    log = exe.parent / "install.log"
    result = subprocess.run([setup, *FLAGS, *extra, "/DIR=" + str(exe.parent),
                             "/LOG=" + str(log)], timeout=30)
    messages = log.read_text(encoding="utf-8-sig", errors="replace")
    if blocked:
        assert result.returncode != 0 and "replacement blocked before file changes" in messages, messages[-1300:]
        assert exe.stat().st_size > 100, "Locked file changed"
    else:
        assert result.returncode == 0, messages[-1500:]
        assert exe.read_bytes() == b"replacement"
    return messages


def test(binary):
    with tempfile.TemporaryDirectory(prefix="SpotirustLock-") as tmp:
        root = Path(tmp)
        setup = compile_fixture(root)
        first = stage(root, "Музыка 1", binary)
        second = stage(root, "Other", binary)
        with first.open("rb"):
            install(setup, first, blocked=True)
        print("PASS unrelated lock stopped replacement")
        with launch(first) as one, launch(second) as two:
            install(setup, first, "/NOCLOSEAPPLICATIONS", blocked=True)
            assert one.poll() is None and two.poll() is None
            print("PASS no-close flag respected")
            assert "requested a normal exit" in install(setup, first)
            assert one.wait(timeout=3) == 0 and two.poll() is None
            assert "requested a normal exit" in install(setup, second)
            assert two.wait(timeout=3) == 0
            print("PASS exact installed file, delayed exit, Unicode path and independent copy")
        install(setup, first)
        print("PASS unlocked upgrade")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="path to the local library test executable")
    options = parser.parse_args()
    test(options.binary.resolve(strict=True))
