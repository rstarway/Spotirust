# /// script
# requires-python = ">=3.11"
# dependencies = ["mcp==1.30.0", "pywin32==312", "pillow==13.0.0"]
# ///
"""Exercise the local preview tool without switching desktops or sending input."""
import argparse
import asyncio
import base64
from io import BytesIO
from pathlib import Path
import sys
import tempfile

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from PIL import Image, ImageStat


SERVER = Path(__file__).with_name("qa_mcp.py").resolve()
# screen, language, size, light theme, zoom
CASES = (
    ("profile", "en", "1280x800", False, 100),
    ("profile-search", "ru", "1280x800", False, 100),
    ("profile-library", "ru", "1380x1730", False, 100),
    ("profile-empty", "ru", "1024x700", True, 100),
    ("profile-following", "ru", "1280x800", False, 100),
    ("profile-following", "en", "3840x2160", True, 200),
    ("now-credits", "ru", "1380x1730", False, 100),
    ("now-credits-local", "en", "1380x1730", True, 100),
    ("now-credits-narrow", "ru", "1380x1730", False, 100),
    ("artist-playlists", "ru", "2560x1440", False, 100),
    ("artist-playlists", "ru", "1380x1730", False, 100),
    ("artist-about", "ru", "1024x700", False, 100),
    ("artist-about", "en", "1920x1080", False, 100),
    ("artist-limited", "ru", "1024x700", False, 100),
    ("artist-error", "en", "1280x800", True, 100),
    ("artist-upcoming", "ru", "1920x1080", False, 125),
)


# Keep slower comparisons separate so the normal profile smoke test stays short.
DESKTOP_CASES = (
    ("personalized-home", "ru", "2560x1440", False, 100),
    ("playlist-banner", "ru", "2560x1440", False, 100),
    ("album", "en", "1024x700", True, 100),
    ("artist-banner", "ru", "3840x2160", False, 150),
    ("artist-audience", "en", "1380x1730", False, 100),
    ("liked", "ru", "1280x800", False, 100),
    ("podcasts", "en", "1920x1080", True, 125),
    ("long-now-playing-wide", "ru", "1920x1080", False, 100),
)


NAVIGATION_CASES = (
    ("login", "ru", "1024x700", False, 100),
    ("menu", "ru", "1280x800", False, 100),
    ("search", "ru", "1920x1080", False, 125),
    ("queue", "en", "1024x700", True, 100),
    ("settings", "ru", "3840x2160", False, 200),
    ("playing-next", "en", "1280x800", False, 100),
    ("new-releases", "ru", "1920x1080", False, 125),
    ("episodes", "en", "1280x800", True, 100),
)


def check_photo_edges(gray):
    # Fixed 1380x1730 fixture. Sample across the photos, away from rounded
    # corners. Fractional scrolling can move a bright seam by several rows.
    for name, box in (("About", (310, 226, 960, 732)), ("Now Playing", (1050, 493, 1320, 770))):
        photo = gray.crop(box)
        rows = photo.resize((1, photo.height), Image.Resampling.BOX).tobytes()
        if max(rows) - min(rows) < 60:
            raise ValueError(f"{name} photo missing or flat")
        # A normal caption changed the row mean by up to 15 levels in this
        # fixture. Both observed single-pixel seams exceeded 110 levels.
        for y in range(1, len(rows) - 1):
            if rows[y] - max(rows[y - 1], rows[y + 1]) > 60:
                raise ValueError(f"Bright seam in {name} photo at y={box[1] + y}")


def check_library_preview(gray):
    # The failed profile fixture should show three textured covers and
    # leave the fourth slot empty. Ownership is tested in the Rust suite.
    for index, center in enumerate((360, 540, 720, 900), 1):
        low, high = gray.crop((center - 48, 483, center + 48, 576)).getextrema()
        if (index <= 3 and high - low < 40) or (index == 4 and high - low > 10):
            raise ValueError(f"Unexpected profile cover in slot {index}")


def check_profile_grid(gray, name):
    """Distinguish a real shelf from the fallback header or a stale connections grid."""
    if name not in ("profile-en-1280x800-100", "profile-following-ru-1280x800-100"):
        return

    def contrast(bounds):
        return ImageStat.Stat(gray.crop(bounds)).stddev[0]

    # Sample well inside the avatar and three cards, away from labels and controls.
    if contrast((313, 119, 413, 219)) < 20:
        raise ValueError(f"{name}: missing profile photo")
    following = name.startswith("profile-following-")
    top, bottom = (419, 465) if following else (515, 593)
    for x in (368, 547, 726):
        if contrast((x - 32, top, x + 32, bottom)) < 8:
            raise ValueError(f"{name}: missing profile card at x={x}")
    # The third round portrait starts above the playlist covers. That space
    # stays blank when the playlist filter is visible instead of connections.
    if (contrast((694, 419, 758, 465)) > 8) != following:
        raise ValueError(f"{name}: unexpected profile section")


def check_credits(gray, name):
    """Check the three fixed 1380x1730 credits layouts after rendering."""
    if name not in ("now-credits-ru-1380x1730-100", "now-credits-local-en-1380x1730-100",
                    "now-credits-narrow-ru-1380x1730-100"):
        return

    # Text and controls contrast with a flat card in both themes. The Rust
    # interaction tests check the actual names, actions and role strings.
    def visible(bounds):
        return ImageStat.Stat(gray.crop(bounds)).stddev[0] > 15

    narrow = name.startswith("now-credits-narrow-")
    left = 1130 if narrow else 984
    rows = (981, 1066, 1151) if narrow else (1229, 1274, 1319)
    for index, y in enumerate(rows):
        if not (visible((left, y - 3, left + 130, y + 14))
                and visible((left, y + 15, left + 130, y + 32))):
            raise ValueError(f"{name}: missing contributor or role in row {index + 1}")
        # The first two artists have follow state. The last row has no button.
        if narrow:
            if index < 2 and not visible((left, y + 41, left + 125, y + 70)):
                raise ValueError(f"{name}: missing stacked follow action")
        elif visible((1210, y - 3, 1340, y + 26)) != (index < 2):
            raise ValueError(f"{name}: misplaced follow action in row {index + 1}")

    # In the wide Russian panel the second line includes the instrument.
    if name.startswith("now-credits-ru-") and not visible((1066, 1289, 1139, 1306)):
        raise ValueError(f"{name}: missing instrument next to the composer")


def check_navigation(image, name):
    # The Home page can be a valid, nonblank screenshot when a command was
    # ignored. Check the actual popup, queue tab and primary actions as well.
    if name == "menu-ru-1280x800-100":
        menu = image.crop((16, 56, 266, 280)).convert("L").histogram()
        if sum(menu[37:44]) < 40000 or sum(menu[210:]) < 800:
            raise ValueError("Missing menu background or entries")
    if name == "playing-next-en-1280x800-100":
        tabs = image.crop((930, 71, 1060, 116)).convert("L").histogram()
        if not 900 <= sum(tabs[210:]) <= 2500:
            raise ValueError("Missing selected Queue tab")
    buttons = {
        "login-ru-1024x700-100": ((370, 435, 650, 485), 8000),
        "new-releases-ru-1920x1080-125": ((352, 205, 430, 287), 2000),
        "settings-ru-3840x2160-200": ((1350, 635, 1965, 745), 14000),
    }
    if name in buttons:
        bounds, minimum = buttons[name]
        area = image.crop(bounds).convert("RGB")
        green = sum(n for n, (r, g, b) in area.getcolors(area.width * area.height)
                    if g > 155 and g > r + 65 and g > b + 50)
        if green < minimum:
            raise ValueError(f"{name}: missing primary action")


def validate(data, size, name):
    expected = tuple(map(int, size.split("x")))
    with Image.open(BytesIO(data), formats=["PNG"]) as image:
        if image.size != expected:
            raise ValueError(f"Expected {expected}, received {image.size}")
        image.load()
        gray = image.convert("L")
        low, high = gray.getextrema()
        if low == high:
            raise ValueError("Blank preview")
        check_navigation(image, name)
        check_profile_grid(gray, name)
        check_credits(gray, name)
        if name == "artist-playlists-ru-1380x1730-100":
            check_photo_edges(gray)
        elif name == "profile-library-ru-1380x1730-100":
            check_library_preview(gray)


async def check(folder, cases):
    params = StdioServerParameters(command=sys.executable, args=[str(SERVER)])
    async with stdio_client(params) as streams, ClientSession(*streams) as client:
        await client.initialize()
        tools = await client.list_tools()
        preview = next(tool for tool in tools.tools if tool.name == "preview")
        properties = preview.inputSchema["properties"]
        for index, field in enumerate(("screen", "language", "size")):
            supported = properties[field]["enum"]
            missing = {case[index] for case in cases}.difference(supported)
            if missing:
                raise ValueError(f"Unsupported preview {field}: {sorted(missing)}")
        if any(case[4] not in properties["zoom_percent"]["enum"] for case in cases):
            raise ValueError("Unsupported preview zoom")
        for screen, language, size, light, zoom in cases:
            name = f"{screen}-{language}-{size}-{zoom}"
            result = await client.call_tool("preview", {
                "screen": screen, "language": language, "size": size,
                "light": light, "zoom_percent": zoom, "delay_ms": 5000,
            })
            if result.isError:
                raise RuntimeError(f"{name}: {result.content[0].text}")
            if len(result.content) != 1 or result.content[0].type != "image":
                raise ValueError(f"{name}: expected one image")
            data = base64.b64decode(result.content[0].data, validate=True)
            validate(data, size, name)
            with (folder / f"{name}.png").open("xb") as output:
                output.write(data)
            print(f"PASS {name}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, help="New directory for screenshots")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--desktop", action="store_const", const=DESKTOP_CASES, dest="cases",
                       help="Run the additional desktop comparisons only")
    group.add_argument("--navigation", action="store_const", const=NAVIGATION_CASES, dest="cases",
                       help="Check login, navigation, settings and queue layouts")
    parser.set_defaults(cases=CASES)
    options = parser.parse_args()
    cases = options.cases
    destination = options.output
    if destination:
        destination.mkdir(parents=True, exist_ok=False)
        asyncio.run(check(destination, cases))
    else:
        with tempfile.TemporaryDirectory(prefix="SpotirustPreviews-") as temp:
            asyncio.run(check(Path(temp), cases))
