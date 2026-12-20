"""Exercise the bookmark on local pages without launching a protocol handler."""
import argparse
from pathlib import Path
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--browser", choices=("msedge", "chrome"), default="msedge")
browser_name = parser.parse_args().browser
html = Path(__file__).with_name("browser.html").read_text(encoding="utf-8")
with sync_playwright() as pw:
    browser = pw.chromium.launch(channel=browser_name, headless=True)
    page = browser.new_page(viewport={"width":360,"height":800})
    page.route("**/*", lambda route: route.abort())
    for lang in ("ru", "en"):
        page.set_content(html.replace('lang="en"', f'lang="{lang}"'))
        link = page.locator("#bookmark")
        assert link.get_attribute("draggable") == "true"
        assert ("Spotirust" in link.inner_text())
        assert page.evaluate("document.body.scrollWidth <= innerWidth")
        code = link.get_attribute("href")
        assert code.startswith("javascript:")
        link.click()
        assert page.locator("#msg").inner_text()
        cases = [
            ("https://open.spotify.com/intl-ru/playlist/AB123?si=abc","spotify:playlist:AB123"),
            ("https://open.spotify.com/user/alice-id","spotify:user:alice-id"),
            ("https://open.spotify.com/intl-fr/user/zo%C3%A9~3?si=test", "spotify:user:zo%C3%A9~3"),
            ("https://open.spotify.com/user/Кот/", "spotify:user:%D0%9A%D0%BE%D1%82"),
            ("https://open.spotify.com/user/" + "é" * 64, "spotify:user:" + "%C3%A9" * 64),
            ("https://open.spotify.com/user/" + "é" * 65, None),
            ("https://open.spotify.com/user/bad%2Fname", None),
            ("https://open.spotify.com/user/bad%252Fname", None),
            ("https://open.spotify.com/user/bad%3Aname", None),
            ("https://open.spotify.com/user/%FF", None),
            ("https://open.spotify.com/track/1/","spotify:track:1"),
            ("https://open.spotify.com/album/2","spotify:album:2"),
            ("https://open.spotify.com/embed/artist/3","spotify:artist:3"),
            ("https://open.spotify.com/show/4","spotify:show:4"),
            ("https://open.spotify.com/episode/5","spotify:episode:5"),
            ("https://open.spotify.com/collection/tracks","spotify:collection:tracks"),
            ("https://open.spotify.com/artist/1/discography/all",None),
            ("https://open.spotify.com.evil.example/album/2",None),
            ("https://open.spotify.com/album/2%3Aplay",None),
            ("https://accounts.spotify.com/album/1",None),
            ("http://open.spotify.com/album/1",None),
        ]
        for address, expected in cases:
            result = page.evaluate("""([code,address]) => {
                const url = new URL(address);
                const location = {origin:url.origin,pathname:url.pathname,href:null};
                const alert = () => {};
                eval(decodeURIComponent(code.slice(11)));
                return location.href;
            }""", [code, address])
            assert result == expected, (address, result)
        print("PASS", browser_name, lang, "bookmark setup and", len(cases), "routes")
        page.goto("about:blank")
    browser.close()
