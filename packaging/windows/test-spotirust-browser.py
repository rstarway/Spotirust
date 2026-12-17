"""Run the ignored UI Automation test in isolated, offline Chrome and Edge profiles."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import traceback
import uuid

import win32api
import win32con
import win32event
import win32gui
import win32process
import win32service
from playwright.sync_api import sync_playwright


FORM = """<!doctype html><meta charset="utf-8"><title>Spotirust QA NONCE</title>
<label>App name <input id=name></label>
<label>App description <textarea id=description></textarea></label>
<div role=group aria-label="Redirects">
  <input id=redirect aria-label="Redirect URIs">
  <button onclick="this.dataset.hits=String(Number(this.dataset.hits||0)+1)" id=add>Add</button>
</div>
<label><input id=api type=checkbox>Web API</label>
<label><input id=agreement type=checkbox>Agree to terms</label>
<button onclick="this.dataset.hits='1'" id=save>Save</button>
"""
CREATE = "https://developer.spotify.com/dashboard/create"
SAVED = "https://developer.spotify.com/dashboard/0123456789abcdef0123456789abcdef"
WATCH_CASES = ("guided", "away", "address")


def simulate_navigation(page, test, scenario):
    deadline = time.monotonic() + 15
    while not page.evaluate("document.querySelector('#add').dataset.hits === '1'"):
        if test.poll() is not None:
            stdout, stderr = test.communicate()
            raise AssertionError(f"{scenario} ended before Add: {stdout!r} {stderr!r}")
        if time.monotonic() > deadline:
            raise AssertionError("guided form was not filled")
        page.wait_for_timeout(150)
    page.wait_for_timeout(800)
    if scenario == "address":
        page.evaluate("url => history.replaceState(null, '', url)", SAVED)
        page.wait_for_timeout(1400)
        # Drop the test window marker to simulate focus loss if Chromium
        # has not exposed the new address through accessibility yet.
        page.evaluate("document.title = 'Returned to player'")
        return
    destination = SAVED if scenario == "guided" else "/dashboard/help"
    page.evaluate("""url => {
        history.pushState(null, '', url);
        document.title += ' · Dashboard';
        const heading = document.createElement('h1');
        heading.innerText = 'Dashboard';
        document.body.prepend(heading);
    }""", destination)


def check(browser, exe, log, scenario):
    nonce = uuid.uuid4().hex
    context = browser.new_context(service_workers="block", offline=True)
    try:
        # Serve every URL in memory. No Spotify requests or credentials.
        context.route("**/*", lambda route: route.fulfill(status=200, content_type="text/html",
                                                          body=FORM.replace("NONCE", nonce)))
        page = context.new_page()
        url = {"import": SAVED, "foreign": "https://example.org/dashboard/create"}.get(scenario, CREATE)
        page.goto(url, timeout=8000)
        if scenario == "required":
            # The live dashboard exposes the marker as part of each field's
            # accessible name and can omit the Web API selector altogether.
            page.evaluate("""() => {
                for (const [id, label] of [['name','App name'], ['description','App description'],
                                           ['redirect','Redirect URI']]) {
                    document.getElementById(id).setAttribute('aria-label', label + ' (required)');
                }
                document.getElementById('add').setAttribute('aria-label', 'Add redirect URI');
                document.getElementById('api').closest('label').remove();
            }""")
        if scenario == "prefilled":
            page.locator("#name").fill("My existing title")
        if scenario == "conflict":
            page.locator("#redirect").fill("https://example.org/")
        if scenario == "duplicate":
            page.evaluate("document.body.insertAdjacentHTML('beforeend', '<input aria-label=\"App name\">')")
        page.wait_for_timeout(500)
        found = []

        def match(hwnd, _):
            if win32gui.GetWindowText(hwnd).startswith(f"Spotirust QA {nonce}"):
                found.append(hwnd)
            return True

        win32gui.EnumWindows(match, None)
        hwnd, = found
        mode = scenario if scenario in WATCH_CASES else {
            "import": "import", "prefilled": "fill", "empty": "fill", "required": "fill"
        }.get(scenario, "reject")
        env = dict(os.environ, SPOTIRUST_QA_TITLE=nonce, SPOTIRUST_QA_WINDOW=str(hwnd),
                   SPOTIRUST_QA_MODE=mode)
        with subprocess.Popen([exe, "--ignored", "isolated_browser_form", "--nocapture"], env=env,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                              creationflags=subprocess.CREATE_NO_WINDOW) as test:
            try:
                if mode in WATCH_CASES:
                    simulate_navigation(page, test, mode)
                stdout, stderr = test.communicate(timeout=10 if mode in WATCH_CASES else 30)
            finally:
                if test.poll() is None:
                    test.kill()
                    test.wait()
        page.wait_for_timeout(300)
        state = page.evaluate("""() => {
            const get = id => document.getElementById(id);
            return [get('name').value,get('description').value,get('redirect').value,
                    get('api')?.checked,get('add').dataset.hits,get('agreement').checked,get('save').dataset.hits]
        }""")
        expected = ["", "", "https://example.org/" if scenario == "conflict" else "", False, None, False, None]
        if mode == "fill" or mode in WATCH_CASES:
            expected = ["My existing title" if scenario == "prefilled" else "Personal music library",
                        "My personal desktop music player", "http://127.0.0.1:8989/login",
                        None if scenario == "required" else True, "1", False, None]
        if test.returncode or b"1 passed" not in stdout or state != expected:
            print("FAIL", scenario, state, stdout, stderr, file=log, flush=True)
            return False
        print("PASS", scenario, file=log, flush=True)
        return True
    finally:
        context.close()


def exercise(exe, log):
    good = True
    with sync_playwright() as pw:
        for channel in ("chrome", "msedge"):
            browser = pw.chromium.launch(channel=channel, headless=False, args=[
                "--no-default-browser-check", "--disable-sync", "--disable-background-networking"])
            try:
                print(channel, browser.version, file=log, flush=True)
                for case in (*WATCH_CASES, "empty", "required", "prefilled", "conflict", "duplicate", "import", "foreign"):
                    good &= check(browser, exe, log, case)
            finally:
                browser.close()
    return good


def build_tests():
    root = Path(__file__).resolve().parents[2]
    result = subprocess.run(
        ["cargo", "test", "--no-default-features", "--locked", "--lib", "--no-run",
         "--message-format", "json"], stdout=subprocess.PIPE, cwd=root,
        creationflags=subprocess.CREATE_NO_WINDOW)
    tests = []
    for line in result.stdout.splitlines():
        item = json.loads(line)
        if item.get("executable") and item["target"]["name"] == "spotifast":
            tests.append(item["executable"])
        if item.get("reason") == "compiler-message":
            print(item["message"]["rendered"], file=sys.stderr)
    result.check_returncode()
    exe, = tests
    return exe


def on_private_desktop(exe, report):
    name = "SpotirustQA-" + uuid.uuid4().hex
    desktop = win32service.CreateDesktop(name, 0, win32con.GENERIC_ALL, None)
    try:
        info = win32process.STARTUPINFO()
        info.lpDesktop = name
        args = [sys.executable, str(Path(__file__).resolve()), "--worker", name, exe, str(report)]
        handle, thread, _, _ = win32process.CreateProcess(
            sys.executable, subprocess.list2cmdline(args), None, None, False,
            win32con.CREATE_NO_WINDOW, None, None, info)
        thread.Close()
        try:
            if win32event.WaitForSingleObject(handle, 420000) == win32event.WAIT_TIMEOUT:
                win32process.TerminateProcess(handle, 1)
                raise TimeoutError("browser fixture timed out")
            return win32process.GetExitCodeProcess(handle)
        finally:
            handle.Close()
    finally:
        desktop.CloseDesktop()


if __name__ == "__main__":
    if len(sys.argv) == 1:
        with tempfile.TemporaryDirectory(prefix="SpotirustBrowserQA-") as directory:
            report = Path(directory) / "browser.log"
            # Keep one build for the entire run. Windows locks a running
            # image and would prevent Cargo from relinking the test binary.
            exe = Path(directory) / "browser-test.exe"
            shutil.copyfile(build_tests(), exe)
            code = on_private_desktop(str(exe), report)
            if report.exists():
                print(report.read_text(encoding="utf-8"))
            sys.exit(code)

    if len(sys.argv) != 5 or sys.argv[1] != "--worker":
        sys.exit("Run this script without arguments.")
    current = win32service.GetThreadDesktop(win32api.GetCurrentThreadId())
    actual = win32service.GetUserObjectInformation(current, win32con.UOI_NAME)
    if actual != sys.argv[2] or not actual.startswith("SpotirustQA-"):
        sys.exit("A private test desktop is required.")
    with Path(sys.argv[4]).open("x", encoding="utf-8") as log:
        try:
            if not exercise(sys.argv[3], log):
                sys.exit(1)
        except Exception:
            traceback.print_exc(file=log)
            raise
