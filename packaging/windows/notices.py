"""Refresh the Windows license bundle from locked, locally cached sources.

Run from the repository root after building. Review the generated notices
whenever the dependency graph changes, especially nested assets and notices.
"""

import argparse
import hashlib
import json
import re
import subprocess
from pathlib import Path

TARGET = "x86_64-pc-windows-msvc"

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--check", action="store_true",
                    help="compare the complete bundle without rewriting it")
args = parser.parse_args()


def cargo(command, *options):
    return subprocess.check_output(
        ["cargo", command, "--no-default-features", "--locked", "--offline", *options],
        encoding="utf-8",
    )


m = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))
tree = cargo(
    "tree",
    "--target",
    TARGET,
    "--edges",
    "normal",
    "--prefix",
    "none",
    "--format",
    "{p}",
)
pairs = set(re.findall(r"^([\w-]+) v([^ \n]+)", tree, re.MULTILINE))
pkgs = [
    p
    for p in m["packages"]
    if (p["name"], p["version"]) in pairs and p["name"] != "spotifast"
]
if len(pkgs) != len(pairs) - 1:
    raise ValueError("Check ambiguous or missing package versions")


def files(p):
    path = Path(p["manifest_path"]).parent
    roots = [path]
    if p["source"].startswith("git"):
        roots.append(next(q for q in [path, *path.parents] if (q / ".git").exists()))
    fs = [
        f
        for root in set(roots)
        for f in root.iterdir()
        if f.is_file()
        and f.name.lower().startswith(
            ("license", "licence", "copying", "notice", "copyright", "unlicense", "ofl")
        )
    ]
    if p["name"] == "epaint_default_fonts":
        fs += list((path / "fonts").glob("*.txt"))
    if p["name"] == "fastframe-icons":
        fs += [path / "icons/lucide/LICENSE.txt"]
    return sorted(fs)


def read(p):
    return p.read_text(encoding="utf-8-sig").strip()


def source(p):
    if p["source"].startswith("git"):
        return p["source"].split("?")[0][4:] + "/tree/" + p["source"].split("#")[1]
    return (
        "https://crates.io/api/v1/crates/"
        + p["name"]
        + "/"
        + p["version"]
        + "/download"
    )


def byname(name):
    return next(p for p in pkgs if p["name"] == name)


def base(name):
    return Path(byname(name)["manifest_path"]).parent


apache = read(next(f for f in files(byname("egui")) if f.name == "LICENSE-APACHE"))
mpl = read(base("option-ext") / "LICENSE.txt")
bsl = read(base("error-code") / "LICENSE")
assert (
    "Mozilla Public License" in mpl
    and "Boost Software License" in bsl
    and "Apache License" in apache
)
texts = {}
rows = []


def ref(t):
    t = "\n".join(line.rstrip() for line in t.splitlines())
    key = hashlib.sha256(t.encode()).hexdigest()[:12]
    if texts.setdefault(key, t) != t:
        raise ValueError("License ID collision")
    return key


for p in sorted(pkgs, key=lambda p: (p["name"], p["version"])):
    name = p["name"]
    path = Path(p["manifest_path"]).parent
    lic = p["license"]
    fs = files(p) + sorted((path / "LICENSES").glob("*.txt"))
    if name == "fastframe-fonts":
        fs.append(path / "fonts/Inter-LICENSE.txt")
    if name == "fastframe-ui":
        fs.append(path / "src/icon/lucide/LICENSE.txt")
    if name == "governor":
        # The 0.10.4 crate omits the MIT text. Retained from boinkor-net/governor
        # at 9f3a79dd47dd32acd589c562b8d4fefe99b93372, file LICENSE.
        if p["version"] != "0.10.4":
            raise ValueError("Review the governor license")
        fs.append(Path(__file__).with_name("governor-LICENSE.txt"))
    # Git can check out dpi/LICENSE as a text stub on Windows. The
    # repository license is already included by files() in either case.
    if name == "dpi" and p["source"].startswith("git"):
        link = path / "LICENSE"
        if link in fs and read(link) == "../LICENSE":
            if path.parent / "LICENSE" not in fs:
                raise ValueError("Missing dpi license target")
            fs.remove(link)
    selected = [read(f) for f in fs]
    if name == "tr":
        for f in sorted((path / "src").glob("*.rs")):
            selected.append(read(f).split("*/")[0][2:].strip())
    if "MPL-2.0" in lic:
        selected.append(mpl)
    if lic == "BSL-1.0":
        selected.append(bsl)
    if "Apache-2.0" in lic and not any(
        "Apache License" in x and len(x) > 8000 for x in selected
    ):
        selected.append(apache)
    if not selected:
        raise ValueError("Missing license text for " + name)
    rows.append(
        f"{name} {p['version']}  |  {lic}\n{source(p)}\n"
        + ", ".join(sorted(set(map(ref, selected))))
    )
h = hashlib.sha256(Path("Cargo.lock").read_text().encode()).hexdigest()
byname_root = next(
    p["version"] for p in m["packages"] if p["id"] == m["resolve"]["root"]
)
intro = f"""Spotirust {byname_root} | Windows x86_64 | Cargo --no-default-features
Cargo.lock SHA-256 (LF) {h}

Based on Spotifast 0.18.0 by Carmine Paolino
https://github.com/crmne/spotifast/tree/7a1ea40

{read(Path("LICENSE"))}

Bundled assets
Inter: {ref(read(Path("assets/fonts/Inter-LICENSE.txt")))}
Noto Emoji: {ref(read(Path("assets/fonts/NotoEmoji-LICENSE.txt")))}
Lucide and Feather: {ref(read(Path("assets/icons/LICENSE.txt")))}

Rust dependencies ({len(rows)} packages in the normal Windows dependency tree)

Each package lists its declared license expression, source URL and text IDs.
The URLs for registry packages download the original source archives.
For packages under MPL-2.0, including priority-queue under its MPL option,
the corresponding unmodified source is available at the URL below each
package name. Its files remain subject to MPL-2.0. If an alternative is
offered, Apache-2.0 is used where only that text is supplied.

"""
out = (
    intro
    + "\n\n".join(rows)
    + "\n\nLicense texts and notices\n"
    + "".join(
        "\n--- " + key + " ---\n\n" + val + "\n" for key, val in sorted(texts.items())
    )
)

if re.search(r"(?i)[a-z]:[\\/]Users[\\/]|BEGIN PRIVATE KEY", out):
    raise ValueError("Check for local data in notices")
bundle = Path("THIRD-PARTY-NOTICES.txt")
expected = "\n".join(l.rstrip() for l in out.splitlines()) + "\n"
if args.check:
    # Windows checkouts can use CRLF. Keep all other content significant.
    if not bundle.is_file() or bundle.read_text(encoding="utf-8") != expected:
        parser.exit(1, f"{bundle} is missing or stale. Run python packaging/windows/notices.py "
                       "and review the changes before packaging.\n")
    action = "Verified"
else:
    bundle.write_text(expected, encoding="utf-8", newline="\n")
    action = "Wrote"
print(f"{action} {len(rows)} packages and {len(texts)} license texts")
