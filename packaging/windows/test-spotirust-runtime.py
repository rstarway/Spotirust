"""Measure a Windows demo build on a private desktop without switching desktops.

Requires x64 Python 3.10+ and pywin32. Pass the demo EXE and a new output directory.
The demo has its own profile, no account restore, no media keys and no tray icon.
"""
import argparse
import base64
from collections import defaultdict
import csv
import ctypes
import mmap
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import time
import uuid
import xml.etree.ElementTree as ET

import win32api
import win32con
import win32event
import win32gui
import win32pdh as pdh
import win32process as process
import win32service


class Region(ctypes.Structure):
    """MEMORY_BASIC_INFORMATION for the 64-bit Windows test runner."""
    _fields_ = [
        ("base", ctypes.c_void_p), ("allocation", ctypes.c_void_p),
        ("allocation_protect", ctypes.c_uint32), ("partition", ctypes.c_uint16),
        ("size", ctypes.c_size_t), ("state", ctypes.c_uint32),
        ("protect", ctypes.c_uint32), ("kind", ctypes.c_uint32),
    ]


def resident_pages(handle, working):
    # QueryWorkingSet reports one ULONG_PTR per page after the entry count.
    capacity = working // mmap.PAGESIZE + 4096
    for _ in range(4):
        pages = (ctypes.c_size_t * (capacity + 1))()
        if ctypes.windll.psapi.QueryWorkingSet(handle, pages, ctypes.sizeof(pages)):
            return sorted(pages[1:pages[0] + 1])
        error = ctypes.GetLastError()
        if error != 24:  # ERROR_BAD_LENGTH
            raise ctypes.WinError(error)
        capacity = max(capacity, pages[0]) + 4096
    raise RuntimeError("working set kept growing during sampling")


def residency(handle, working):
    # Read page metadata only. The shared bit means shareable, even if this
    # process is currently the sole user of the page. A mapped image can
    # contain private copy-on-write pages. Keep the two axes independent.
    h = ctypes.c_void_p(int(handle))
    region = Region()
    names = {}
    totals = defaultdict(lambda: [0, 0])
    blocks = defaultdict(int)
    end = 0
    key = ("unknown", "")
    for flags in resident_pages(h, working):
        base = flags & ~0xfff
        if base >= end:
            address = ctypes.c_void_p(base)
            if not ctypes.windll.kernel32.VirtualQueryEx(h, address, ctypes.byref(region), ctypes.sizeof(region)):
                raise ctypes.WinError()
            end = (region.base or 0) + region.size
            kind = {0x1000000: "image", 0x40000: "mapped", 0x20000: "private"}.get(region.kind, "unknown")
            module = ""
            if kind == "image":
                if region.allocation not in names:
                    name = ctypes.create_unicode_buffer(1024)
                    n = ctypes.windll.psapi.GetMappedFileNameW(h, address, name, len(name))
                    leaf = Path(name.value).name.lower() if 0 < n < len(name) else ""
                    names[region.allocation] = leaf if re.fullmatch(r"[a-z0-9][a-z0-9_.-]*", leaf) else "other"
                module = names[region.allocation]
            key = kind, module
        shareable = (flags >> 8) & 1
        totals[key][shareable] += mmap.PAGESIZE
        if key[0] == "private" and not shareable:
            blocks[region.allocation] += mmap.PAGESIZE
    return totals, blocks


def memory(handle):
    class Counters(ctypes.Structure):
        _fields_ = [("size", ctypes.c_uint32), ("faults", ctypes.c_uint32)] + [
            (key, ctypes.c_size_t) for key in
            "peak working paged_peak paged nonpaged_peak nonpaged pagefile pagefile_peak private".split()
        ]

    data = Counters()
    size = data.size = ctypes.sizeof(data)
    count = ctypes.c_uint32()
    h = ctypes.c_void_p(int(handle))
    if not ctypes.windll.psapi.GetProcessMemoryInfo(h, ctypes.byref(data), size):
        raise ctypes.WinError()
    if not ctypes.windll.kernel32.GetProcessHandleCount(h, ctypes.byref(count)):
        raise ctypes.WinError()
    # A process with no window can legitimately have zero USER or GDI objects.
    return (data.working, data.private, count.value,
            ctypes.windll.user32.GetGuiResources(h, 0), ctypes.windll.user32.GetGuiResources(h, 1))


def gpu_bytes(counter, pid):
    values = pdh.GetFormattedCounterArray(counter, pdh.PDH_FMT_LARGE)
    return sum(value for key, value in values.items() if key.startswith(f"pid_{pid}_"))


def busiest_engine(counter, pid):
    values = pdh.GetFormattedCounterArray(counter, pdh.PDH_FMT_DOUBLE)
    return max((value for key, value in values.items() if key.startswith(f"pid_{pid}_")), default=0.0)


def main_window(desktop, pid):
    windows = []

    @ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_ssize_t)
    def visit(hwnd, _):
        if win32gui.IsWindowVisible(hwnd) and process.GetWindowThreadProcessId(hwnd)[1] == pid:
            windows.append((win32gui.GetClientRect(hwnd)[2:], hwnd))
        return 1

    ctypes.windll.user32.EnumDesktopWindows(ctypes.c_void_p(int(desktop)), visit, 0)
    return max(windows, default=((0, 0), None))


def resize_sequence(pid):
    """Advance only when a later sample confirms the requested client size."""
    # The library and right panel can raise the minimum width dynamically.
    # Observe the real limit, then verify the same size after expanding to 4K.
    hwnd, initial = yield
    resize_window(hwnd, pid, (760, 520))
    hwnd, minimum = yield
    while minimum[1] != 520 or not 760 <= minimum[0] <= initial[0]:
        hwnd, minimum = yield
    # A resizable window is constrained by the virtual desktop. A fixed
    # --demo-size capture can still exercise a full 4K surface separately.
    largest = (min(3840, win32api.GetSystemMetrics(win32con.SM_CXMAXTRACK)),
               min(2160, win32api.GetSystemMetrics(win32con.SM_CYMAXTRACK)))
    intermediate = (min(1920, largest[0]), min(1080, largest[1]))
    print("Resize limits", minimum, largest, flush=True)
    for target in (intermediate, largest, minimum, initial):
        resize_window(hwnd, pid, target)
        hwnd, size = yield
        while size != target:
            hwnd, size = yield


def resize_window(hwnd, pid, size):
    # Only the probe's main window on its private desktop is eligible.
    if not hwnd or process.GetWindowThreadProcessId(hwnd)[1] != pid:
        raise AssertionError("the demo window disappeared during resize")
    flags = (win32con.SWP_NOACTIVATE | win32con.SWP_NOZORDER |
             win32con.SWP_NOMOVE | win32con.SWP_ASYNCWINDOWPOS)
    win32gui.SetWindowPos(hwnd, 0, 0, 0, *size, flags)


def measure(handle, pid, output, desktop, options):
    cycles, resize, rest = options.cycles, options.resize, options.rest_seconds
    deadline = 90 + (8 + 2 * rest) * cycles
    snapshots = {"idle": rest - 1.1, "hidden": rest - 1.1, "settled": 14}
    query = pdh.OpenQuery()
    try:
        counters = [pdh.AddEnglishCounter(query, r"\GPU Process Memory(*)" + "\\" + name)
                    for name in ("Dedicated Usage", "Shared Usage")]
        engine = pdh.AddEnglishCounter(query, r"\GPU Engine(*)\Utilization Percentage")
        pdh.CollectQueryData(query)
        start = time.monotonic()
        # A base can be reused after a free. IDs identify locations within
        # this run only. Never export process addresses or page contents.
        block_ids = {}
        with (output / "process.csv").open("w", newline="") as stream, \
                (output / "residency.csv").open("w", newline="") as details, \
                (output / "private-blocks.csv").open("w", newline="") as block_file:
            writer = csv.writer(stream)
            block_writer = csv.writer(block_file)
            block_writer.writerow("time cycle phase location private_bytes".split())
            resident = csv.writer(details)
            resident.writerow("time cycle phase kind module private_bytes shareable_bytes".split())
            writer.writerow("time cycle phase working private handles gdi user cpu dedicated shared width height gpu_percent".split())
            log = output / "profile/state/spotifast.log"
            cycle, phase, offset = 0, "startup", 0
            snapshot_at = None
            resizing = None
            resized_cycles = 0
            while win32event.WaitForSingleObject(handle, 175) == win32event.WAIT_TIMEOUT:
                elapsed = time.monotonic() - start
                if elapsed > deadline or (elapsed > 30 and cycle == 0):
                    raise TimeoutError("demo did not complete on the private desktop")
                if log.exists():
                    with log.open("rb") as source:
                        source.seek(offset)
                        for line in source:
                            if not line.endswith(b"\n"):
                                break
                            offset += len(line)
                            match = re.search(rb"probe cycle=(\d+) phase=(\w+)", line)
                            if match:
                                cycle, phase = int(match[1]), match[2].decode()
                                print(cycle, phase, round(elapsed, 2), flush=True)
                                if resize and phase == "idle":
                                    resizing = resize_sequence(pid)
                                    next(resizing)
                                delay = snapshots.get(phase)
                                snapshot_at = elapsed + delay if delay else None
                pdh.CollectQueryData(query)
                times = process.GetProcessTimes(handle)
                cpu = (times["UserTime"] + times["KernelTime"]) / 10_000_000
                usage = memory(handle)
                size, hwnd = main_window(desktop, pid)
                writer.writerow([elapsed, cycle, phase, *usage, cpu,
                                 *(gpu_bytes(counter, pid) for counter in counters),
                                 *size, busiest_engine(engine, pid)])
                stream.flush()
                if phase == "idle" and resizing is not None and size[0] >= 760:
                    try:
                        resizing.send((hwnd, size))
                    except StopIteration:
                        resized_cycles += 1
                        resizing = None
                if snapshot_at is not None and elapsed >= snapshot_at:
                    snapshot_at = None
                    totals, blocks = residency(handle, usage[0])
                    for key, counts in totals.items():
                        resident.writerow([elapsed, cycle, phase, *key, *counts])
                    for base, count in blocks.items():
                        location = block_ids.setdefault(base, len(block_ids) + 1)
                        block_writer.writerow([elapsed, cycle, phase, location, count])
                    block_file.flush()
                    details.flush()
            if resize and resized_cycles != cycles:
                raise AssertionError(f"only {resized_cycles} of {cycles} resize sequences completed")
    finally:
        pdh.CloseQuery(query)


def renderer_samples(log, output, renderers, rest_seconds):
    # A draw interval includes work between UI calls. It does not measure
    # when a frame reached the display.
    frames = re.findall(
        r"probe cycle=(\d+) phase=navigation menu_frames=(\d+) open_us=(\d+) p95_us=(\d+) "
        r"interval_p95_us=(\d+) interval_max_us=(\d+)", log)
    cycles = list(range(1, len(renderers) + 1))
    if [int(r[0]) for r in frames] != cycles:
        raise AssertionError("incomplete frame interval samples")
    if any(int(r[1]) < 60 or int(r[4]) > int(r[5]) for r in frames):
        raise AssertionError(f"short or inconsistent menu samples: {frames}")
    lifecycle = re.findall(
        r"probe lifecycle cycle=(\d+) first_draw_us=(\d+) rest_seconds=(\d+) idle_draws=(\d+)", log)
    if [int(r[0]) for r in lifecycle] != cycles or any(int(r[2]) != rest_seconds for r in lifecycle):
        raise AssertionError("incomplete or inconsistent window lifecycle samples")
    menu = re.findall(
        r"probe menu cycle=(\d+) first_output_us=(\d+) repeat_output_us=(\d+)", log)
    if [int(r[0]) for r in menu] != cycles or any(min(int(r[1]), int(r[2])) <= 0 for r in menu):
        raise AssertionError("missing first or repeat menu output")
    with (output / "frames.csv").open("w", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(("cycle menu_frames open_us draw_p95_us interval_p95_us interval_max_us "
                         "first_draw_us rest_seconds idle_draws first_output_us repeat_output_us").split())
        for frame, timing, clicks in zip(frames, lifecycle, menu, strict=True):
            writer.writerow([*frame, *timing[1:], *clicks[1:]])
    print("First and repeat menu release-to-output times in microseconds", [r[1:] for r in menu])
    # Some adapters don't support suballocation reports. Missing measurements
    # must stay distinct from a measured zero.
    pools = re.findall(
        r"probe gpu cycle=(\d+) phase=(\w+) used=(\d+) reserved=(\d+) blocks=(\d+) allocations=(\d+)", log)
    if pools:
        expected = [(cycle, phase) for cycle, name in enumerate(renderers, 1)
                    if name.startswith("Direct3D 12 renderer:") for phase in ("menu", "navigation")]
        if [(int(r[0]), r[1]) for r in pools] != expected:
            raise AssertionError("incomplete or unexpected GPU allocation samples")
        if any(int(r[2]) > int(r[3]) for r in pools):
            raise AssertionError("live GPU allocations exceed the reserved bytes")
        with (output / "allocator.csv").open("w", newline="") as stream:
            writer = csv.writer(stream)
            writer.writerow("cycle phase used_bytes reserved_bytes blocks allocations".split())
            writer.writerows(pools)


def check_gpu_release(records, cycles):
    """Require a measured GPU allocation followed by sustained release on each close."""
    usage = defaultdict(list)
    for row in records:
        key = int(row["cycle"]), row["phase"]
        usage[key].append(int(row["dedicated"]) + int(row["shared"]))
    for cycle in range(1, cycles + 1):
        if not any(usage[cycle, "idle"]):
            raise AssertionError(f"no GPU memory recorded while open in cycle {cycle}")
        # Ignore the transition but require more than one zero counter reading.
        tail = usage[cycle, "hidden"][-3:]
        if len(tail) != 3 or any(tail):
            raise AssertionError(f"GPU memory at end of hidden cycle {cycle} (bytes): {tail}")
        if cycle in (1, cycles):
            settled = usage[cycle, "settled"][-3:]
            if len(settled) != 3 or any(settled):
                raise AssertionError(f"GPU memory after long pause in cycle {cycle} (bytes): {settled}")


# One opaque pixel per cache key keeps the same UI and loader path while
# removing most image decoding, scaling and texture storage costs.
TINY_ARTWORK = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
)


def check_gl_teardown(log, renderers, required=False):
    """Distinguish a live application reference from retained driver allocations."""
    expected = sum(name.startswith("OpenGL renderer:") for name in renderers)
    matches = re.findall(
        r"probe gl teardown current_at_open=(true|false) current_at_close=(true|false) glow_refs=(\d+)(?=\s|$)",
        log,
    )
    samples = log.count("probe gl teardown")
    if len(matches) != samples:
        raise AssertionError("malformed OpenGL teardown sample")
    if required and not expected:
        raise AssertionError("WGL validation needs an OpenGL window")
    if not samples and not required:
        # Keep older demo binaries usable for comparisons.
        return
    if len(matches) != expected:
        raise AssertionError(f"expected {expected} OpenGL teardown samples, got {len(matches)}")
    for index, (opened, closed, references) in enumerate(matches, start=1):
        if int(references):
            raise AssertionError(f"OpenGL window {index} retained {references} glow references")
        if closed == "true":
            raise AssertionError(f"OpenGL window {index} left a WGL context bound")
        if required and opened != "true":
            raise AssertionError(f"no current WGL context observed in OpenGL window {index}")
    print("OpenGL teardown samples", len(matches), "with WGL", sum(m[0] == "true" for m in matches))


def check_client_size(records, cycles, size):
    """Require the requested client area to persist after each window settles."""
    target = tuple(map(int, size.lower().split("x")))
    samples = defaultdict(list)
    for row in records:
        if row["phase"] == "idle":
            samples[int(row["cycle"])].append((int(row["width"]), int(row["height"])))
    for cycle in range(1, cycles + 1):
        tail = samples[cycle][-3:]
        if tail != [target] * 3:
            raise AssertionError(f"cycle {cycle}: expected stable client size {target}, saw {tail}")


def summarize(output, options):
    cycles, headless, resize = options.cycles, options.headless, options.resize
    expect_renderer = ("Direct3D 12" if options.require_dx12 or options.default_pools
                       else "OpenGL" if options.no_dx12 else None)
    log = (output / "profile/state/spotifast.log").read_text(encoding="utf-8", errors="replace")
    renderers = re.findall(r"((?:Direct3D 12|OpenGL) renderer: .+)", log)
    if expect_renderer and any(not name.startswith(expect_renderer + " renderer:") for name in renderers):
        raise AssertionError(f"expected {expect_renderer} in every window, saw {set(renderers)}")
    if headless:
        if renderers:
            raise AssertionError("a native renderer started in the headless control")
        renderers = re.findall(r"probe headless renderer", log)
    if f"probe cycle={cycles} phase=complete" not in log or len(renderers) != cycles:
        raise AssertionError("incomplete set of renderer or lifecycle samples")
    check_gl_teardown(log, renderers, options.require_wgl_release)
    print(renderers[0])
    if options.home or options.playlist:
        workload = "Home" if options.home else f"playlist ({options.playlist})"
        if options.playlist:
            expected = "true" if options.playlist == "banner" else "false"
            if f"probe playlist cover=true banner={expected}" not in log:
                raise AssertionError(f"missing expected artwork for {workload}")
        if "phase=artist" in log or "phase=navigation" in log or "probe menu " in log:
            raise AssertionError(f"{workload} unexpectedly navigated")
        lifecycle = re.findall(
            r"probe lifecycle cycle=1 first_draw_us=(\d+) rest_seconds=(\d+) idle_draws=(\d+)", log)
        if len(lifecycle) != 1 or int(lifecycle[0][1]) != options.rest_seconds:
            raise AssertionError(f"missing or inconsistent lifecycle for {workload}")
        print(workload, "first draw (microseconds), rest (seconds), idle draws", lifecycle[0])
    else:
        renderer_samples(log, output, renderers, options.rest_seconds)
    with (output / "process.csv").open() as stream:
        records = list(csv.DictReader(stream))
    if options.require_size:
        check_client_size(records, cycles, options.size)
    if options.require_gpu_release:
        check_gpu_release(records, cycles)
    if headless and any(int(r["width"]) >= 760 for r in records):
        raise AssertionError("unexpected native window in the headless control")
    print("Observed client sizes", sorted(set((r["width"], r["height"]) for r in records)))
    stats = {}
    for line in log.splitlines():
        match = re.search(r"probe stats cycle=(\d+) phase=(\w+) (.+)", line)
        if match:
            stats[int(match[1]), match[2]] = dict(re.findall(r"(\w+)=(\d+)", match[3]))
    pages = defaultdict(lambda: [0, 0])
    with (output / "residency.csv").open() as details:
        for r in csv.DictReader(details):
            counts = pages[int(r["cycle"]), r["phase"]]
            counts[0] += int(r["private_bytes"])
            counts[1] += int(r["shareable_bytes"])
    with (output / "cycles.csv").open("w", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(("cycle phase working_MiB private_MiB dedicated_MiB shared_MiB handles gdi user "
                         "cpu_cores gpu_percent private_ws_MiB shareable_ws_MiB pending encoded_bytes "
                         "scaled_bytes row_bytes rust_bytes heap_allocated heap_committed").split())
        for cycle in range(1, cycles + 1):
            phases = ["idle", "hidden"]
            if cycle in (1, cycles):
                phases.append("settled")
            for phase in phases:
                key = cycle, phase
                if key not in pages or key not in stats:
                    raise AssertionError(f"missing memory snapshot for {key}")
                if (options.home or options.playlist) and options.warm_from and phase == "idle":
                    if int(stats[key]["pending"]) or not int(stats[key]["scaled"]):
                        raise AssertionError(f"incomplete warm artwork at {key}: {stats[key]}")
                if phase != "idle" and any(int(stats[key][k]) for k in ("encoded", "scaled", "rows")):
                    raise AssertionError(f"retained window caches in {key}: {stats[key]}")
                samples = [r for r in records if int(r["cycle"]) == cycle and r["phase"] == phase]
                if len(samples) < 4:
                    raise AssertionError(f"missing {phase} samples for cycle {cycle}")
                # Exclude the transition and initial settling interval.
                samples = samples[-min(6, len(samples) - 1):]
                if phase != "idle" and any(int(r["width"]) >= 760 for r in samples):
                    raise AssertionError(f"window remained open in cycle {cycle}")
                if phase == "idle" and not headless and not any(int(r["width"]) >= 760 for r in samples):
                    raise AssertionError(f"no native window in cycle {cycle}")
                def median(key):
                    return statistics.median(float(r[key]) for r in samples)
                def change(key):
                    return float(samples[-1][key]) - float(samples[0][key])
                writer.writerow([cycle, "resize" if resize and phase == "idle" else phase,
                                 *(round(median(k) / 2**20, 2) for k in ("working", "private", "dedicated", "shared")),
                                 *(median(k) for k in ("handles", "gdi", "user")),
                                 round(change("cpu") / change("time"), 4), round(median("gpu_percent"), 4),
                                 *(round(value / 2**20, 2) for value in pages[key]),
                                 *(stats[key][k] for k in ("pending", "encoded", "scaled", "rows")),
                                 *(stats[key].get(k, "") for k in ("rust", "allocated", "committed"))])


def heap_preference(exe):
    """Report the embedded preference without executing any image code."""
    handle = win32api.LoadLibraryEx(str(exe), 0, win32con.LOAD_LIBRARY_AS_DATAFILE)
    try:
        # RT_MANIFEST, CREATEPROCESS_MANIFEST_RESOURCE_ID
        if 24 not in win32api.EnumResourceTypes(handle):
            return "default"
        manifest = ET.fromstring(win32api.LoadResource(handle, 24, 1))
        return manifest.findtext(".//{http://schemas.microsoft.com/SMI/2020/WindowsSettings}heapType",
                                 default="default")
    finally:
        win32api.FreeLibrary(handle)


def run(options):
    exe = options.exe.resolve(strict=True)
    output = options.output.resolve()
    if ctypes.sizeof(Region) != 48 or mmap.PAGESIZE != 4096:
        raise RuntimeError("use x64 Python and 4 KiB pages for this Windows probe")
    print("Windows heap preference:", heap_preference(exe))
    output.mkdir(parents=True, exist_ok=False)
    if options.warm_from:
        art = output / "profile/cache/art"
        art.mkdir(parents=True)
        for file in (options.warm_from / "profile/cache/art").iterdir():
            if re.fullmatch("[a-f0-9]{40}", file.name) and not file.is_symlink() and file.is_file():
                if options.tiny_artwork:
                    (art / file.name).write_bytes(TINY_ARTWORK)
                else:
                    shutil.copyfile(file, art / file.name)
        if not any(art.iterdir()):
            raise ValueError("the previous demo run has no cached artwork")
    name = "SpotirustQA-" + uuid.uuid4().hex
    desktop = win32service.CreateDesktop(name, 0, win32con.GENERIC_ALL, None)
    try:
        info = process.STARTUPINFO()
        info.lpDesktop = name
        args = [str(exe), "--demo", "--demo-runtime-probe", "--demo-language", "ru",
                "--demo-data", str(output / "profile"),
                "--demo-runtime-rest-seconds", str(options.rest_seconds)]
        if options.home:
            args.append("--demo-runtime-home")
        elif options.playlist:
            args.extend(["--demo-runtime-playlist", options.playlist])
        else:
            args.extend(["--demo-runtime-cycles", str(options.cycles)])
        # --demo-size pins both window limits for reproducible screenshots.
        if not options.resize:
            args.extend(["--demo-size", options.size or "1280x800"])
        if options.headless:
            args.append("--demo-runtime-headless")
        if options.no_dx12:
            args.append("--demo-runtime-no-dx12")
        if options.default_pools:
            args.append("--demo-runtime-default-pools")
        handle, thread, pid, _ = process.CreateProcess(
            str(exe), subprocess.list2cmdline(args), None, None, False, win32con.CREATE_NO_WINDOW,
            None, str(output), info)
        thread.Close()
        try:
            measure(handle, pid, output, desktop, options)
            code = process.GetExitCodeProcess(handle)
            if code:
                raise RuntimeError(f"demo exited with {code}")
        finally:
            if win32event.WaitForSingleObject(handle, 0) == win32event.WAIT_TIMEOUT:
                process.TerminateProcess(handle, 1)
                win32event.WaitForSingleObject(handle, 5000)
            handle.Close()
    finally:
        desktop.CloseDesktop()
    if options.tiny_artwork:
        for file in art.iterdir():
            if re.fullmatch("[a-f0-9]{40}", file.name) and (
                file.is_symlink() or file.stat().st_size != len(TINY_ARTWORK)
                or file.read_bytes() != TINY_ARTWORK
            ):
                raise AssertionError("unexpected artwork in control, seed from a complete warm run")
    summarize(output, options)
    if options.no_dx12:
        log = (output / "profile/state/spotifast.log").read_text(encoding="utf-8", errors="replace")
        if log.count("falling back to OpenGL") != 1:
            raise AssertionError("the fallback must be selected once for the lifetime of the process")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("size", nargs="?", help="fixed client size, defaults to 1280x800")
    workload = parser.add_mutually_exclusive_group()
    workload.add_argument("--cycles", type=int, help="navigation cycles (default 12)")
    workload.add_argument("--home", action="store_true",
                          help="measure one paused Home session without navigation")
    workload.add_argument("--playlist", choices=("square", "banner"),
                          help="measure the same paused playlist in either layout")
    parser.add_argument("--rest-seconds", type=int, default=2,
                        help="pause for this many seconds both before and after each window closes")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--headless", action="store_true", help="run egui without creating a native renderer")
    mode.add_argument("--no-dx12", action="store_true", help="simulate unavailable D3D12 and require OpenGL fallback")
    mode.add_argument("--require-dx12", action="store_true", help="fail if any window falls back to OpenGL")
    parser.add_argument("--require-wgl-release", action="store_true",
                        help="require a current WGL context at creation, no binding and no glow owners after exit")
    parser.add_argument("--require-gpu-release", action="store_true",
                        help="require measurable GPU usage and zero dedicated and shared bytes after each close")
    parser.add_argument("--default-pools", action="store_true",
                        help="use the previous automatic allocation sizes in the demo-memory build")
    parser.add_argument("--require-size", action="store_true",
                        help="require the explicit WIDTHxHEIGHT in the last three idle samples of every window")
    parser.add_argument("--resize", action="store_true",
                        help="exercise native window sizes up to 4K instead of measuring idle CPU")
    parser.add_argument("--warm-from", type=Path, help="copy only artwork from a prior demo run")
    parser.add_argument("--tiny-artwork", action="store_true",
                        help="replace cached covers with one-pixel controls in the new profile only")
    args = parser.parse_args()
    if args.tiny_artwork and not args.warm_from:
        parser.error("--tiny-artwork needs --warm-from")
    if (args.home or args.playlist) and args.resize:
        parser.error("--home and --playlist require a fixed window size")
    if args.cycles is None:
        args.cycles = 1 if args.home or args.playlist else 12
    if not 1 <= args.cycles <= 1000:
        parser.error("--cycles must be between 1 and 1000")
    if not 2 <= args.rest_seconds <= 60:
        parser.error("--rest-seconds must be between 2 and 60")
    if args.default_pools and (args.no_dx12 or args.headless):
        parser.error("--default-pools needs a native Direct3D 12 window")
    if args.require_size and (args.headless or not re.fullmatch("[1-9][0-9]*[xX][1-9][0-9]*", args.size or "")):
        parser.error("--require-size needs a native window and a fixed integer WIDTHxHEIGHT")
    if args.resize and (args.headless or args.size):
        parser.error("--resize needs a native window without a fixed size")
    if args.require_wgl_release and not args.no_dx12:
        parser.error("--require-wgl-release needs --no-dx12")
    if args.require_gpu_release and args.headless:
        parser.error("--require-gpu-release needs a native renderer")
    run(args)
