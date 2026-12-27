"""Draws the images of the README files, in docs/images/readme.

    python3 scripts/readme/draw.py [names of images...]

Needs NumPy, Pillow, and Chrome or Chromium. The gestures come from gestures.py, everything else from page.html.
The pictures of the program are in docs/images/readme/real: their place stays empty while they are not there."""

import http.server
import shutil
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

from PIL import Image

import gestures

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "docs/images/readme"
NAMES = ["filters", "typed", "file", "erased", "installer", "smartscreen", "download-windows", "watch"]
NAMES = [f"{name}-{tongue}" for name in NAMES for tongue in ("fr", "en")]
NAMES += [f"{name}-{tongue}{end}" for name in ("banner", "compare", "contribute", "download-linux") for tongue in ("fr", "en") for end in ("", "-dark")]
NAMES += ["star-fr", "star-en", "share-fr", "share-en", "strip"]


class Files(http.server.SimpleHTTPRequestHandler):
    """The page, its fonts and its pictures, for this computer only."""

    places = {"": HERE, "real": OUT / "real", "fonts": ROOT / "ui/fonts", "art": ROOT / "ui/art"}

    def translate_path(self, path):
        folder, _, name = path.partition("?")[0].strip("/").rpartition("/")
        return str(self.places.get(folder, HERE) / name)

    def log_message(self, *_):
        pass


def photograph(address, path):
    program = next(filter(None, map(shutil.which, ("chromium", "google-chrome", "chrome"))))
    options = ["--headless", "--hide-scrollbars", "--no-proxy-server", "--default-background-color=00000000"]
    options += ["--force-device-scale-factor=1", "--window-size=2700,1700", "--virtual-time-budget=4000"]
    # Chrome refuses its sandbox to the administrator. It opens nothing here but this page.
    options += ["--no-sandbox"]
    subprocess.run([program, *options, f"--screenshot={path}", address], check=True, capture_output=True)
    return Image.open(path).convert("RGBA")


def keep(image, name):
    image = image.crop(image.getbbox())
    # Few colors: the files stay small, and the squares stay sharp.
    if image.getextrema()[3][0] == 255:
        image = image.convert("RGB").quantize(200, dither=Image.Dither.NONE)
    image.save(OUT / f"{name}.png", optimize=True)


def main(wanted):
    with tempfile.TemporaryDirectory() as folder:
        folder = Path(folder)
        gestures.draw(folder)
        Files.places["strokes"] = folder
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Files)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        for name in wanted or NAMES:
            address = f"http://127.0.0.1:{server.server_port}/page.html?{name}"
            keep(photograph(address, folder / "picture.png"), name)
            print(name)


if __name__ == "__main__":
    main(sys.argv[1:])
