"""Sign a release manifest with a per-user Windows DPAPI-protected Ed25519 key."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

import win32crypt
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

ROOT = Path(__file__).resolve().parents[2]
PUBLIC = ROOT / "assets/spotirust-update-key.hex"
KEY = Path(os.environ["LOCALAPPDATA"]) / "SpotirustSigning" / "publisher.dpapi"


def init():
    if PUBLIC.exists() or KEY.exists():
        raise FileExistsError("Never replace an existing publisher key")
    pair = Ed25519PrivateKey.generate()
    key = pair.private_bytes(serialization.Encoding.DER, serialization.PrivateFormat.PKCS8,
                             serialization.NoEncryption())
    KEY.parent.mkdir(parents=True, exist_ok=True)
    with KEY.open("xb") as f:
        f.write(win32crypt.CryptProtectData(key, "Spotirust publisher", None, None, None, 1))
    with PUBLIC.open("x", encoding="ascii", newline="\n") as f:
        f.write(pair.public_key().public_bytes_raw().hex() + "\n")


def sign(folder):
    version = subprocess.check_output(["cargo", "metadata", "--offline", "--locked",
        "--no-default-features", "--no-deps", "--format-version", "1"], cwd=ROOT)
    package, = [p for p in json.loads(version)["packages"] if Path(p["manifest_path"]) == ROOT / "Cargo.toml"]
    stem = f"spotirust-v{package['version']}-x86_64-pc-windows-msvc"
    key = win32crypt.CryptUnprotectData(KEY.read_bytes(), None, None, None, 1)[1]
    pair = serialization.load_der_private_key(key, password=None)
    if not isinstance(pair, Ed25519PrivateKey):
        raise ValueError("Expected an Ed25519 signing key")
    if PUBLIC.read_text(encoding="ascii").strip() != pair.public_key().public_bytes_raw().hex():
        raise ValueError("Publisher key mismatch")
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        out = Path(temp) / "release"
        out.mkdir()
        lines = []
        expected = (folder / "Spotirust-SHA256.txt").read_text(encoding="utf-8-sig").splitlines()
        for source, suffix in [("Spotirust-Setup.exe", "-setup.exe"), ("Spotirust-Portable.zip", ".zip")]:
            data = (folder / source).read_bytes()
            digest = hashlib.sha256(data).hexdigest()
            if f"{digest}  {source}" not in expected:
                raise ValueError(f"Unexpected digest for {source}")
            (out / (stem + suffix)).write_bytes(data)
            lines.append(f"{digest}  {stem}{suffix}\n")
        manifest = out / "checksums.txt"
        manifest.write_bytes("".join(lines).encode("ascii"))
        sig = out / "checksums.txt.sig"
        sig.write_bytes(pair.sign(manifest.read_bytes()))
        pair.public_key().verify(sig.read_bytes(), manifest.read_bytes())
        out.rename(folder / "signed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--init", action="store_true")
    group.add_argument("--dist", type=Path)
    args = parser.parse_args()
    if args.init:
        init()
    else:
        sign(args.dist.resolve(strict=True))
