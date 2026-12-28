"""Opens a page of this computer with a command, and checks that it shows: seen.py PICTURE COMMAND...

The command gets DISPLAY, a hidden screen, and the address of the page as its last argument. PICTURE is a PNG file. With xdotool,
a second picture shows a new tab, and a click on the page has to fill the screen. SYSTEM is the title of the page."""

import html
import http.server
import os
import pathlib
import shutil
import struct
import subprocess
import sys
import tempfile
import threading
import time
import zlib

WIDTH, HEIGHT = 1280, 800
COLOR = (42, 157, 63)
PAGE = (
    "<!doctype html><title>%s</title><body style='margin:0;background:rgb(%d %d %d)'><h1>Brume</h1>"
    "<script>fetch('/script-' + navigator.userAgent.length);"
    "onclick = () => document.documentElement.requestFullscreen()</script>" % (html.escape(os.environ.get("SYSTEM", "Seen")), *COLOR)
).encode()
PATIENCE = float(os.environ.get("PATIENCE", 90))
asked = []


class Site(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked.append(self.path)
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(PAGE)))
        self.end_headers()
        self.wfile.write(PAGE)

    def log_message(self, *arguments):
        pass


def pixels(folder):
    """The lines of the screen, four bytes for each point: blue, green, red and nothing."""
    content = pathlib.Path(folder, "Xvfb_screen0").read_bytes()
    return content[-WIDTH * HEIGHT * 4 :]


def share(content):
    """The part of the screen that has the color of the page, from 0 to 100."""
    wanted = bytes([COLOR[2], COLOR[1], COLOR[0]])
    return sum(content[place : place + 3] == wanted for place in range(0, len(content), 4)) * 100 // (WIDTH * HEIGHT)


def save(content, path):
    rows = bytearray()
    for y in range(HEIGHT):
        line = content[y * WIDTH * 4 : (y + 1) * WIDTH * 4]
        colors = bytearray(WIDTH * 3)
        colors[0::3], colors[1::3], colors[2::3] = line[2::4], line[1::4], line[0::4]
        rows += b"\0" + colors
    chunks = [(b"IHDR", struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0)), (b"IDAT", zlib.compress(bytes(rows), 9)), (b"IEND", b"")]
    with open(path, "wb") as picture:
        picture.write(b"\x89PNG\r\n\x1a\n")
        for name, data in chunks:
            picture.write(struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data)))


def main():
    picture, command = sys.argv[1], sys.argv[2:]
    site = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=site.serve_forever, daemon=True).start()
    address = f"http://127.0.0.1:{site.server_port}/"
    with tempfile.TemporaryDirectory() as folder:
        # Another account can use this screen: it holds nothing, and ends with this program.
        screen = subprocess.Popen(
            ["Xvfb", "-displayfd", "1", "-ac", "-screen", "0", f"{WIDTH}x{HEIGHT}x24", "-fbdir", folder],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
        )
        display = ":" + screen.stdout.readline().strip()
        started = time.monotonic()
        brume = subprocess.Popen([*command, address], env={**os.environ, "DISPLAY": display})
        page, full = 0, None
        while time.monotonic() - started < PATIENCE and brume.poll() is None:
            time.sleep(0.5)
            page = share(pixels(folder))
            has_run = any(path.startswith("/script-") for path in asked)
            if page > 33 and has_run:
                break
        seconds = time.monotonic() - started
        # The interface of Brume can come after the page.
        time.sleep(5)
        save(pixels(folder), picture)
        if shutil.which("xdotool"):
            def act(*order):
                subprocess.run(["xdotool", *order], env={**os.environ, "DISPLAY": display})
                time.sleep(4)

            act("key", "ctrl+t")
            save(pixels(folder), picture.replace(".png", "-tab.png"))
            act("key", "ctrl+w")
            act("mousemove", "900", "600", "click", "1")
            full = share(pixels(folder))
            save(pixels(folder), picture.replace(".png", "-full.png"))
        is_alive = brume.poll() is None
        screen.terminate()
        screen.wait()
        try:
            brume.wait(20)
        except subprocess.TimeoutExpired:
            brume.kill()
    print(f"page on {page}% of the screen after {seconds:.1f} s, {full}% once full, asked: {asked}, still open: {is_alive}")
    sys.exit(0 if page > 33 and (full is None or full > 90) and is_alive else 1)


main()
