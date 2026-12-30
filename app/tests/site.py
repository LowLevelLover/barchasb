#!/usr/bin/env python3
"""Makes the pictures and films of the page on GitHub Pages (`site/images`), in
both languages, and the pictures of the READMEs (`docs/images`). Run it again
when the window looks different:

    nix shell nixpkgs#{wf-recorder,ffmpeg,gifsicle,adwaita-icon-theme}
    nix develop -c python3 app/tests/site.py [names] [--out FOLDER] [--app PATH]

Names: editor-light editor-dark new draw list print designs coffee docs
(default: all of them). `--out` writes into FOLDER in place of `site/images` and
`docs/images`, `--lang en` or `fa` makes one language only.

The window is the one of the newest release build, on the hidden screen of
`real_window.py`: nothing here can print. Positions are those of the window.
"""

import argparse
import base64
import csv
import io
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path

from real_window import ROOT, Screen, newest_app

SAMPLE = ROOT / "tests/data/site"
LANGUAGES = ["en", "fa"]
# Sizes of the window, in logical points. The pictures have twice as many.
BIG = (1280, 800)
MEDIUM = (1120, 640)
SMALL = (960, 620)
PRINT = (1010, 720)  # two labels fit beside each other in the print window
DOCS = (1360, 840)  # with 1.5 pixels for a point
SHARP = 2
TOP = 48  # the top bar
SETTINGS = 288  # the settings at the side
FILM_WIDTH = 1280  # pixels; the page shows the films half as wide
DESIGNS = ["price-tag", "shelf-label", "food", "address", "asset-tag", "box-label"]

# Where the buttons are. `x` from the start of the window's reading direction is
# turned over in Persian, where the window is mirrored.
TOOL_QR = (43, 203)
NEW = (24, 23)
FROM_END = {"persian": 217, "theme": 168, "list": 115, "print": 44}


def run(*command):
    subprocess.run([str(part) for part in command], check=True, stdout=subprocess.DEVNULL)


def pointer():
    """The plain pointer of Adwaita for the films, not the one of this computer."""
    for folder in os.environ.get("XDG_DATA_DIRS", "").split(":"):
        if (Path(folder) / "icons/Adwaita/cursors").is_dir():
            return {"XCURSOR_PATH": str(Path(folder) / "icons")}
    return {}


class Window:
    """The app in one language, on a screen of its own."""

    def __init__(self, options, code, size, label=None, dark=False, sharp=SHARP, printer="Label_printer"):
        self.code, self.size = code, size
        self.screen = Screen(size, sharp, env={"FAKE_LPSTAT_PRINTERS": printer} | pointer())
        # Sway draws the pointer and does not read XCURSOR_THEME: without this it is its own small one.
        self.screen.sway_do("seat * xcursor_theme Adwaita 24")
        self.screen.start(options.app, [label] if label else [], cwd=label.parent if label else self.screen.dir)
        if code == "fa":
            self.press(*self.from_end("persian", persian=False))
        if dark:
            self.press(*self.from_end("theme"))

    def x(self, x, persian=None):
        """A place counted from the side where reading begins."""
        persian = self.code == "fa" if persian is None else persian
        return self.size[0] - x if persian else x

    def from_end(self, name, persian=None):
        persian = self.code == "fa" if persian is None else persian
        return self.x(self.size[0] - FROM_END[name], persian), 23

    def press(self, x, y):
        self.screen.click(x, y)
        self.screen.settle()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.screen.close()


def barchasb_file(path, label):
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w") as out:
        out.writestr("mimetype", "application/x-barchasb")
        out.writestr("barchasb.json", '{"version":1}')
        out.writestr("label.json", json.dumps(label, ensure_ascii=False))
    path.write_bytes(data.getvalue())
    return path


def coffee(folder, code, change=lambda label: None):
    """The coffee label with its list, as `coffee.barchasb` in `folder`."""
    shutil.copy(SAMPLE / "bean.svg", folder / "bean.svg")
    shutil.copy(SAMPLE / f"coffee.{code}.csv", folder / "coffee.csv")
    label = json.loads((SAMPLE / f"coffee.{code}.json").read_text())
    label["list"]["file"] = "coffee.csv"
    change(label)
    return barchasb_file(folder / "coffee.barchasb", label)


# The list of the Persian pictures of the READMEs.
PRODUCTS = [
    ("زعفران قائنات", 1250000, "4.6 گرم", 2), ("پسته اکبری", 780000, "500 گرم", 4),
    ("چای لاهیجان", 320000, "450 گرم", 1), ("خرما مضافتی بم", 185000, "650 گرم", 3),
    ("گلاب قمصر کاشان", 210000, "1 لیتر", 2), ("عسل گون خوانسار", 540000, "900 گرم", 3),
    ("برنج هاشمی گیلان", 1480000, "10 کیلوگرم", 2), ("زرشک پفکی قائن", 260000, "250 گرم", 4),
]


def ean(twelve):
    total = sum(int(digit) * (3 if i % 2 else 1) for i, digit in enumerate(twelve))
    return f"{twelve}{(10 - total % 10) % 10}"


def products(folder):
    rows = [f"{name},{price},{ean(f'200{i:09}')},{weight},{copies}"
            for i, (name, price, weight, copies) in enumerate(PRODUCTS, 1)]
    (folder / "products.csv").write_text("\n".join(["name,price,barcode,weight,copies", *rows, ""]), "utf-8-sig")
    label = json.loads((ROOT / "examples/products.json").read_text())
    return barchasb_file(folder / "products.barchasb", label)


def label_box(screen, width_mm, height_mm):
    """Where the white label is: its left, top and points for one millimetre.
    It is the widest white run of the screen, between the tools and the settings."""
    image = screen.grab(2)
    across, down = image.size
    # Beside the label lies the yellow backing paper: so no cell of the list and
    # no panel is taken for it.
    paper = lambda x, y: (lambda r, g, b: r > b + 40 and g > b + 25)(*pixels[x, y])
    pixels = image.load()
    white = lambda x, y: sum(pixels[x, y]) >= 762
    best = (0, 0, 0)
    for y in range(TOP * 2, down - 100, 3):
        x = 200
        while x < across - 200:
            if white(x, y):
                start = x
                while x < across - 1 and white(x, y):
                    x += 1
                # The settings are white too, and lie at one side.
                if x - start > max(300, best[0]) and paper(start - 6, y) and paper(x + 6, y):
                    best = (x - start, start, y)
            x += 1
    length, start, row = best
    if not length:
        raise RuntimeError("no label on the screen")
    column = start + length // 100  # left of the frame of the label
    first = last = row
    while first > 0 and white(column, first - 1):
        first -= 1
    while last < down - 1 and white(column, last + 1):
        last += 1
    scale = length / 2 / width_mm
    return start / 2, (first + last) / 4 - height_mm * scale / 2, scale


def webp(screen, path):
    time.sleep(1.2)
    png = screen.dir / "shot.png"
    screen.shot(png)
    run("ffmpeg", "-v", "error", "-y", "-i", png, "-quality", "88", path)


def select_name(window):
    """Opens the list, then selects the text with the name."""
    window.press(*window.from_end("list"))
    time.sleep(0.6)
    window.screen.settle()
    left, top, scale = label_box(window.screen, 100, 60)
    window.press(left + 58 * scale if window.code == "en" else left + 42 * scale, top + 8 * scale)


# ------------------------------------------------------------------ films ----


def glide(screen, to, press=False, seconds=0.55):
    """Moves the pointer like a hand: slowly, fast, slowly. With `press` it drags."""
    a, b = screen.hand.x, screen.hand.y
    if press:
        screen.hand.button(True)
        time.sleep(0.18)
    steps = round(seconds * 60)
    for i in range(1, steps + 1):
        part = i / steps
        eased = 4 * part**3 if part < 0.5 else 1 - (2 - 2 * part) ** 3 / 2
        screen.hand.move(a + (to[0] - a) * eased, b + (to[1] - b) * eased)
        time.sleep(seconds / steps)
    if press:
        time.sleep(0.18)
        screen.hand.button(False)
    screen.hand.roundtrip()


def point_and_press(screen, x, y):
    glide(screen, (x, y))
    time.sleep(0.12)
    screen.hand.button(True)
    time.sleep(0.06)
    screen.hand.button(False)
    screen.hand.roundtrip()


def film(window, folder, name, part, act):
    """Films this part of the window while `act` runs, and saves a GIF and its
    last picture, which is for people who want no movement."""
    screen = window.screen
    x, y, width, height = part
    screen.move(x + width / 2, y + height * 0.62)
    time.sleep(0.9)
    video = screen.dir / "film.mkv"
    recorder = subprocess.Popen(
        ["wf-recorder", "-y", "-D", "-r", "30", "-c", "libx264rgb", "-p", "crf=0", "-p", "preset=ultrafast",
         "-f", str(video)], env=screen.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(0.9)
        act(screen)
        time.sleep(1.6)
    finally:
        recorder.send_signal(signal.SIGINT)
        recorder.wait(20)
    crop = ":".join(str(round(side * SHARP)) for side in (width, height, x, y))
    scale = f"crop={crop},scale={FILM_WIDTH}:-2:flags=lanczos"
    colours = "split[a][b];[a]palettegen=max_colors=128:stats_mode=full[p];[b][p]paletteuse=dither=none"
    gif = folder / f"{name}.gif"
    run("ffmpeg", "-v", "error", "-y", "-i", video, "-vf", f"fps=15,{scale},{colours}", gif)
    run("gifsicle", "-b", "-O3", "--lossy=30", gif)
    run("ffmpeg", "-v", "error", "-y", "-sseof", "-0.3", "-i", video, "-frames:v", "1", "-vf", scale,
        "-quality", "85", folder / f"{name}.webp")


def without_settings(window):
    """The part of a medium window with the tools, the label and the list."""
    return (SETTINGS if window.code == "fa" else 0, TOP, window.size[0] - SETTINGS, window.size[1] - TOP)


# --------------------------------------------------------------- pictures ----


def editor(options, code, folder, data, dark):
    look = "dark" if dark else "light"
    with Window(options, code, BIG, coffee(data, code), dark) as window:
        select_name(window)
        picture = folder / f"editor-{look}.webp"
        webp(window.screen, picture)
        # What other sites show beside a link to the page. Not all of them know WebP.
        if not dark:
            top = "crop=iw:iw*630/1200:0:0,scale=1200:630:flags=lanczos"
            run("ffmpeg", "-v", "error", "-y", "-i", picture, "-vf", top, "-q:v", "3", folder / "social.jpg")


def film_new(options, code, folder, data):
    with Window(options, code, SMALL) as window:
        def act(screen):
            point_and_press(screen, window.x(NEW[0]), NEW[1])
            time.sleep(0.6)
            screen.settle()
            time.sleep(1.3)
            glide(screen, (window.x(PRICE_TAG[0]), PRICE_TAG[1]))
            time.sleep(0.5)
            point_and_press(screen, window.x(FOOD[0]), FOOD[1])
            time.sleep(0.7)
            screen.settle()
            time.sleep(0.7)
        film(window, folder, "new", (0, 0, *SMALL), act)


def film_draw(options, code, folder, data):
    def less(label):
        # The film adds the QR code. The text beside it is not needed.
        label["objects"] = [o for o in label["objects"]
                            if o["type"] != "qr" and not (o["type"] == "text" and 44 < o["y_mm"] < 47.5)]

    with Window(options, code, MEDIUM, coffee(data, code, less)) as window:
        def act(screen):
            left, top, mm = label_box(screen, 100, 60)
            at = lambda x, y: (left + x * mm, top + y * mm)
            point_and_press(screen, window.x(TOOL_QR[0]), TOOL_QR[1])
            time.sleep(1.5)
            # A new QR code is 15 x 15 mm in the middle. Smaller first, from its
            # corner, then into the free place.
            glide(screen, at(57.5, 37.5))
            glide(screen, at(42.5 + 12, 22.5 + 12), press=True, seconds=0.7)
            time.sleep(0.5)
            glide(screen, at(42.5 + 6, 22.5 + 6))
            x = 5 + 6 if code == "fa" else 95 - 6
            glide(screen, at(x, 51), press=True, seconds=1.1)
            time.sleep(0.5)
        film(window, folder, "draw", without_settings(window), act)


def film_list(options, code, folder, data):
    with Window(options, code, MEDIUM, coffee(data, code)) as window:
        window.press(*window.from_end("list"))
        time.sleep(0.9)
        window.screen.settle()

        def act(screen):
            point_and_press(screen, window.x(PAGER_NEXT[0]), PAGER_NEXT[1])
            time.sleep(0.8)
            screen.click(screen.hand.x, screen.hand.y)
            time.sleep(0.9)
            price = window.x(PRICE_3[0])
            point_and_press(screen, price, PRICE_3[1])
            time.sleep(0.3)
            screen.key("ctrl+a")
            # The label follows every key. No Enter: it would go to the next row.
            glide(screen, (price + 40, PRICE_3[1] + 45), seconds=0.3)
            for letter in "1050000" if code == "fa" else "18.5":
                screen.type(letter)
                time.sleep(0.09)
            time.sleep(1.2)
        film(window, folder, "list", without_settings(window), act)


def film_print(options, code, folder, data):
    with Window(options, code, PRINT, coffee(data, code)) as window:
        def act(screen):
            point_and_press(screen, *window.from_end("print"))
            time.sleep(0.6)
            screen.settle()
            time.sleep(1.7)
            point_and_press(screen, window.x(PROBLEMS[0]), PROBLEMS[1])
            time.sleep(1.5)
            point_and_press(screen, window.x(ALL_ROWS[0]), ALL_ROWS[1])
            time.sleep(0.6)
        film(window, folder, "print", (0, 0, *PRINT), act)


# Where the films press, in a window of their size, counted from the side where
# reading begins.
PRICE_TAG = (624, 160)  # the cards in the window for a new label, 960 x 620
FOOD = (432, 340)
PAGER_NEXT = (493, 368)  # 1120 x 640 with the list
PRICE_3 = (763, 561)
PROBLEMS = (460, 55)  # in the print window, 1010 x 720
ALL_ROWS = (382, 55)


# ----------------------------------------------------------------- labels ----


def command():
    program = ROOT / "target/release/barchasb"
    run("cargo", "build", "--release", "--quiet", "--manifest-path", ROOT / "Cargo.toml", "--bin", "barchasb")
    return program


def printed(label, path, data):
    """A label as it is printed, drawn by the `barchasb` command."""
    file = data / "label.json"
    file.write_text(json.dumps(label, ensure_ascii=False))
    run(command(), "preview", file, path)


def filled(label, values):
    """Puts these values into the label: the command fills nothing in."""
    rest = {k: v for k, v in label.items() if k not in ("columns", "list")}
    text = json.dumps(rest, ensure_ascii=False)
    return json.loads(re.sub(r'\{([^{}"]+)\}', lambda m: values[m.group(1)], text))


def designs(options, code, folder, data):
    dates = ({"today": "۱۴۰۵/۱۰/۰۸", "انقضا": "۱۴۰۶/۰۴/۰۸"} if code == "fa"
             else {"today": "2026-12-29", "best_before": "2027-06-29"})
    for name in DESIGNS:
        label = json.loads((ROOT / f"designs/{name}.{code}.json").read_text())
        printed(filled(label, dates), folder / f"{name}.png", data)


def persian_digits(text):
    return text.translate(str.maketrans("0123456789", "۰۱۲۳۴۵۶۷۸۹"))


def coffee_labels(options, code, folder, data):
    label = json.loads((SAMPLE / f"coffee.{code}.json").read_text())
    # A picture in the label itself: without a list, no file can be named.
    bean = base64.b64encode((SAMPLE / "bean.svg").read_bytes()).decode()
    for one in label["objects"]:
        if one["type"] == "image":
            del one["file"]
            one["data"] = bean
    rows = list(csv.reader((SAMPLE / f"coffee.{code}.csv").read_text("utf-8-sig").splitlines()))[1:]
    for row in (1, 2, 3):
        name, notes, weight, price, barcode = rows[row - 1][:5]
        if code == "fa":
            values = {"price": persian_digits(f"{int(float(price)):,}".replace(",", "٬")),
                      "weight": persian_digits(weight), "best_before": "۱۴۰۶/۰۷/۰۸"}
        else:
            values = {"price": f"{float(price):.2f}", "weight": weight, "best_before": "2027-09-29"}
        printed(filled(label, {"name": name, "notes": notes, "barcode": barcode} | values),
                folder / f"coffee-{row}.png", data)


def as_in_the_readmes(label):
    """The coffee label of the READMEs: that of the website, with a longer note
    beside the QR code, a line more, and the lines a little lower or higher."""
    places = {"{name}": 3.2, "{notes}": 13.8, "€ {price}": 22.7,
              "Net weight {weight}": 38, "Best before {best_before}": 44}
    for item in label["objects"]:
        if item["type"] == "line":
            item["y_mm"] = 22.6
        elif item["type"] == "qr":
            item.update(x_mm=81.3, y_mm=43.3, width_mm=14, height_mm=14)
        elif item.get("text") == "Brewing tips":
            item.update(x_mm=50, y_mm=46.2, text="Scan for brewing tips")
        elif item.get("text") in places:
            item["y_mm"] = places[item["text"]]
    label["objects"].append({"type": "text", "x_mm": 5, "y_mm": 50, "width_mm": 45, "height_mm": 5,
                             "text": "Roasted to order", "size_pt": 9})


def docs(options, folder, data):
    """The pictures of the READMEs: the coffee label, and the list of the
    examples in Persian."""
    for look in ("light", "dark", "persian"):
        code = "fa" if look == "persian" else "en"
        own = data / f"docs-{look}"
        own.mkdir()
        label = products(own) if look == "persian" else coffee(own, "en", as_in_the_readmes)
        with Window(options, code, DOCS, label, look == "dark", sharp=1.5, printer="Test_printer") as window:
            select_name(window)
            time.sleep(1.2)
            window.screen.shot(folder / f"editor-{look}.png")
            window.press(*window.from_end("print"))
            time.sleep(2)
            window.screen.settle()
            window.screen.shot(folder / f"print-{look}.png")


PICTURES = {
    "editor-light": lambda o, c, f, d: editor(o, c, f, d, False),
    "editor-dark": lambda o, c, f, d: editor(o, c, f, d, True),
    "new": film_new,
    "draw": film_draw,
    "list": film_list,
    "print": film_print,
    "designs": designs,
    "coffee": coffee_labels,
}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("names", nargs="*", choices=[[], *PICTURES, "docs"], metavar="name")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--app")
    parser.add_argument("--lang", choices=LANGUAGES)
    options = parser.parse_intermixed_args()
    options.app = str(Path(options.app or newest_app()).resolve())
    for name in options.names or [*PICTURES, "docs"]:
        if name in ("new", "draw", "list", "print"):
            for program in ("wf-recorder", "ffmpeg", "gifsicle"):
                if not shutil.which(program):
                    raise SystemExit(f"{program} is not in PATH: nix shell nixpkgs#{{wf-recorder,ffmpeg,gifsicle}}")
        for code in [options.lang] if options.lang else LANGUAGES:
            with tempfile.TemporaryDirectory(prefix="barchasb-site-") as own:
                if name == "docs":
                    if code == LANGUAGES[0] or options.lang:
                        folder = options.out / "docs" if options.out else ROOT / "docs/images"
                        folder.mkdir(parents=True, exist_ok=True)
                        docs(options, folder, Path(own))
                else:
                    folder = (options.out or ROOT / "site/images") / code
                    folder.mkdir(parents=True, exist_ok=True)
                    PICTURES[name](options, code, folder, Path(own))
            print(f"{name}, {code}: in {folder}", flush=True)


if __name__ == "__main__":
    sys.exit(main())
