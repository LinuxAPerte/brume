"""The hands and the eyes of wayland.sh: wayland.py PROGRAM FOLDER SCALE PICTURES."""

import base64
import http.server
import os
import pathlib
import socket
import struct
import subprocess
import sys
import threading
import time
import urllib.parse

WIDTH, HEIGHT = 1280, 800
COLOR = (42, 157, 63)
TEXT, USER, PASSWORD = "Un phare à côté", "ada", "lamp-4821-post"
ALLOWED = "Basic " + base64.b64encode(f"{USER}:{PASSWORD}".encode()).decode()
PAGE = """<!doctype html><title>Page</title><style>
body { margin: 0; background: rgb(%d %d %d) } body > * { position: fixed; left: 0 }</style>
<textarea style='top: 60px; width: 300px; height: 60px'></textarea>
<a href='/notes' style='top: 140px; font: 40px monospace'>Notes</a>
<button style='top: 220px; height: 60px; width: 200px' onclick='document.documentElement.requestFullscreen()'>Film</button><script>
const box = document.querySelector('textarea');
box.oninput = () => fetch('/typed?' + encodeURIComponent(box.value));
onkeydown = (event) => event.target === box || fetch('/key?' + event.key);
fetch('/ready');
</script>""" % COLOR
# Points of the window. The page is on the right of the tabs, under the tools.
BOX, LINK, FILM, NOTHING = (400, 140), (360, 220), (400, 310), (900, 600)
LEFT, RIGHT = 272, 273
asked, answers = [], []


class Site(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        asked.append(urllib.parse.unquote(self.path))
        status, headers, content = 200, {"Content-Type": "text/html"}, PAGE
        if self.path == "/notes":
            headers, content = {"Content-Disposition": "attachment; filename=notes.txt"}, "notes"
        if self.path == "/locked":
            answers.append(self.headers.get("Authorization"))
            if answers[-1] != ALLOWED:
                status, headers["WWW-Authenticate"], content = 401, 'Basic realm="Notes"', "Refused"
        self.send_response(status)
        for name, value in {**headers, "Content-Length": len(content.encode())}.items():
            self.send_header(name, str(value))
        self.end_headers()
        self.wfile.write(content.encode())

    def log_message(self, *arguments):
        pass


class Mouse:
    """Stays plugged in between two gestures. No common tool does: each click then takes the mouse away from the window. The
    numbers are those of the protocols `wayland` and `wlr-virtual-pointer-unstable-v1`."""

    def __init__(self):
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"]))
        registry, end, manager, self.pointer = 2, 3, 4, 5
        self.send(1, 1, registry)
        self.send(1, 0, end)
        wanted = b"zwlr_virtual_pointer_manager_v1\0"
        name = None
        while True:
            sender, head = struct.unpack("=II", self.receive(8))
            body = self.receive((head >> 16) - 8)
            if sender == end:
                break
            if sender == registry and body[8 : 8 + len(wanted)] == wanted:
                name = struct.unpack("=I", body[:4])[0]
        self.send(registry, 0, name, wanted, 1, manager)
        self.send(manager, 0, 0, self.pointer)

    def receive(self, size):
        content = b""
        while len(content) < size:
            content += self.socket.recv(size - len(content)) or sys.exit("The compositor stopped")
        return content

    def send(self, target, order, *values):
        body = b""
        for value in values:
            is_text = isinstance(value, bytes)
            body += struct.pack("=I", len(value)) + value + b"\0" * (-len(value) % 4) if is_text else struct.pack("=I", value)
        self.socket.sendall(struct.pack("=II", target, (len(body) + 8) << 16 | order) + body)

    def act(self, order, *values):
        self.send(self.pointer, order, time.monotonic_ns() // 1_000_000 & 0xFFFFFFFF, *values)
        self.send(self.pointer, 4)
        time.sleep(0.2)

    def click(self, place, button=LEFT):
        self.act(1, *place, WIDTH, HEIGHT)
        self.act(2, button, 1)
        self.act(2, button, 0)
        time.sleep(1)


def write(*text):
    # A keyboard for each call: the window loses it and gets it back, and needs a moment to listen again.
    subprocess.run(["wtype", "-s", "300", *text], check=True)
    time.sleep(1)


def press(keys):
    *held, key = keys.split("+")
    write(*sum((["-M", name] for name in held), []), "-k", key, *sum((["-m", name] for name in held), []))


def go(address):
    press("ctrl+l")
    write(address)
    press("Return")


def typed():
    return [path for path in asked if path.startswith("/typed?")][-1:]


def share():
    """How much of the screen has the color of the page."""
    content = subprocess.run(["grim", "-t", "ppm", "-"], check=True, capture_output=True).stdout
    points = content.split(b"\n", 3)[3]
    return sum(points[place : place + 3] == bytes(COLOR) for place in range(0, len(points), 3 * 97)) * 291 / len(points)


def main():
    program, folder, scale, pictures = sys.argv[1], pathlib.Path(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
    results = []

    def check(name, is_done, patience=30):
        end = time.monotonic() + patience
        while not (found := is_done()) and time.monotonic() < end:
            time.sleep(0.3)
        results.append(bool(found))
        print("ok    " if found else "FAILED", name, flush=True)
        if pictures:
            subprocess.run(["grim", f"{pictures}/wayland-{scale}-{len(results)}.png"], check=True)

    # Without its own lists, Brume would fetch them.
    lists = folder / "data/blocker/lists"
    lists.mkdir(parents=True)
    (lists / "test").write_text("[Adblock Plus 2.0]\n/never-requested/\n")
    (folder / "data/settings.json").write_text("{}")
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    site = f"http://127.0.0.1:{server.server_port}"
    with open(folder / "brume.log", "wb") as log:
        command = ["dbus-run-session", "--", program, "--data-dir", str(folder / "data"), f"{site}/page"]
        brume = subprocess.Popen(command, stdout=log, stderr=log, start_new_session=True)
    try:
        check("the page is on the screen", lambda: "/ready" in asked and share() > 0.6, 90)
        time.sleep(3)
        mouse, whole = Mouse(), share()
        mouse.click(NOTHING, RIGHT)
        check("the right button opens a menu", lambda: share() < whole - 0.02)
        press("Escape")
        check("Escape closes it", lambda: share() > whole - 0.005)
        mouse.click(BOX)
        write(TEXT)
        check("the page receives what is typed", lambda: typed() == [f"/typed?{TEXT}"])
        for keys in ["ctrl+a", "ctrl+c", "End", "ctrl+v"]:
            press(keys)
        check("a text is copied and pasted", lambda: typed() == [f"/typed?{TEXT * 2}"])
        mouse.click(NOTHING)
        go(f"{site}/next")
        check("the address bar receives an address", lambda: "/next" in asked)
        check("the page reads nothing of it", lambda: not any(path.startswith("/key?") for path in asked), 1)
        time.sleep(2)
        mouse.click(LINK)
        check("a file is saved", lambda: [file.read_text() for file in folder.rglob("notes*.txt")] == ["notes"])
        go(f"{site}/locked")
        check("the site asks for a password", lambda: answers)
        time.sleep(2)
        write(USER)
        press("Tab")
        write(PASSWORD)
        press("Return")
        check("the site receives the password", lambda: answers[-1:] == [ALLOWED])
        go(f"{site}/page")
        check("the page comes back", lambda: asked.count("/page") == 2 and share() > 0.6)
        time.sleep(2)
        mouse.click(FILM)
        check("the page fills the screen", lambda: share() > 0.9)
        press("Escape")
        check("Escape gives the tools back", lambda: 0.6 < share() < whole + 0.01)
        check("Brume is still there", lambda: brume.poll() is None, 1)
    finally:
        os.killpg(brume.pid, 15)
        brume.wait(20)
    if not all(results):
        print((folder / "brume.log").read_text(errors="replace")[-2000:], file=sys.stderr)
        print("asked:", asked, file=sys.stderr)
    sys.exit(not all(results))


main()
