"""Offline Chromium smoke test. Run with Python 3.10+ and Playwright Chromium."""

import hashlib
import json
import re
import sys
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright

helper = Path(__file__).resolve().with_name("RegistrationHelper")
manifest = json.loads((helper / "manifest.json").read_text())
assert not manifest.get("permissions") and not manifest.get("host_permissions")
app_id = "0123456789abcdef0123456789abcdef"
base = "https://developer.spotify.com/dashboard"
form = """<form><label>App name *<input name=appName></label><label>App description<textarea></textarea></label>
<input aria-label="Redirect URIs" type=url><input type=password value=unchanged><input type=checkbox><button type=submit>Save</button></form>
<script>window.submits=0;document.querySelector("form").onsubmit=e=>{e.preventDefault();window.submits++}</script>"""
with (
    tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp,
    sync_playwright() as pw,
):
    ctx = pw.chromium.launch_persistent_context(
        tmp,
        channel="chromium",
        headless=True,
        args=[f"--disable-extensions-except={helper}", f"--load-extension={helper}"],
    )
    ctx.set_default_timeout(2500)
    ctx.route(
        re.compile("^https?://"),
        lambda r: r.fulfill(status=200, content_type="text/html", body=form),
    )
    page = ctx.new_page()
    page.goto(base + "/create")
    # In Chromium the devtools listing is not needed. A second page in the
    # temporary profile displays only the extension's own bundled popup.
    path = str(helper)
    if sys.platform == "win32":
        path = path[:1].upper() + path[1:]
    raw = path.encode("utf-16le" if sys.platform == "win32" else "utf-8")
    eid = "".join(chr(97 + int(ch, 16)) for ch in hashlib.sha256(raw).hexdigest()[:32])

    popup = ctx.new_page()
    # Emulate an action popup's preferred tab because the popup under test
    # is itself loaded in a tab.
    popup.add_init_script("""if(location.protocol==='chrome-extension:'){
    const q=chrome.tabs.query.bind(chrome.tabs);
    chrome.tabs.query=async ()=> (await q({currentWindow:true})).filter(t=>t.index===1);
    }""")
    popup.goto("chrome-extension://" + eid + "/setup.html")
    btn = popup.locator("button")
    btn.wait_for(timeout=4000)

    btn.click(timeout=2000)
    popup.wait_for_function(
        "document.querySelector('#status').textContent.length > 0", timeout=2500
    )
    print("PASS blank form")
    assert (
        page.locator("input[type=url]").input_value() == "http://127.0.0.1:8989/login"
    )
    assert page.locator("input[name=appName]").input_value() == "Personal music library"
    assert page.locator("textarea").input_value()
    assert page.locator("input[type=password]").input_value() == "unchanged"
    assert not page.locator("input[type=checkbox]").is_checked()
    assert page.evaluate("window.submits") == 0
    page.locator("input[name=appName]").fill("My name")
    btn.click()
    popup.wait_for_function("!document.querySelector('button').disabled")
    assert page.locator("input[name=appName]").input_value() == "My name"
    page.locator("textarea").fill("")
    page.evaluate(
        """document.body.insertAdjacentHTML('beforeend','<input name="appName">')"""
    )
    btn.click()
    popup.wait_for_function("!document.querySelector('button').disabled")
    assert page.locator("textarea").input_value() == ""
    print("PASS ambiguous form and existing user input")

    def prepare(extra="", button_type="button", label="Add"):
        page.goto(base + "/create")
        page.evaluate("""([extra, type, label]) => {
          const uri = document.querySelector("input[type=url]");
          const row = document.createElement("div");
          uri.before(row); row.append(uri);
          row.insertAdjacentHTML("beforeend", '<button id=add type="'+type+'">'+label+'</button>');
          const form = document.querySelector("form");
          form.insertAdjacentHTML("beforeend",'<label>Web API<input id=web type=checkbox></label>'+extra);
          window.adds = 0;
          document.querySelector("#add").onclick = () => window.adds++;
        }""", [extra, button_type, label])

    def invoke():
        btn.click()
        popup.wait_for_function("!document.querySelector('button').disabled")
        assert page.evaluate("window.submits") == 0
        assert not page.locator("input[type=checkbox]").first.is_checked()
        assert page.locator("input[type=password]").input_value() == "unchanged"

    prepare()
    invoke()
    assert page.locator("#web").is_checked() and page.evaluate("window.adds") == 1
    invoke()
    assert page.locator("#web").is_checked() and page.evaluate("window.adds") == 1
    print("PASS select Web API and add redirect once without submitting")
    prepare('<label>Web API<input type=checkbox></label>', "submit")
    invoke()
    assert not page.locator("#web").is_checked() and page.evaluate("window.adds") == 0
    prepare(label="Save")
    invoke()
    assert page.evaluate("window.adds") == 0
    prepare()
    page.locator("input[type=url]").fill("https://example.org/callback")
    invoke()
    assert not page.locator("#web").is_checked() and page.evaluate("window.adds") == 0
    assert page.locator("input[name=appName]").input_value() == ""
    print("PASS duplicate checkboxes, submit buttons and conflicting redirects")
    page.goto(base + "/" + app_id + "/settings")
    popup.reload()
    popup.evaluate(
        """Object.defineProperty(navigator,'clipboard',{value:{writeText:async text=>{window.copied=text;}}})"""
    )
    btn.click(timeout=2500)
    popup.wait_for_function("window.copied !== undefined", timeout=2000)
    assert popup.evaluate("window.copied") == app_id
    print("PASS ID from Dashboard path")
    for url in [
        "https://accounts.spotify.com/login",
        base + "/" + app_id + "/users",
        "https://developer.spotify.com.example.org/dashboard/create",
    ]:
        page.goto(url)
        popup.reload()
        popup.wait_for_function("document.querySelector('button').hidden", timeout=2000)
    print("PASS unsupported addresses")
    ctx.close()
