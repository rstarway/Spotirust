"""Compare two trusted Windows demo-memory builds on the same paused Home fixture."""
import argparse
import csv
from pathlib import Path
import re
from statistics import median
import subprocess
import sys

PROBE = Path(__file__).with_name("test-spotirust-runtime.py")
METRICS = ("private_ws_MiB", "private_MiB", "dedicated_MiB", "rust_bytes", "cpu_cores")


def read_run(folder, size):
    with (folder / "cycles.csv").open(newline="") as stream:
        rows = list(csv.DictReader(stream))
    if [row["phase"] for row in rows] != ["idle", "hidden", "settled"]:
        raise ValueError(f"{folder}: incomplete Home session")
    if any(not row["rust_bytes"] for row in rows):
        raise ValueError(f"{folder}: build with --features demo-memory")
    with (folder / "process.csv").open(newline="") as stream:
        sizes = {(int(r["width"]), int(r["height"])) for r in csv.DictReader(stream)
                 if r["phase"] == "idle" and int(r["width"]) >= 760}
    if sizes != {size}:
        raise ValueError(f"{folder}: expected {size}, saw {sizes}")
    log = (folder / "profile/state/spotifast.log").read_text(encoding="utf-8", errors="replace")
    renderer, = re.findall(r"Direct3D 12 renderer: (.+)", log)
    return rows, (renderer, int(rows[0]["scaled_bytes"]))


def compare(args):
    size = tuple(map(int, args.size.split("x")))
    args.output.mkdir(parents=True, exist_ok=False)
    reference = None
    samples = []
    builds = [("before", args.before), ("after", args.after)]
    for pair in range(1, args.pairs + 1):
        for label, exe in builds:
            folder = args.output / f"{pair}-{label}"
            subprocess.run([sys.executable, str(PROBE), str(exe), str(folder), args.size,
                            "--home", "--require-dx12", "--require-gpu-release",
                            "--rest-seconds", str(args.rest_seconds),
                            "--warm-from", str(args.warm_from)], check=True)
            rows, signature = read_run(folder, size)
            if reference is None:
                reference = signature
            elif signature != reference:
                raise ValueError(f"{folder}: renderer or artwork changed: {reference} vs {signature}")
            for row in rows:
                samples.append({"pair": pair, "build": label, **row})
        builds.reverse()
    with (args.output / "comparison.csv").open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(samples[0]))
        writer.writeheader()
        writer.writerows(samples)
    for phase in ("idle", "hidden", "settled"):
        for metric in METRICS:
            before, after = (median(float(row[metric]) for row in samples
                                    if row["build"] == label and row["phase"] == phase)
                             for label in ("before", "after"))
            print(f"{phase} {metric} {before:g} -> {after:g} ({after - before:+.4f})")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--warm-from", required=True, type=Path)
    parser.add_argument("--size", default="1280x800", choices=("1280x800", "3840x2160"))
    parser.add_argument("--pairs", type=int, default=4)
    parser.add_argument("--rest-seconds", type=int, default=8)
    options = parser.parse_args()
    if not 1 <= options.pairs <= 100 or not 2 <= options.rest_seconds <= 60:
        parser.error("use 1–100 pairs and a rest of 2–60 seconds")
    if options.before.samefile(options.after):
        parser.error("provide separate executables for the two builds")
    compare(options)
