#!/usr/bin/env python3
"""The real window on a hidden screen, used like a user would.

    python3 app/tests/real_window.py shot out.png [options] [steps]
    python3 app/tests/real_window.py check [numbers] [--app PATH] [--out DIR]

No program that is started here can print: `lp` and `lpstat` of
`tests/data/fake-lp` come first in PATH, CUPS has no server, the XDG folders are
temporary ones, and the screen is a hidden one, never the user's own. All of that
is read back from the running program before anything else is done. Start the app
in no other way.

`check` runs the checks and says PASS, FAIL, or LOOK with a picture that
somebody has to judge. R14 measures with the label of `BARCHASB_BENCH`.

Needs `sway`, `grim`, `xkbcli` and Python with Pillow (all in `nix develop`).

Options of `shot` (coordinates and sizes are in logical points):
    --file PATH      the first argument of the app: the label to start with
    --app PATH       another program (default: the newest one in target/)
    --size WxH       size of the window (default 1280x800)
    --scale S        scale of the screen (default 1)
    --logical        pictures in logical points, not in pixels of the screen
    --layout L       keyboard layout of `key:` steps (default us,ir)
    --env K=V        more environment, can be given more than once
    --seed DIR       copy DIR/config and DIR/data to the XDG folders first
    --keep           keep the temporary folder and print its path
    --log            print what the app wrote

Steps, in the order in which they are given:
    click:X,Y   dblclick:X,Y   move:X,Y
    down:X,Y    up
    drag:X1,Y1:X2,Y2
    key:ctrl+z  key:Escape  key:shift+Tab  key:alt+Left  key:ctrl+bracketright
    hold:alt    release:alt          (ctrl, shift, alt: for drags and the wheel)
    layout:ir                        (the group of --layout that `key:` types in)
    type:TEXT                        (any text, also Persian; \\n is Enter)
    wheel:X,Y:N                      (N notches, down is positive)
    swipe:X,Y:DX,DY                  (like two fingers on a touchpad)
    wait:SECONDS
    shot:FILE.png                    (one more picture, at this moment)
    lp:FILE                          (what the last print sent to the fake lp)
"""

import argparse
import atexit
import base64
import ctypes
import io
import json
import math
import os
import re
import shutil
import signal
import socket
import statistics
import struct
import subprocess
import sys
import tempfile
import time
import traceback
import zipfile
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageStat

ROOT = Path(__file__).resolve().parents[2]
FAKE_LP = ROOT / "tests/data/fake-lp"
GPU = "/dev/dri/renderD128"
APP_ID = "org.barchasb.designer"
BACKGROUND = (0x77, 0x77, 0x77)  # of the screen, where there is no window


class Unsafe(Exception):
    pass


# What keeps a program from the printer and from the user's screen and files.
# Nobody may give these another value.
PROTECTED = {"PATH", "CUPS_SERVER", "FAKE_LP_DIR", "HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME",
             "XDG_RUNTIME_DIR", "WAYLAND_DISPLAY", "DISPLAY"}


# ---------------------------------------------------------------- Wayland ----
# A pointer and a keyboard of our own, spoken in the wire protocol of Wayland:
# a user's hand on the hidden screen.


def _string(text):
    data = text.encode() + b"\0"
    return struct.pack("=I", len(data)) + data + b"\0" * (-len(data) % 4)


class Hand:
    # Evdev key codes.
    KEYS = dict(
        zip("qwertyuiop", range(16, 26)),
        **dict(zip("asdfghjkl", range(30, 39))),
        **dict(zip("zxcvbnm", range(44, 51))),
        **dict(zip("123456789", range(2, 11))),
        **{f"F{n}": code for n, code in zip(range(1, 11), range(59, 69))},
    )
    KEYS |= {
        "0": 11, "Escape": 1, "minus": 12, "equal": 13, "BackSpace": 14, "Tab": 15,
        "bracketleft": 26, "bracketright": 27, "Return": 28, "semicolon": 39,
        "apostrophe": 40, "grave": 41, "backslash": 43, "comma": 51, "period": 52,
        "slash": 53, "space": 57, "plus": 13, "kp_minus": 74, "kp_plus": 78,
        "Home": 102, "Up": 103, "Page_Up": 104, "Left": 105, "Right": 106,
        "End": 107, "Down": 108, "Page_Down": 109, "Insert": 110, "Delete": 111,
    }
    MODIFIERS = {"shift": (42, 1), "ctrl": (29, 4), "alt": (56, 8), "super": (125, 64)}

    def __init__(self, path, layout, size):
        self.width, self.height = size
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.connect(str(path))
        self.buffer = b""
        self.next = 1  # object 1 is the display
        self.globals = {}
        self.done = set()
        self.registry = self._new()
        self._send(1, 1, struct.pack("=I", self.registry))
        self.roundtrip()
        seat = self._bind("wl_seat", 5)
        pointers = self._bind("zwlr_virtual_pointer_manager_v1", 1)
        keyboards = self._bind("zwp_virtual_keyboard_manager_v1", 1)
        self.pointer = self._new()
        self._send(pointers, 0, struct.pack("=II", seat, self.pointer))
        self.keyboard = self._new()
        self._send(keyboards, 0, struct.pack("=II", seat, self.keyboard))
        self.layout = layout
        self.layout_keymap = self._compile(layout)
        self.keymap = None
        self.group = 0
        self.held = []
        self.x = self.y = 0
        self._use(self.layout_keymap)
        self.roundtrip()

    def _new(self):
        self.next += 1
        return self.next

    def _send(self, object, opcode, args=b"", fds=()):
        message = struct.pack("=II", object, (8 + len(args)) << 16 | opcode) + args
        if fds:
            socket.send_fds(self.socket, [message], list(fds))
        else:
            self.socket.sendall(message)

    def _bind(self, interface, version):
        name, offered = self.globals[interface]
        new = self._new()
        self._send(self.registry, 0, struct.pack("=I", name) + _string(interface)
                   + struct.pack("=II", min(version, offered), new))
        return new

    def roundtrip(self):
        callback = self._new()
        self._send(1, 0, struct.pack("=I", callback))
        while callback not in self.done:
            data = self.socket.recv(65536)
            if not data:
                raise RuntimeError("the hidden screen ended")
            self.buffer += data
            while len(self.buffer) >= 8:
                object, word = struct.unpack_from("=II", self.buffer)
                size, opcode = word >> 16, word & 0xFFFF
                if len(self.buffer) < size:
                    break
                body, self.buffer = self.buffer[8:size], self.buffer[size:]
                if object == 1 and opcode == 0:
                    raise RuntimeError(f"Wayland error: {body[12:].split(chr(0).encode())[0]}")
                if object == self.registry and opcode == 0:
                    name, length = struct.unpack_from("=II", body)
                    interface = body[8:8 + length - 1].decode()
                    version = struct.unpack_from("=I", body, 8 + length + (-length % 4))[0]
                    self.globals[interface] = (name, version)
                if object > 2 and opcode == 0 and size == 12:
                    self.done.add(object)

    @staticmethod
    def _compile(layout):
        return subprocess.run(["xkbcli", "compile-keymap", "--layout", layout],
                              check=True, capture_output=True).stdout

    def _use(self, keymap):
        if keymap == self.keymap:
            return
        fd = os.memfd_create("keymap")
        os.write(fd, keymap + b"\0")
        self._send(self.keyboard, 0, struct.pack("=II", 1, len(keymap) + 1), [fd])
        os.close(fd)
        self.keymap = keymap
        self.roundtrip()
        time.sleep(0.03)

    def _ms(self):
        return int(time.monotonic() * 1000) & 0xFFFFFFFF

    def _modifiers(self):
        mask = 0
        for name in self.held:
            mask |= self.MODIFIERS[name][1]
        self._send(self.keyboard, 2, struct.pack("=IIII", mask, 0, 0, self.group))

    def _key(self, code, down):
        self._send(self.keyboard, 1, struct.pack("=III", self._ms(), code, int(down)))

    def hold(self, name):
        self._use(self.layout_keymap)
        self._key(self.MODIFIERS[name][0], True)
        self.held.append(name)
        self._modifiers()
        time.sleep(0.02)

    def release(self, name):
        self._use(self.layout_keymap)
        self.held.remove(name)
        self._key(self.MODIFIERS[name][0], False)
        self._modifiers()
        time.sleep(0.02)

    def key(self, chord):
        """`ctrl+shift+z`, by the place of the key, whatever the layout types."""
        self._use(self.layout_keymap)
        *modifiers, name = chord.split("+") if chord != "+" else ["plus"]
        code = self.KEYS[name if name in self.KEYS else name.lower()]
        for modifier in modifiers:
            self.hold(modifier)
        self._modifiers()
        self._key(code, True)
        time.sleep(0.02)
        self._key(code, False)
        for modifier in reversed(modifiers):
            self.release(modifier)
        self.roundtrip()
        time.sleep(0.03)

    def type(self, text):
        """Types any text, with a keymap that has a key for each of its letters."""
        letters = sorted(set(text))
        special = {"\n": "Return", "\t": "Tab"}
        codes = "".join(f"<K{i}> = {i + 9};" for i in range(len(letters)))
        symbols = "".join(
            f"key <K{i}> {{[{special.get(c, f'U{ord(c):04X}')}]}};" for i, c in enumerate(letters))
        keymap = (f'xkb_keymap {{ xkb_keycodes "(unnamed)" {{ minimum = 8; maximum = {len(letters) + 9}; {codes} }};'
                  'xkb_types "(unnamed)" { include "complete" };'
                  'xkb_compatibility "(unnamed)" { include "complete" };'
                  f'xkb_symbols "(unnamed)" {{ {symbols} }}; }};').encode()
        self._use(keymap)
        group, self.group = self.group, 0
        self._modifiers()
        for letter in text:
            code = letters.index(letter) + 1
            self._key(code, True)
            self._key(code, False)
            time.sleep(0.015)
        self.group = group
        self.roundtrip()
        time.sleep(0.05)
        self._use(self.layout_keymap)
        self._modifiers()

    def set_group(self, group):
        names = self.layout.split(",")
        self.group = names.index(group)
        self._use(self.layout_keymap)
        self._modifiers()

    def move(self, x, y):
        self.x, self.y = x, y
        self._send(self.pointer, 1, struct.pack(
            "=IIIII", self._ms(), round(x * 16), round(y * 16), self.width * 16, self.height * 16))
        self._send(self.pointer, 4)

    def button(self, down, button=0x110):
        self._send(self.pointer, 2, struct.pack("=III", self._ms(), button, int(down)))
        self._send(self.pointer, 4)

    def notch(self, n, axis=0):
        for _ in range(abs(n)):
            step = 1 if n > 0 else -1
            self._send(self.pointer, 5, struct.pack("=I", 0))
            self._send(self.pointer, 7, struct.pack("=IIii", self._ms(), axis, 15 * step * 256, step))
            self._send(self.pointer, 4)
            time.sleep(0.03)

    def swipe(self, dx, dy, steps=20):
        for _ in range(steps):
            for axis, way in ((1, dx), (0, dy)):
                if way:
                    self._send(self.pointer, 5, struct.pack("=I", 1))
                    self._send(self.pointer, 3, struct.pack(
                        "=IIi", self._ms(), axis, round(way / steps * 256)))
            self._send(self.pointer, 4)
            time.sleep(0.01)


# ----------------------------------------------------------------- Screen ----


def _with_parent():
    """A child ends when this script ends, however it ends."""
    ctypes.CDLL(None).prctl(1, signal.SIGKILL)  # PR_SET_PDEATHSIG


def newest_app():
    built = [p for p in (ROOT / "target/release/barchasb-app", ROOT / "target/debug/barchasb-app") if p.exists()]
    if not built:
        raise SystemExit("no program in target/: build it first, or give --app")
    return max(built, key=lambda p: p.stat().st_mtime)


class Screen:
    """A hidden screen with one window, and nothing of the user's session."""

    def __init__(self, size=(1280, 800), scale=1.0, layout="us,ir", env=None, seed=None, record=False):
        self.size, self.scale = tuple(size), float(scale)
        self._refuse(env)
        shm = Path("/dev/shm")
        self.dir = Path(tempfile.mkdtemp(prefix="barchasb-real-", dir=shm if shm.is_dir() else None))
        self.keep = False
        self.processes = []
        self.app = None
        self.sway = None
        atexit.register(self.close)
        run = self.dir / "run"
        run.mkdir(mode=0o700)
        for name in ("config", "data", "cache", "home"):
            (self.dir / name).mkdir()
        if seed:
            for name in ("config", "data", "cache"):
                if (Path(seed) / name).is_dir():
                    shutil.copytree(Path(seed) / name, self.dir / name, dirs_exist_ok=True)

        if not all(os.access(FAKE_LP / name, os.X_OK) for name in ("lp", "lpstat")):
            raise Unsafe(f"the fake lp is not in {FAKE_LP}")
        keep = ["XDG_DATA_DIRS", "XDG_CONFIG_DIRS", "FONTCONFIG_FILE", "FONTCONFIG_PATH", "LD_LIBRARY_PATH",
                "GDK_PIXBUF_MODULE_FILE", "GIO_EXTRA_MODULES", "XCURSOR_PATH"]
        self.env = {k: os.environ[k] for k in keep if k in os.environ} | {
            "PATH": f"{FAKE_LP}:{os.environ['PATH']}",
            "CUPS_SERVER": "127.0.0.1:1",
            "FAKE_LP_DIR": str(self.dir),
            "FAKE_LP_CAT": shutil.which("cat"),
            "FAKE_LPSTAT_PRINTERS": "Test_printer",
            "BARCHASB_LATEST": "",  # nothing asks GitHub
            "LANG": "C.UTF-8",
            "HOME": str(self.dir / "home"),
            "XDG_RUNTIME_DIR": str(run),
            "XDG_CONFIG_HOME": str(self.dir / "config"),
            "XDG_DATA_HOME": str(self.dir / "data"),
            "XDG_CACHE_HOME": str(self.dir / "cache"),
            "DBUS_SESSION_BUS_ADDRESS": "disabled:",
            "NO_AT_BRIDGE": "1",
            "GTK_USE_PORTAL": "0",
            "GSETTINGS_BACKEND": "memory",
            "GDK_DEBUG": "no-portals",
            "GDK_BACKEND": "wayland",
            "XCURSOR_THEME": "Adwaita",  # the same pointer in the films on every computer
        } | (env or {})

        mode = "x".join(str(round(v * self.scale)) for v in self.size)
        (self.dir / "sway.conf").write_text(
            "xwayland disable\ndefault_border none\ndefault_floating_border none\nfocus_follows_mouse no\n"
            f"output HEADLESS-1 mode --custom {mode}@{240 if record else 120}Hz\noutput HEADLESS-1 scale {self.scale:g}\n"
            "output HEADLESS-1 bg #777777 solid_color\n")
        screen = {"WLR_BACKENDS": "headless", "WLR_LIBINPUT_NO_DEVICES": "1", "WLR_RENDERER": "pixman"}
        if os.access(GPU, os.R_OK | os.W_OK):
            screen |= {"WLR_RENDERER": "gles2", "WLR_RENDER_DRM_DEVICE": GPU}
        if record:
            screen["WAYLAND_DEBUG"] = "server"  # every picture of the app, for counting them
        for name in ("sway", "grim", "xkbcli"):
            if not shutil.which(name):
                raise SystemExit(f"{name} is not in PATH: run inside `nix develop`")
        self.log_wayland = open(self.dir / "wayland.log", "w")
        self.sway = self._spawn(["sway", "-c", str(self.dir / "sway.conf")], self.env | screen, self.log_wayland)
        end = time.time() + 15
        while not (sockets := [p for p in run.glob("wayland-*") if p.suffix != ".lock"]):
            if time.time() > end or self.sway.poll() is not None:
                raise SystemExit("sway did not start:\n" + (self.dir / "wayland.log").read_text()[-2000:])
            time.sleep(0.02)
        self.env["WAYLAND_DISPLAY"] = sockets[0].name
        self.hand = Hand(sockets[0], layout, self.size)

    @staticmethod
    def _refuse(env):
        if wrong := PROTECTED & set(env or {}):
            raise Unsafe(f"{', '.join(sorted(wrong))} cannot be changed")

    def _spawn(self, command, env, out, cwd=None):
        process = subprocess.Popen(command, env=env, stdout=out, stderr=out, cwd=cwd,
                                   start_new_session=True, preexec_fn=_with_parent)
        self.processes.append(process)
        return process

    def check_safe(self, pid):
        """Reads the environment of the running program: it must not be able to print."""
        raw = Path(f"/proc/{pid}/environ").read_bytes().split(b"\0")
        env = dict(item.decode(errors="replace").split("=", 1) for item in raw if b"=" in item)
        path = env.get("PATH", "")
        own = str(self.dir) + "/"
        wrong = []
        if path.split(":")[0] != str(FAKE_LP):
            wrong.append("the fake lp is not first in PATH")
        for name in ("lp", "lpstat"):
            if shutil.which(name, path=path) != str(FAKE_LP / name):
                wrong.append(f"`{name}` is not the fake one")
        if env.get("CUPS_SERVER") != "127.0.0.1:1":
            wrong.append("CUPS_SERVER is not 127.0.0.1:1")
        for name in ("FAKE_LP_DIR", "HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR"):
            if not (env.get(name, "") + "/").startswith(own):
                wrong.append(f"{name} is not in the temporary folder")
        if "DISPLAY" in env or env.get("WAYLAND_DISPLAY") != self.env["WAYLAND_DISPLAY"]:
            wrong.append("it is not on the hidden screen")
        if wrong:
            raise Unsafe("; ".join(wrong))

    def start(self, app=None, args=(), env=None, cwd=None, wait=True):
        app = str(app or newest_app())
        self._refuse(env)
        self.out = open(self.dir / "app.log", "a")
        self.started = time.time()
        self.app = self._spawn([app, *map(str, args)], self.env | (env or {}), self.out, cwd)
        try:
            self.check_safe(self.app.pid)
        except (Unsafe, OSError) as error:
            self.app.kill()
            self.app.wait()
            raise Unsafe(f"{app} was stopped: {error}") from None
        if wait:
            self.wait_window()
        return self

    def alive(self):
        return self.app is not None and self.app.poll() is None

    def log(self):
        path = self.dir / "app.log"
        return path.read_text(errors="replace") if path.exists() else ""

    # Looking.

    def grab(self, factor=0.5):
        """The screen now, as an image of `factor` pixels for one point."""
        path = self.dir / "grab.ppm"
        subprocess.run(["grim", "-t", "ppm", "-s", f"{factor:g}", str(path)], env=self.env, check=True,
                       preexec_fn=_with_parent)
        with Image.open(path) as image:
            return image.convert("RGB")

    def shot(self, path, logical=False):
        path = Path(path).resolve()
        path.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["grim", *(["-s", "1"] if logical else []), str(path)], env=self.env, check=True,
                       preexec_fn=_with_parent)
        return path

    def wait_window(self, seconds=25):
        """Until the window is there and rests."""
        end = time.time() + seconds
        blank = Image.new("RGB", (round(self.size[0] * 0.25), round(self.size[1] * 0.25)), BACKGROUND)
        while True:
            if not self.alive():
                raise RuntimeError(f"the app ended ({self.app.returncode}):\n{self.log()[-3000:]}")
            now = self.grab(0.25)
            if now.size != blank.size or difference(now, blank) > 3:
                break
            if time.time() > end:
                raise RuntimeError(f"no window came:\n{self.log()[-3000:]}")
            time.sleep(0.05)
        self.check_safe(self.app.pid)
        # The label of a file comes a moment after the window: the app must have
        # nothing left to do, too.
        while time.time() < end:
            before = self.cpu()
            self.settle(quiet=0.6)
            start = time.time()
            time.sleep(0.4)
            if self.cpu() - before < 0.05 * (time.time() - start + 0.6):
                break

    def settle(self, quiet=0.4, seconds=15):
        """Until nothing on the screen moves any more. A caret that blinks is nothing."""
        end = time.time() + seconds
        last, since = self.grab(), time.time()
        while time.time() < end:
            time.sleep(0.08)
            now = self.grab()
            if difference(now, last) > 0.05:
                last, since = now, time.time()
            elif time.time() - since >= quiet:
                return True
        return False

    # Using.

    def move(self, x, y):
        self.hand.move(x, y)
        time.sleep(0.02)

    def down(self, x, y):
        self.move(x, y)
        time.sleep(0.03)
        self.hand.button(True)
        time.sleep(0.05)

    def up(self):
        self.hand.button(False)
        time.sleep(0.05)

    def click(self, x, y):
        self.down(x, y)
        self.up()

    def dblclick(self, x, y):
        self.click(x, y)
        self.click(x, y)

    def glide(self, x, y, seconds=0.25):
        """Moves in small steps from where the pointer is."""
        a, b = self.hand.x, self.hand.y
        steps = max(1, int(seconds * 60))
        for i in range(1, steps + 1):
            self.hand.move(a + (x - a) * i / steps, b + (y - b) * i / steps)
            time.sleep(seconds / steps)

    def drag(self, start, to, seconds=0.25):
        self.down(*start)
        self.glide(*to, seconds)
        time.sleep(0.05)
        self.up()

    def key(self, chord):
        self.hand.key(chord)

    def type(self, text):
        self.hand.type(text)

    def wheel(self, x, y, notches):
        # A wheel has no place of its own: the program goes by where the pointer was last moved to, and a
        # jump into a menu that came up is no move for it. A mouse travels there.
        self.glide(x, y, 0.15)
        self.hand.notch(notches)
        self.hand.roundtrip()

    def swipe(self, x, y, dx, dy):
        self.glide(x, y, 0.15)
        self.hand.swipe(dx, dy)
        self.hand.roundtrip()

    def sway_do(self, *command):
        socket_path = next(Path(self.env["XDG_RUNTIME_DIR"]).glob("sway-ipc.*.sock"))
        subprocess.run(["swaymsg", "-s", str(socket_path), *command], env=self.env, check=True,
                       stdout=subprocess.DEVNULL, preexec_fn=_with_parent)
        time.sleep(0.3)

    def close_window(self):
        """As the close button of the window does it."""
        self.sway_do("kill")

    def printed(self):
        """What the last print sent to the fake `lp`, or None."""
        path = self.dir / "stdin"
        return path.read_bytes() if path.exists() else None

    def tree(self):
        parents = {}
        for p in os.listdir("/proc"):
            if p.isdigit():
                try:
                    text = open(f"/proc/{p}/stat").read()
                    parents[int(p)] = int(text[text.rindex(")") + 2:].split()[1])
                except OSError:
                    pass
        found = {self.app.pid}
        while more := {p for p, q in parents.items() if q in found and p not in found}:
            found |= more
        return found

    def cpu(self):
        """Seconds of processor time that the app and its programs have used."""
        total = 0
        for p in self.tree():
            try:
                text = open(f"/proc/{p}/stat").read()
                fields = text[text.rindex(")") + 2:].split()
                total += int(fields[11]) + int(fields[12])
            except OSError:
                pass
        return total / os.sysconf("SC_CLK_TCK")

    def memory(self):
        """MB that the app and its programs use."""
        total = 0
        for p in self.tree():
            try:
                total += int(re.search(r"^Pss:\s+(\d+)", open(f"/proc/{p}/smaps_rollup").read(), re.M).group(1))
            except (OSError, AttributeError):
                pass
        return total / 1024

    def stop_app(self):
        if self.app:
            _stop(self.app)
            self.app = None

    def close(self):
        for process in reversed(self.processes):
            _stop(process)
        self.processes = []
        if self.dir.exists() and not self.keep:
            shutil.rmtree(self.dir, ignore_errors=True)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()


def _stop(process):
    """Ends a program that this script started, with its own children."""
    if process.poll() is None:
        try:
            os.killpg(process.pid, signal.SIGTERM)
        except OSError:
            pass
        try:
            process.wait(2)
        except subprocess.TimeoutExpired:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except OSError:
                pass
            process.wait()


def difference(a, b):
    """How different two pictures of one size are: the mean of the channels, 0 to 255."""
    if a.size != b.size:
        return 255.0
    return sum(ImageStat.Stat(ImageChops.difference(a, b)).mean) / 3


# ------------------------------------------------------------------- shot ----


def point(text):
    x, y = text.split(",")
    return float(x), float(y)


def run_step(screen, step, logical):
    name, _, rest = step.partition(":")
    if name in ("click", "dblclick", "down", "move"):
        getattr(screen, name)(*point(rest))
    elif name == "up":
        screen.up()
    elif name == "drag":
        a, b = rest.split(":")
        screen.drag(point(a), point(b))
    elif name == "glide":
        screen.glide(*point(rest))
    elif name == "key":
        screen.key(rest)
    elif name in ("hold", "release"):
        getattr(screen.hand, name)(rest)
    elif name == "layout":
        screen.hand.set_group(rest)
    elif name == "type":
        screen.type(rest.replace("\\n", "\n").replace("\\t", "\t"))
    elif name == "wheel":
        at, notches = rest.split(":")
        screen.wheel(*point(at), int(notches))
    elif name == "swipe":
        at, way = rest.split(":")
        screen.swipe(*point(at), *point(way))
    elif name == "wait":
        time.sleep(float(rest))
        return
    elif name == "shot":
        print(screen.shot(rest, logical))
        return
    elif name == "lp":
        data = screen.printed()
        if data is None:
            print("lp: nothing was sent to the printer")
        else:
            Path(rest).write_bytes(data)
            print(f"lp: {len(data)} bytes in {rest}")
        return
    else:
        raise SystemExit(f"unknown step: {step}")
    screen.hand.roundtrip()
    if name not in ("down", "move", "hold", "glide"):
        screen.settle(quiet=0.2, seconds=3)


def shot(argv):
    parser = argparse.ArgumentParser(prog="real_window.py shot", description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out")
    parser.add_argument("steps", nargs="*")
    parser.add_argument("--file")
    parser.add_argument("--app")
    parser.add_argument("--size", default="1280x800")
    parser.add_argument("--scale", type=float, default=1.0)
    parser.add_argument("--logical", action="store_true")
    parser.add_argument("--layout", default="us,ir")
    parser.add_argument("--env", action="append", default=[])
    parser.add_argument("--seed")
    parser.add_argument("--keep", action="store_true")
    parser.add_argument("--log", action="store_true")
    options = parser.parse_intermixed_args(argv)
    env = dict(item.split("=", 1) for item in options.env)
    size = tuple(int(v) for v in options.size.split("x"))
    app = options.app or newest_app()
    with Screen(size, options.scale, options.layout, env=env, seed=options.seed) as screen:
        screen.keep = options.keep
        screen.start(app, [options.file] if options.file else [])
        print(f"{app} is running and cannot print")
        try:
            for step in options.steps:
                run_step(screen, step, options.logical)
                if not screen.alive():
                    print(f"the app ended at step {step!r}, status {screen.app.returncode}")
                    break
            if screen.alive():
                screen.settle()
            print(screen.shot(options.out, options.logical))
        finally:
            log = screen.log()
            if log.strip() and (options.log or not screen.alive() or re.search(r"panic|CRITICAL|WARNING|error", log)):
                print("---- the app wrote ----\n" + log[-4000:])
            if options.keep:
                print(f"kept: {screen.dir}")

# ------------------------------------------------------------------ check ----
# The numbers are fixed: reports name the checks by them. Positions are logical
# points of a window of 1280x800.

# A line of the log that says the app failed. The file window of GTK 4 has a
# message of its own, which is not ours.
APP_FAILED = r"panicked|CRITICAL(?!.*gtk_tree_store)|GLib-GIO-ERROR"
TOOLBAR_Y = 23
NEW, OPEN, SAVE = 24, 60, 114
# From the right edge of the window.
PERSIAN, THEME, LIST, PRINT = 217, 168, 115, 44
CANVAS = (100, 50, 990, 800)  # where the label is, with nothing else open

SQUARE = {"type": "rectangle", "x_mm": 10, "y_mm": 10, "width_mm": 20, "height_mm": 20,
          "filled": True, "line_mm": 0.5}
FRAME = {"type": "rectangle", "x_mm": 60, "y_mm": 30, "width_mm": 20, "height_mm": 20, "line_mm": 0.5}
HELLO = {"type": "text", "x_mm": 40, "y_mm": 5, "width_mm": 40, "height_mm": 10, "text": "Hello", "size_pt": 14}


def label_of(*objects, **more):
    return {"width_mm": 100, "height_mm": 60, "gap_mm": 2, "objects": list(objects)} | more


class Check:
    """One check: its results, its pictures, and temporary files."""

    def __init__(self, number, options):
        self.number, self.options = number, options
        self.folder = Path(options.out) / f"r{number}"
        self.folder.mkdir(parents=True, exist_ok=True)
        self.results = []
        self.screens = []

    def passed(self, what, ok, detail=""):
        self.results.append(("PASS" if ok else "FAIL", what, str(detail)))

    def look(self, what, path):
        self.results.append(("LOOK", what, str(path)))

    def note(self, what, detail):
        self.results.append(("NOTE", what, str(detail)))

    def skip(self, what, why):
        self.results.append(("SKIP", what, why))

    def data(self, name, content):
        path = self.folder / "data" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(content, (dict, list)):
            content = json.dumps(content, ensure_ascii=False)
        if isinstance(content, str):
            content = content.encode()
        path.write_bytes(content)
        return path

    def open(self, app=None, file=None, size=(1280, 800), scale=1.0, wait=True, **screen):
        opened = Screen(size, scale, **screen)
        self.screens.append(opened)
        # What the app saves under a bare name lands among the files of the check.
        app = Path(app or self.options.app).resolve()
        opened.start(app, [file] if file else [], wait=wait, cwd=file.parent if file else self.folder)
        return opened

    def finish(self):
        for screen in self.screens:
            if screen.app and re.search(APP_FAILED, screen.log()):
                self.passed("no panic or critical message in the log", False, screen.log()[-600:])
            screen.close()

def dark_square(screen):
    """The biggest solid black square in the canvas, in points: left, top, right, bottom."""
    image = screen.grab(2)
    left, top, right, bottom = (v * 2 for v in (CANVAS[0], CANVAS[1], min(CANVAS[2], screen.size[0]),
                                                min(CANVAS[3], screen.size[1])))
    pixels = image.load()
    runs = {}
    for y in range(top, bottom):
        x = left
        while x < right:
            if sum(pixels[x, y]) < 60:
                start = x
                while x < right and sum(pixels[x, y]) < 60:
                    x += 1
                if x - start >= 120 and x - start > runs.get(y, (0, 0))[1] - runs.get(y, (0, 0))[0]:
                    runs[y] = (start, x)
            x += 1
    if not runs:
        raise RuntimeError("no black square on the screen")
    start, end = statistics.median_low(r[0] for r in runs.values()), statistics.median_low(r[1] for r in runs.values())
    inside = [y for y, run in runs.items() if run == (start, end)]
    # Up and down a quarter in from the left: between the handles of a selection.
    column, first, last = start + (end - start) // 4, statistics.median_low(inside), statistics.median_low(inside)
    black = lambda y: sum(pixels[column, y]) < 60
    while black(first - 1):
        first -= 1
    while black(last + 1):
        last += 1
    return start / 2, first / 2, end / 2, (last + 1) / 2


class Places:
    """Where the millimetres of a label with `SQUARE` on it are on the screen, on
    the light theme. The white paper is as wide as the label."""

    def __init__(self, screen):
        left, top, right, bottom = dark_square(screen)
        image = screen.grab(2)
        row = int((top + (bottom - top) * 0.3) * 2)
        white = lambda x: sum(image.getpixel((x, row))) >= 750
        first, last = int(left * 2) - 3, int(right * 2) + 3
        while white(first - 1):
            first -= 1
        while white(last + 1):
            last += 1
        self.scale = (last + 1 - first) / 2 / 100
        self.x = first / 2
        self.y = top - SQUARE["y_mm"] * self.scale

    def __call__(self, x_mm, y_mm):
        return self.x + x_mm * self.scale, self.y + y_mm * self.scale


def saved(screen, path, seconds=4):
    """Presses Ctrl+S and gives the label as it is in the file."""
    before = path.stat().st_mtime_ns
    screen.key("ctrl+s")
    end = time.time() + seconds
    while path.stat().st_mtime_ns == before and time.time() < end:
        time.sleep(0.05)
    time.sleep(0.15)
    return json.loads(path.read_text())


def mirrored(screen, x, persian=False):
    """A place in the right part of the toolbar, which lies left in Persian."""
    return (x if persian else screen.size[0] - x), TOOLBAR_Y


LIST_CSV = ("name,price,barcode,weight,copies\n"
            "Saffron,1250000,2000000000015,4.6,2\n"
            "Pistachio,780000,2000000000022,500,1\n"
            "Tea,320000,2000000000039,450,3\n")


def list_label(check, folder, rows=LIST_CSV, name="withlist.json"):
    check.data(f"{folder}/list.csv", rows)
    return check.data(f"{folder}/{name}", label_of(
        SQUARE, FRAME, HELLO | {"text": "{name} {price}", "width_mm": 50},
        {"type": "ean13", "x_mm": 10, "y_mm": 35, "width_mm": 40, "height_mm": 20, "data": "{barcode}"},
        list={"file": "list.csv"}))


def r6(check):
    def fresh(name):
        path = check.data(f"{name}.json", label_of(SQUARE, FRAME))
        screen = check.open(file=path)
        return screen, path, Places(screen)

    def x_of(label):
        return round(label["objects"][0]["x_mm"], 3), round(label["objects"][0]["y_mm"], 3)

    # The left edge of the frame is a line at 60 mm: the square's right edge ends
    # 2 points before it, then 2 points in front of the lock.
    def near(places):
        start = places(20, 20)
        return start, (places(49.75, 20)[0], start[1])

    screen, path, places = fresh("snap")
    start, to = near(places)
    screen.down(*start)
    screen.glide(*to, 0.4)
    screen.settle(quiet=0.3, seconds=3)
    shot = screen.shot(check.folder / "guides.png", logical=True)
    pink = sum(1 for r, g, b in Image.open(shot).convert("RGB").crop(CANVAS).get_flattened_data()
               if r > 190 and g < 120 and 90 < b < 210)
    screen.up()
    screen.settle()
    check.passed("a guide shows during the drag", pink > 100, f"{pink} pixels of the guide colour")
    check.look("guides", shot)
    got = x_of(saved(screen, path))
    check.passed("it lands on the line", got == (40.0, 10.0), got)
    screen.close()

    screen, path, places = fresh("alt")
    start, to = near(places)
    screen.down(*start)
    screen.hand.hold("alt")
    screen.glide(*to, 0.4)
    screen.up()
    screen.hand.release("alt")
    screen.settle()
    got = x_of(saved(screen, path))
    check.passed("with Alt it does not snap", got[0] in (39.7, 39.8) and got[1] == 10.0, got)
    screen.close()

    screen, path, places = fresh("escape")
    start = places(20, 20)
    screen.down(*start)
    screen.glide(*places(35, 40), 0.3)
    screen.key("Escape")
    screen.up()
    screen.settle()
    where = dark_square(screen)
    back = abs(where[0] - places(10, 10)[0]) < 1.5 and abs(where[1] - places(10, 10)[1]) < 1.5
    check.passed("Escape during a drag puts it back", back, where)
    check.passed("and there is nothing to save", path.read_text() == json.dumps(label_of(SQUARE, FRAME))
                 and (screen.key("ctrl+z"), screen.settle(), abs(dark_square(screen)[0] - where[0]) < 1.5)[2])


def r7(check):
    path = check.data("zoom.json", label_of(SQUARE, FRAME))
    screen = check.open(file=path)
    fitted = dark_square(screen)
    # A label that fits stays in the middle: first make it bigger than the window.
    screen.move(fitted[0], fitted[1])
    screen.hand.hold("ctrl")
    screen.wheel(fitted[0], fitted[1], -3)
    screen.hand.release("ctrl")
    screen.settle()
    before = dark_square(screen)
    x, y = before[0], before[1]
    screen.move(x, y)
    screen.hand.hold("ctrl")
    screen.wheel(x, y, -1)
    screen.hand.release("ctrl")
    screen.settle()
    after = dark_square(screen)
    grown = (after[2] - after[0]) / (before[2] - before[0])
    check.passed("ctrl+wheel zooms in", grown > 1.15 and (before[2] - before[0]) > 1.6 * (fitted[2] - fitted[0]), f"{grown:.2f} times")
    check.passed("the point under the pointer stays", abs(after[0] - x) <= 3 and abs(after[1] - y) <= 3,
                 f"was {x:.1f},{y:.1f}, is {after[0]:.1f},{after[1]:.1f}")
    for _ in range(3):
        screen.wheel(500, 400, 10)
    screen.settle()
    check.look("zoomed, wheel to the end", screen.shot(check.folder / "bottom.png", logical=True))
    screen.hand.hold("shift")
    for _ in range(3):
        screen.wheel(500, 400, 10)
    screen.hand.release("shift")
    screen.settle()
    check.look("zoomed, Shift+wheel to the end", screen.shot(check.folder / "right.png", logical=True))
    # The scroll bars, dragged back to the start.
    screen.drag((985, 790), (985, 40), 0.3)
    screen.settle()
    check.look("after the upright scroll bar was dragged up", screen.shot(check.folder / "bar.png", logical=True))
    screen.drag((900, 795), (90, 795), 0.3)
    screen.settle()
    check.look("after the flat scroll bar was dragged left", screen.shot(check.folder / "bar2.png", logical=True))


def r8(check):
    def frames(screen, name, start, seconds=0.5):
        """Pictures as fast as they come while a movement runs, four in one."""
        start(screen)
        pictures, at, began = [], [], time.time()
        while time.time() - began < seconds:
            at.append(round((time.time() - began) * 1000))
            pictures.append(screen.grab(1))
        chosen = [pictures[min(range(len(at)), key=lambda i: abs(at[i] - wanted))]
                  for wanted in (40, 100, 170, 450)]
        out = Image.new("RGB", (chosen[0].width * 2 + 8, chosen[0].height * 2 + 8), (255, 0, 0))
        for i, picture in enumerate(chosen):
            out.paste(picture, ((i % 2) * (picture.width + 8), (i // 2) * (picture.height + 8)))
        path = check.folder / f"{name}.png"
        out.save(path)
        check.look(f"{name} (pictures at 40, 100, 170 and 450 ms)", path)
        screen.settle()
        return pictures

    path = list_label(check, "move")
    screen = check.open(file=path)
    frames(screen, "turn", lambda s: s.click(1136, 247))
    screen.key("ctrl+z")
    screen.settle()
    frames(screen, "row", lambda s: s.key("Page_Down"))

    def size(s):
        s.click(1070, 137)
        s.key("ctrl+a")
        s.type("60")
        s.settle()
        s.key("Return")
    frames(screen, "size", size)
    screen.key("ctrl+z")
    screen.settle()
    risen = frames(screen, "list", lambda s: s.click(*mirrored(s, LIST)))

    def strip(picture):
        """The rows of bare canvas between the yellow tape and the list under it."""
        grey = lambda p: all(230 <= v <= 241 for v in p)
        yellow = lambda p: p[0] - p[2] > 30
        # Just inside the left edge of the tape.
        x = next(x for x in range(90, picture.width) if yellow(picture.getpixel((x, 100)))) + 6
        column = [picture.getpixel((x, y)) for y in range(60, picture.height)]
        end = max((y for y, p in enumerate(column) if yellow(p)), default=0)
        return next((n for n, p in enumerate(column[end + 1:]) if not grey(p)), 0)

    check.passed("the list rises without a bare strip under the label", max(map(strip, risen)) <= 4,
                 f"the most: {max(map(strip, risen))} points, in {len(risen)} pictures")


def layout_keys(check, app, name):
    path = check.data(f"{name}.json", label_of(SQUARE, FRAME, HELLO))
    screen = check.open(app, path, layout="us,ir")
    places = Places(screen)
    got = {}
    screen.hand.set_group("ir")
    screen.click(*places(20, 20))
    screen.key("Right")
    got["arrow"] = saved(screen, path)["objects"][0]["x_mm"]
    screen.key("ctrl+z")
    got["ctrl+z"] = saved(screen, path)["objects"][0]["x_mm"]
    screen.key("ctrl+d")
    got["ctrl+d"] = len(saved(screen, path)["objects"])
    screen.key("ctrl+z")
    screen.settle()
    screen.click(*places(20, 20))
    screen.key("ctrl+bracketright")
    got["ctrl+]"] = [o["type"] + str(o.get("filled", "")) for o in saved(screen, path)["objects"]]
    screen.click(*places(45, 10))
    screen.settle()
    screen.click(1136, 271)
    screen.key("ctrl+a")
    screen.type("زعفران ۱۰۰ گرم")
    got["typed"] = saved(screen, path)["objects"]
    screen.settle()
    screen.click(1136, 271)
    screen.key("End")
    for _ in range(3):
        screen.key("Left")
    screen.type("x")
    screen.key("Right")
    screen.key("Right")
    screen.type("y")
    got["cursor"] = saved(screen, path)["objects"]
    check.look(f"{name}: the text with x and y typed after cursor keys",
               screen.shot(check.folder / f"{name}-cursor.png", logical=True))
    for key in ("typed", "cursor"):
        got[key] = next(o["text"] for o in got[key] if o["type"] == "text")
    screen.close()
    return got


def r9(check):
    new = layout_keys(check, check.options.app, "new")
    check.passed("Right moves by 0.5 mm", new["arrow"] == 10.5, new["arrow"])
    check.passed("Ctrl+Z undoes with a Persian layout", new["ctrl+z"] == 10, new["ctrl+z"])
    check.passed("Ctrl+D duplicates", new["ctrl+d"] == 4, new["ctrl+d"])
    check.passed("Ctrl+] brings to the front", new["ctrl+]"][-1] == "rectangleTrue", new["ctrl+]"])
    check.passed("the typed text is right", new["typed"] == "زعفران ۱۰۰ گرم", new["typed"])
    check.note("cursor", repr(new["cursor"]))


def r10(check):
    path = check.data("close.json", label_of(SQUARE, FRAME))
    original = path.read_text()
    screen = check.open(file=path)
    screen.click(*Places(screen)(20, 20))
    screen.key("Right")
    screen.settle()
    screen.close_window()
    screen.settle()
    check.passed("closing with changes does not close at once", screen.alive())
    check.look("the question", screen.shot(check.folder / "question.png", logical=True))
    screen.click(727, 437)  # Cancel
    screen.settle()
    time.sleep(0.5)
    check.passed("after Cancel it stays", screen.alive())
    screen.close_window()
    screen.settle()
    screen.click(504, 437)  # Don't save
    end = time.time() + 5
    while screen.alive() and time.time() < end:
        time.sleep(0.1)
    check.passed("after Don't save it closes", not screen.alive(), screen.log()[-400:])
    check.passed("and the file is as it was", path.read_text() == original)


def barchasb_file(label):
    bytes_ = io.BytesIO()
    with zipfile.ZipFile(bytes_, "w") as out:
        out.writestr("mimetype", "application/x-barchasb")
        out.writestr("barchasb.json", '{"version":1}')
        out.writestr("label.json", json.dumps(label, ensure_ascii=False))
    return bytes_.getvalue()


def r11(check):
    # A short way there: the file window of GTK 4 reads every folder of a path
    # that is typed, and a /tmp with many files keeps it busy for long.
    shm = Path("/dev/shm")
    with tempfile.TemporaryDirectory(prefix="barchasb-r11-", dir=shm if shm.is_dir() else None) as own:
        open_and_save(check, Path(own))


def open_and_save(check, own):
    path = own / "a b" / "برچسب.barchasb"
    path.parent.mkdir()
    path.write_bytes(barchasb_file(label_of(SQUARE, FRAME)))
    screen = check.open(file=path)
    check.look("started with a path with a space and Persian letters",
               screen.shot(check.folder / "started.png", logical=True))
    places = Places(screen)
    check.passed("it opens", abs(places.scale - 7.75) < 0.5, f"{places.scale:.2f} points for 1 mm")

    def x_of(file):
        with zipfile.ZipFile(file) as inside:
            return json.loads(inside.read("label.json"))["objects"][0]["x_mm"]

    screen.click(*places(20, 20))
    screen.key("Right")
    screen.key("ctrl+shift+s")
    time.sleep(1.5)
    check.look("the file window to save", screen.shot(check.folder / "save-window.png", logical=True))
    other = path.with_name("دوم.barchasb")
    # The window shows the folder of the label: a name is enough.
    screen.key("ctrl+a")
    screen.type(other.name + "\n")
    time.sleep(1.5)
    screen.settle()
    check.passed("save as writes the file", other.exists() and x_of(other) == 10.5,
                 "written" if other.exists() else "no file")
    check.passed("and leaves the first one", x_of(path) == 10)
    screen.key("ctrl+o")
    time.sleep(1.5)
    check.look("the file window to open", screen.shot(check.folder / "open-window.png", logical=True))
    screen.type(str(path))
    time.sleep(0.5)
    screen.key("Return")
    time.sleep(1.5)
    screen.settle()
    where = dark_square(screen)
    check.passed("open shows the other file", abs(where[0] - places(10, 10)[0]) < 1.5, where)
    check.look("opened again", screen.shot(check.folder / "opened.png", logical=True))


def r12(check):
    path = list_label(check, "scales")
    for scale in (1.0, 1.25, 2.0):
        screen = check.open(file=path, scale=scale)
        screen.click(*mirrored(screen, LIST))
        screen.settle()
        check.look(f"scale {scale:g}", screen.shot(check.folder / f"scale-{scale:g}.png"))
        screen.close()


def busy():
    """CPU seconds that the whole computer has used."""
    f = [int(x) for x in open("/proc/stat").readline().split()[1:]]
    return (sum(f[:3]) + sum(f[5:8])) / os.sysconf("SC_CLK_TCK")


def frames_of(screen):
    """The time of every new picture of each surface, in ms of the compositor's clock."""
    got, attached = {}, {}
    for line in open(screen.dir / "wayland.log", errors="replace"):
        m = re.match(r"\[\s*([\d.]+)\].*?wl_surface[@#](\d+)\.(attach|commit)\((\w*)", line)
        if not m:
            continue
        client = re.search(r"\{(client[^}]*)\}|client (\S+)", line)
        key = (client.group(0) if client else "", m.group(2))
        if m.group(3) == "attach":
            attached[key] = m.group(4) != "nil"
        elif attached.pop(key, False):
            got.setdefault(key, []).append(float(m.group(1)))
    return got


def wire_now():
    return (int(time.time() * 1e6) & 0xFFFFFFFF) / 1000


def at_rate(seconds, hz, step):
    start = time.perf_counter()
    i = 0
    while (t := time.perf_counter() - start) < seconds:
        step(t)
        i += 1
        rest = start + i / hz - time.perf_counter()
        if rest > 0:
            time.sleep(rest)


def power():
    """What the computer says about its power: speed depends on it."""
    said = []
    for path in [*sorted(Path("/sys/class/power_supply").glob("*/status")), Path("/sys/firmware/acpi/platform_profile")]:
        try:
            said.append(f"{path.parent.name if path.name == 'status' else path.name} {path.read_text().strip()}")
        except OSError:
            pass
    return ", ".join(said)


def measure(check, which, app):
    """Start, memory and pictures each second of one program with the label of the
    measurements, `BARCHASB_BENCH`. None if there is no such label."""
    bench = Path(os.environ.get("BARCHASB_BENCH", ""))
    if not bench.is_file():
        check.skip("speed", "needs BARCHASB_BENCH, the label of the measurements")
        return None

    def started(seed=None):
        screen = Screen((2048, 1280), 1.25, record=True, seed=seed)
        check.screens.append(screen)
        screen.start(Path(app).resolve(), [bench], wait=False,
                     cwd=check.folder)
        shots = []
        while time.time() - screen.started < 5:
            shots.append((time.time() - screen.started, screen.grab(0.25)))
        last = shots[-1][1]
        return screen, round(1000 * next(t for t, g in shots if difference(g, last) < 1.0))

    # A program keeps its compiled shaders between runs, as on a real computer: the first start
    # only fills them and is told apart from the start that counts.
    first, first_ms = started()
    warm = check.folder / f"{which}-warm"
    shutil.rmtree(warm, ignore_errors=True)
    shutil.copytree(first.dir / "cache", warm / "cache", ignore_dangling_symlinks=True)
    first.close()
    load = os.getloadavg()[0]
    screen, start_ms = started(warm)
    screen.click(1932, 22)  # the list
    time.sleep(1)
    quiet, end = 0, time.time() + 60
    while quiet < 3 and time.time() < end:
        c = screen.cpu()
        time.sleep(0.5)
        quiet = quiet + 1 if screen.cpu() - c < 0.03 else 0
    screen.shot(check.folder / f"{which}-before.png", logical=True)
    phases = {}
    result = {"first_start_ms": first_ms, "start_ms": start_ms, "load": load, "power": power(),
              "mem_mb": round(screen.memory())}

    def phase(what, step):
        c, a, all_ = screen.cpu(), wire_now(), busy()
        at_rate(3, 240, step)
        b = wire_now()
        phases[what] = (a, b)
        cpu = round(100 * (screen.cpu() - c) / 3)
        result[what] = {"cpu": cpu, "others": round(100 * (busy() - all_) / 3) - cpu}
        time.sleep(0.6)

    screen.move(605, 593)
    time.sleep(0.2)
    screen.hand.button(True)
    time.sleep(0.05)
    phase("drag", lambda t: screen.hand.move(605 + 70 * math.sin(t * 5), 523 + 70 * math.cos(t * 5)))
    screen.hand.button(False)
    time.sleep(0.6)
    screen.move(700, 1200)

    def scroll(t):
        screen.hand._send(screen.hand.pointer, 5, struct.pack("=I", 1))
        screen.hand._send(screen.hand.pointer, 3, struct.pack("=IIi", screen.hand._ms(), 0, 12 * 256))
        screen.hand._send(screen.hand.pointer, 4)
    phase("scroll", scroll)
    screen.move(900, 480)
    screen.hand.hold("ctrl")

    def zoom(t):
        way = -3 if int(t / 0.5) % 2 == 0 else 3
        screen.hand._send(screen.hand.pointer, 5, struct.pack("=I", 1))
        screen.hand._send(screen.hand.pointer, 3, struct.pack("=IIi", screen.hand._ms(), 0, way * 256))
        screen.hand._send(screen.hand.pointer, 4)
    phase("zoom", zoom)
    screen.hand.release("ctrl")
    time.sleep(0.6)
    screen.click(1980, 1064)  # the list on the whole page
    screen.settle()
    screen.shot(check.folder / f"{which}-whole.png", logical=True)
    screen.move(900, 640)
    time.sleep(0.2)
    phase("list scroll", scroll)
    result["mem_end_mb"] = round(screen.memory())
    screen.log_wayland.flush()
    frames = frames_of(screen)
    for what, (a, b) in phases.items():
        best = max(([t for t in v if a <= t <= b] for v in frames.values()), key=len, default=[])
        gaps = sorted(y - x for x, y in zip(best, best[1:])) or [0]
        result[what] |= {"fps": round(len(best) / ((b - a) / 1000), 1),
                         "gap50": round(gaps[len(gaps) // 2], 1),
                         "gap99": round(gaps[int(len(gaps) * 0.99)], 1), "worst": round(gaps[-1], 1)}
    screen.shot(check.folder / f"{which}-after.png", logical=True)
    check.note(which, json.dumps(result))
    screen.close()
    return result


def r14(check):
    """Speed and start, against fixed targets."""
    new = measure(check, "new", check.options.app)
    if not new:
        return
    check.note("state", f"{new['power']}, load {new['load']:.1f}")
    check.passed("start at most 1.5 s", new["start_ms"] <= 1500,
                 f"{new['start_ms']} ms (the first ever: {new['first_start_ms']} ms)")
    for what in ("drag", "scroll", "zoom", "list scroll"):
        check.passed(f"{what}: at least 120 pictures each second", new[what]["fps"] >= 120, new[what]["fps"])


def r15(check):
    path = check.data("often.json", label_of(SQUARE, FRAME, HELLO))
    screen = check.open(file=path)
    places = Places(screen)
    memory = []
    for i in range(200):
        screen.hand.move(*places(20, 20))
        screen.hand.button(True)
        screen.glide(*places(30, 25), 0.05)
        screen.hand.button(False)
        screen.hand.roundtrip()
        time.sleep(0.03)
        screen.key("ctrl+z")
        if i in (19, 199):
            screen.settle()
            memory.append(round(screen.memory()))
        if not screen.alive():
            break
    check.passed("200 drags and undos: no crash", screen.alive(), screen.log()[-600:])
    check.passed("memory does not keep growing", len(memory) == 2 and memory[1] - memory[0] < 40,
                 f"{memory} MB after 20 and 200")
    where = dark_square(screen)
    check.passed("and the square is where it was", abs(where[0] - places(10, 10)[0]) < 1.5, where)

    def change():
        screen.click(*places(20, 20))
        screen.key("Right")

    windows = [
        ("new", lambda: screen.key("ctrl+n")),
        ("print", lambda: screen.key("ctrl+p")),
        ("name", lambda: screen.click(1136, 295)),
        ("printed-so-far", lambda: (screen.key("ctrl+p"), screen.settle(), screen.click(736, 285))),
        ("printer-settings", lambda: (screen.key("ctrl+p"), screen.settle(), screen.click(800, 348))),
    ]
    memory = []
    for i in range(20):
        for name, open_window in windows:
            screen.key("Escape")
            screen.key("Escape")
            screen.settle(quiet=0.15, seconds=2)
            open_window()
            # The first time a window draws its pictures before it shows.
            screen.settle(quiet=1.0 if i == 0 else 0.15, seconds=4 if i == 0 else 2)
            if i == 0:
                check.look(f"the window {name}", screen.shot(check.folder / f"window-{name}.png", logical=True))
        screen.key("Escape")
        screen.key("Escape")
        screen.settle(quiet=0.15, seconds=2)
        if i in (2, 19):
            memory.append(round(screen.memory()))
    change()
    screen.key("ctrl+n")
    for _ in range(20):
        screen.key("Escape")
        screen.key("ctrl+n")
    screen.key("Escape")
    screen.settle()
    check.passed("every window 20 times: no crash", screen.alive(), screen.log()[-600:])
    check.passed("memory does not keep growing with windows", len(memory) == 2 and memory[1] - memory[0] < 40,
                 f"{memory} MB after 3 and 20 rounds")
    check.look("after all windows were closed", screen.shot(check.folder / "after.png", logical=True))
    noise = r"session bus|GL renderer|creating proxy"
    errors = [line for line in screen.log().splitlines()
              if re.search(APP_FAILED + r"|WARNING|ERROR", line) and not re.search(noise, line)]
    check.passed("no error in the log", not errors, errors[:5])


def r16(check):
    names = [f"column{i}" for i in range(1, 15)]
    rows = ",".join(names) + "\n" + (",".join(f"value of {n}" for n in names) + "\n") * 5
    for size in ((940, 600), (1280, 800)):
        check.data(f"{size[0]}/list.csv", rows)
        path = check.data(f"{size[0]}/wide.json", label_of(SQUARE, FRAME, list={"file": "list.csv"}))
        screen = check.open(file=path, size=size)
        screen.click(*mirrored(screen, LIST))
        screen.settle()
        first = screen.shot(check.folder / f"{size[0]}.png", logical=True)
        check.look(f"{size[0]}x{size[1]}: Print, the list's buttons and the settings are inside", first)
        before = screen.grab(1).crop((0, size[1] - 140, size[0], size[1]))
        screen.swipe(size[0] / 2, size[1] - 80, 600, 0)
        screen.settle()
        after = screen.grab(1).crop((0, size[1] - 140, size[0], size[1]))
        check.passed(f"{size[0]}: the table scrolls sideways", difference(before, after) > 1,
                     round(difference(before, after), 2))
        check.look(f"{size[0]}x{size[1]}: scrolled sideways", screen.shot(check.folder / f"{size[0]}-scrolled.png", logical=True))
        screen.close()


def r17_fields(check, app, name):
    grouped = label_of(SQUARE | {"group": 1}, FRAME | {"group": 1}, HELLO)
    path = check.data(f"{name}/fields.json", grouped)
    screen = check.open(app, path)
    places = Places(screen)
    got = {}
    screen.dblclick(*places(20, 20))
    screen.settle()
    check.look(f"{name}: a double click selects one object of the group, with handles",
               screen.shot(check.folder / f"{name}-group.png", logical=True))
    screen.key("Right")
    saved_one = saved(screen, path)["objects"]
    got["one of the group moves"] = (saved_one[0]["x_mm"], saved_one[1]["x_mm"])
    screen.click(*places(90, 55))
    time.sleep(0.6)
    screen.dblclick(*places(50, 10))
    screen.settle()
    screen.type("abcd")
    got["double click on a text"] = text_in(saved(screen, path))
    screen.click(1136, 271)
    screen.key("ctrl+a")
    screen.key("ctrl+c")
    screen.key("ctrl+Right")
    screen.key("End")
    screen.key("ctrl+v")
    got["copy and paste of letters"] = text_in(saved(screen, path))
    screen.click(1136, 271)
    screen.key("ctrl+a")
    screen.type("abcd")
    screen.key("Left")
    screen.key("BackSpace")
    screen.key("shift+Left")
    screen.type("x")
    got["cursor keys and Backspace"] = text_in(saved(screen, path))
    screen.click(1136, 271)
    screen.key("ctrl+a")
    screen.type("ab")
    screen.key("Left")
    screen.settle()
    screen.click(1034, 356)  # "today", under the text field of a label without a list
    screen.settle()
    got["a column button inserts at the cursor"] = text_in(saved(screen, path))
    screen.click(1136, 271)  # saving leaves the field
    screen.key("ctrl+a")
    screen.key("ctrl+x")
    got["cut of letters"] = text_in(saved(screen, path))
    screen.close()

    path = check.data(f"{name}/new.json", label_of(SQUARE))
    screen = check.open(app, path)
    screen.key("ctrl+n")
    time.sleep(0.8)
    screen.settle()
    for step in ("50", "Tab", "30", "Tab", "3", "Return"):
        if step[0].isdigit():
            screen.type(step)
        else:
            screen.key(step)
    screen.settle()
    made = path.with_name("made.json")
    screen.key("ctrl+s")
    time.sleep(1.5)
    screen.key("ctrl+a")
    screen.type(f"{made.name}\n")
    time.sleep(1.5)
    label = json.loads(made.read_text()) if made.exists() else {}
    got["Ctrl+N, 50, Tab, 30, Tab, 3, Enter"] = (label.get("width_mm"), label.get("height_mm"),
                                                label.get("gap_mm"))
    screen.close()
    return got

def text_in(label):
    return next(o["text"] for o in label["objects"] if o["type"] == "text")

def r17_pointer(check, app, name):
    """The right button, and a window that loses the focus in a drag."""
    path = check.data(f"{name}/pointer.json", label_of(SQUARE, FRAME, HELLO))
    screen = check.open(app, path)
    places = Places(screen)
    got = {}
    screen.click(*places(20, 20))
    screen.settle()
    before = screen.grab(1)
    for where in ((20, 20), (70, 30), (90, 55)):  # the chosen one, another, none
        screen.move(*places(*where))
        screen.hand.button(True, 0x111)
        time.sleep(0.05)
        screen.hand.button(False, 0x111)
        screen.settle()
    got["a press of the right button changes nothing on the screen"] = difference(before, screen.grab(1)) < 0.05
    screen.move(*places(20, 20))
    screen.hand.button(True, 0x111)
    screen.glide(*places(35, 30))
    screen.hand.button(False, 0x111)
    screen.settle()
    got["a drag with the right button moves nothing"] = difference(before, screen.grab(1)) < 0.05

    screen.down(*places(20, 20))
    screen.glide(*places(30, 25))
    screen.sway_do("workspace", "2")  # the window loses the focus and the pointer
    screen.up()
    screen.sway_do("workspace", "1")
    screen.settle()
    at = screen.grab(1)
    screen.glide(*places(60, 45))
    screen.move(*places(90, 55))
    screen.settle()
    got["focus lost in a drag: the object does not follow the pointer after it"] = (
        difference(at, screen.grab(1)) < 0.05)
    first = saved(screen, path)["objects"][0]
    screen.drag(places(first["x_mm"] + 2, first["y_mm"] + 2), places(first["x_mm"] + 2, first["y_mm"] + 12))
    screen.settle()
    second = saved(screen, path)["objects"][0]
    got["focus lost in a drag: the next drag moves it"] = abs(second["y_mm"] - first["y_mm"] - 10) < 0.6
    screen.key("ctrl+z")
    got["and undo takes that drag back"] = saved(screen, path)["objects"][0] == first
    check.note(f"{name}: where the drag ended when the focus went", json.dumps([first["x_mm"], first["y_mm"]]))
    screen.close()
    return got

def r17_slider(check, app, name):
    """The arrows move a slider that was clicked, not the object."""
    picture = base64.b64encode((ROOT / "app/icons/128x128.png").read_bytes()).decode()
    path = check.data(f"{name}/slider.json", label_of(
        {"type": "image", "x_mm": 10, "y_mm": 10, "width_mm": 30, "height_mm": 30, "data": picture}))
    screen = check.open(app, path)
    screen.click(400, 350)
    screen.settle()
    screen.click(1137, 368)  # the knob of "Lightness"
    screen.settle()
    screen.key("Right")
    screen.key("Right")
    screen.settle()
    got = saved(screen, path)["objects"][0]
    screen.close()
    return {"arrows after a click on a slider move the slider, not the object":
            (got.get("lightness", 0) > 0, got["x_mm"] == 10)}


def keys_and_focus(check, app, name):
    """What R17 finds in one program."""
    return r17_fields(check, app, name) | r17_pointer(check, app, name) | r17_slider(check, app, name)


def r17(check):
    """What a test without a screen cannot show: the double click, the keys that
    the text fields of the system do themselves, and the focus of a new window."""
    def motion(still):
        """With the animations of the system off, everything is there at once."""
        path = list_label(check, f"motion-{still}")
        seed = check.folder / f"seed-{still}"
        settings = seed / "config" / "gtk-4.0" / "settings.ini"
        settings.parent.mkdir(parents=True, exist_ok=True)
        settings.write_text(f"[Settings]\ngtk-enable-animations={'false' if still else 'true'}\n")
        screen = check.open(file=path, seed=seed)

        def moving(start):
            start()
            time.sleep(0.09)
            early = screen.grab(1)
            screen.settle()
            return round(difference(early, screen.grab(1)), 2)

        got = {"turn": moving(lambda: screen.click(1136, 247))}
        screen.key("ctrl+z")
        screen.settle()
        got["row"] = moving(lambda: screen.key("Page_Down"))
        got["list"] = moving(lambda: screen.click(*mirrored(screen, LIST)))
        if still:
            screen.click(1136, 247)
            screen.settle()
            turned = saved(screen, path)
            screen.key("ctrl+z")
            back = saved(screen, path)
            check.passed("reduced motion: turn and undo work",
                         (turned["width_mm"], back["width_mm"]) == (60, 100), (turned["width_mm"], back["width_mm"]))
            before = screen.grab(1)
            screen.key("ctrl+p")
            screen.settle()
            shot = screen.shot(check.folder / "still-print.png", logical=True)
            opened = difference(before, screen.grab(1))
            screen.key("Escape")
            screen.settle()
            left = difference(before, screen.grab(1))
            screen.shot(check.folder / "still-closed.png", logical=True)
            check.passed("reduced motion: the print window opens and closes",
                         opened > 3 and left < 0.5, f"{opened:.1f} open, {left:.1f} left after Escape")
            check.look("reduced motion: the print window", shot)
        screen.close()
        return got

    moved, still = motion(False), motion(True)
    for what in moved:
        check.passed(f"reduced motion: the {what} is there at once",
                     still[what] < 0.3 and moved[what] > 4 * still[what] + 0.3,
                     f"changes after 90 ms: {still[what]} without motion, {moved[what]} with it")

    again = check.open(file=check.data("fast/fast.json", label_of(SQUARE)))
    sizes = []
    for i in range(10):
        width, height, gap = ((50, 30, 3), (70, 40, 4))[i % 2]
        again.key("ctrl+n")
        time.sleep(0.6)
        again.settle()
        again.type(f"{width}\t{height}\t{gap}\n")  # faster than any hand
        again.settle()
        again.key("ctrl+s")
        time.sleep(1.2)
        again.key("ctrl+a")
        made = check.folder / "data" / "fast" / f"made{i}.json"
        made.unlink(missing_ok=True)
        again.type(f"{made.name}\n")
        end = time.time() + 5
        while not made.exists() and time.time() < end:
            time.sleep(0.1)
        label = json.loads(made.read_text()) if made.exists() else {}
        sizes.append((label.get("width_mm"), label.get("height_mm"), label.get("gap_mm")) == (width, height, gap)
                     or label)
    again.close()
    check.passed("10 times Ctrl+N, width, Tab, height, Tab, gap, Enter typed at once",
                 all(x is True for x in sizes), [x for x in sizes if x is not True])

    wanted = {
        "a press of the right button changes nothing on the screen": True,
        "a drag with the right button moves nothing": True,
        "focus lost in a drag: the object does not follow the pointer after it": True,
        "focus lost in a drag: the next drag moves it": True,
        "and undo takes that drag back": True,
        "arrows after a click on a slider move the slider, not the object": (True, True),
        "one of the group moves": (10.5, 60),
        "double click on a text": "abcd",
        "copy and paste of letters": "abcdabcd",
        "a column button inserts at the cursor": "a{today}b",
        "Ctrl+N, 50, Tab, 30, Tab, 3, Enter": (50, 30, 3),
        "cut of letters": "",
    }
    for what, value in keys_and_focus(check, check.options.app, "new").items():
        if what in wanted:
            check.passed(what, value == wanted[what], repr(value))
        else:
            check.note(what, repr(value))


def scrolled(before, after, box):
    """How many points what is in `box` went up between two pictures: the shift that fits best."""
    old, fresh = before.crop(box).convert("L"), after.crop(box).convert("L")
    wide, high = old.size

    def wrong(d):
        a, b = old.crop((0, d, wide, high)), fresh.crop((0, 0, wide, high - d))
        return sum(n * value for value, n in enumerate(ImageChops.difference(a, b).histogram())) / (wide * (high - d))

    return min(range(high - 12), key=wrong)


def r19(check):
    """A notch of the wheel moves the list at least three rows of 32 points, a swipe as far as the fingers."""
    rows = "name,price\n" + "".join(f"product {i * 7919 % 10007},{i * 977}\n" for i in range(1, 201))
    check.data("list.csv", rows)
    path = check.data("long.json", label_of(SQUARE, list={"file": "list.csv"}))
    screen = check.open(file=path)
    screen.click(*mirrored(screen, LIST))
    screen.settle(quiet=1.0)
    for where, box in (("the list under the label", (0, 644, 600, 796)), ("the list on the whole page", (0, 180, 600, 640))):
        if where.endswith("page"):
            screen.click(1212, 584)
            screen.settle(quiet=1.0)
        for what, step, fits in (("one notch", lambda: screen.wheel(400, 700 if box[1] > 400 else 400, 1),
                                  lambda d: d >= 94),
                                 ("a swipe of 100 points", lambda: screen.swipe(400, 700 if box[1] > 400 else 400, 0, 100),
                                  lambda d: 90 <= d <= 110)):
            screen.settle(quiet=0.8)
            before = screen.grab(1)
            step()
            screen.settle(quiet=0.8)
            after = screen.grab(1)
            moved = scrolled(before, after, box)
            before.save(check.folder / "before.png")
            after.save(check.folder / "after.png")
            check.passed(f"{where}: {what}", fits(moved), f"{moved} points")


def square_of(screen):
    """Centre of the black square, and how many points a millimetre of it is."""
    left, top, right, bottom = dark_square(screen)
    return (left + right) / 2, (top + bottom) / 2, (right - left) / SQUARE["width_mm"]


def r20(check):
    """A selection rectangle drawn with the pointer takes exactly what lies inside it, wherever it begins."""
    locked = {"type": "rectangle", "x_mm": 45, "y_mm": 45, "width_mm": 12, "height_mm": 12, "line_mm": 0.5,
              "locked": True}
    label = label_of(SQUARE, FRAME, HELLO, locked)
    # Where it begins and ends, in millimetres of the label, and which objects it holds.
    cases = {
        "on the white label": ((2, 2), (35, 35), [0]),
        "on the grey desk": ((-6, 2), (35, 35), [0]),
        "on the next label": ((2, 64), (35, 4), [0]),
        "on a locked object": ((46, 54), (85, 28), [1]),
        "zoomed in and scrolled": ((5, 5), (36, 36), [0]),
    }
    for n, (what, (start, end, wanted)) in enumerate(cases.items()):
        path = check.data(f"{n}/band.json", label)
        screen = check.open(file=path)
        if "zoomed" in what:
            x, y, _ = square_of(screen)
            screen.move(x, y)
            screen.hand.hold("ctrl")
            screen.hand.notch(-2)
            screen.hand.release("ctrl")
            screen.settle()
            screen.swipe(x, y, 0, 40)
            screen.settle()
        x, y, mm = square_of(screen)
        middle = SQUARE["x_mm"] + SQUARE["width_mm"] / 2
        place = lambda p: (x + (p[0] - middle) * mm, y + (p[1] - middle) * mm)
        screen.drag(place(start), place(end))
        screen.settle()
        shot = screen.shot(check.folder / f"{n}.png", logical=True)
        screen.key("Right")
        after = saved(screen, path)["objects"]
        moved = [i for i, (a, b) in enumerate(zip(label["objects"], after)) if a["x_mm"] != b["x_mm"]]
        check.passed(f"a selection rectangle begun {what}", moved == wanted,
                     f"objects that the arrow moved: {moved}, wanted {wanted}; {shot}")
        screen.close()


def r21(check):
    """A number typed without Enter counts before a handle is dragged, and undo takes back the drag alone."""
    path = check.data("typed.json", label_of(SQUARE))
    screen = check.open(file=path)
    places = Places(screen)
    screen.click(*places(20, 20))
    screen.settle()
    screen.click(1072, 459)  # the width, in the settings of the square
    screen.key("ctrl+a")
    screen.type("30")
    screen.settle()
    screen.drag(places(30, 20), places(35, 20))  # the handle on the right, where it still is
    screen.settle()
    widths = [saved(screen, path)["objects"][0]]
    for _ in range(2):
        screen.key("ctrl+z")
        screen.settle()
        widths.append(saved(screen, path)["objects"][0])
    got = [(o["x_mm"], o["width_mm"]) for o in widths]
    near = lambda o, width: abs(o["x_mm"] - 10) < 0.6 and abs(o["width_mm"] - width) < 0.6
    check.passed("the typed width counts first, then the drag", near(widths[0], 35), f"(x, width): {got[0]}")
    check.passed("one undo takes back the drag alone", near(widths[1], 30), f"(x, width): {got[1]}")
    check.passed("the next undo takes back the number", near(widths[2], 20), f"(x, width): {got[2]}")


def r22(check):
    """The wheel during a drag: the object stays under the pointer."""
    path = check.data("wheel.json", label_of(SQUARE))
    screen = check.open(file=path)
    x, y, _ = square_of(screen)
    screen.move(x, y)
    screen.hand.hold("ctrl")  # zoomed in, so that there is something to scroll
    screen.hand.notch(-2)
    screen.hand.release("ctrl")
    screen.settle()
    x, y, mm = square_of(screen)
    to = (x + 8 * mm, y)
    screen.move(x, y)
    screen.hand.button(True)
    screen.glide(*to)
    screen.settle()
    screen.hand.notch(2)
    screen.settle()
    held = square_of(screen)[:2]
    screen.shot(check.folder / "held.png", logical=True)
    screen.hand.button(False)
    screen.settle()
    let_go = square_of(screen)[:2]
    object_ = saved(screen, path)["objects"][0]
    check.passed("while the button is down the object is under the pointer", math.dist(held, to) <= 4,
                 f"{math.dist(held, to):.1f} points away")
    check.passed("and it is let go there", math.dist(let_go, to) <= 4 and abs(object_["x_mm"] - 18) < 1
                 and abs(object_["y_mm"] - 10) < 1,
                 f"{math.dist(let_go, to):.1f} points away, saved at {object_['x_mm']}, {object_['y_mm']}")


def shows_square(screen):
    """Whether the black square of the label can be seen."""
    try:
        dark_square(screen)
    except RuntimeError:
        return False
    return True


def r23(check):
    """A list that fills the page is closed: it is gone, one press opens it again, the keys act on the label."""
    for n, (what, close) in enumerate((("its X", lambda s: s.click(1252, 72)),
                                       ("the button in the top bar", lambda s: s.click(*mirrored(s, LIST))))):
        path = list_label(check, f"{n}")
        screen = check.open(file=path)
        screen.click(*Places(screen)(20, 20))
        screen.settle()
        screen.click(*mirrored(screen, LIST))
        screen.settle(quiet=1.0)
        screen.click(1212, 584)  # the list on the whole page
        screen.settle(quiet=1.0)
        screen.shot(check.folder / f"{n}-full.png", logical=True)
        check.passed(f"before {what}: the list fills the page", not shows_square(screen),
                     check.folder / f"{n}-full.png")
        close(screen)
        screen.settle(quiet=1.0)
        screen.shot(check.folder / f"{n}-closed.png", logical=True)
        gone = shows_square(screen)
        check.passed(f"closed with {what}: the list is gone", gone, check.folder / f"{n}-closed.png")
        screen.key("Right")
        x = saved(screen, path)["objects"][0]["x_mm"]
        check.passed(f"closed with {what}: the arrow keys act on the label", x != SQUARE["x_mm"], f"x is {x}")
        closed = screen.grab(1)
        screen.click(*mirrored(screen, LIST))
        screen.settle(quiet=1.0)
        opened = difference(screen.grab(1), closed)  # under the label or on the whole page
        check.passed(f"closed with {what}: one press opens it again", opened > 5, f"{opened:.1f} of the screen changed")
        screen.close()


def r24(check):
    """A preview card pressed while the list is printing does nothing: one job, and the window works after it."""
    slow = check.data("slow-cat", f'#!/bin/sh\nsleep 4\nexec {shutil.which("cat")} "$@"\n')
    slow.chmod(0o755)
    rows = "name\n" + "".join(f"product {i}\n" for i in range(1000))
    for when in ("while the list file is checked", "while the job is sent"):
        folder = when.split()[-1]
        check.data(f"{folder}/list.csv", rows)
        path = check.data(f"{folder}/many.json", label_of(SQUARE, list={"file": "list.csv"}))
        screen = check.open(file=path, env={"FAKE_LP_CAT": str(slow)})
        jobs = screen.dir / "jobs"
        before = screen.grab(1)
        screen.key("ctrl+p")
        screen.settle(quiet=2.0, seconds=60)
        screen.shot(check.folder / f"{folder}-before.png", logical=True)
        screen.click(184, 738)  # Print
        if when == "while the job is sent":
            end = time.time() + 30
            while not jobs.exists() and time.time() < end:
                time.sleep(0.05)
            time.sleep(0.5)
        screen.click(444, 188)  # the first card
        time.sleep(9)
        screen.settle()
        screen.shot(check.folder / f"{folder}-after.png", logical=True)
        sent_ = len(jobs.read_text().splitlines()) if jobs.exists() else 0
        check.passed(f"a card pressed {when}: exactly one job", sent_ == 1, f"{sent_} jobs")
        check.passed(f"a card pressed {when}: the print window has closed",
                     difference(screen.grab(1), before) < 4, check.folder / f"{folder}-after.png")
        screen.click(*Places(screen)(20, 20)) if difference(screen.grab(1), before) < 4 else None
        screen.key("Right")
        x = saved(screen, path)["objects"][0]["x_mm"]
        check.passed(f"a card pressed {when}: the keys work", x != SQUARE["x_mm"], f"x is {x}")
        screen.close_window()
        end = time.time() + 5
        while screen.alive() and time.time() < end:
            time.sleep(0.1)
        check.passed(f"a card pressed {when}: the window can be closed", not screen.alive(), "")
        screen.close()


def card(screen):
    """The picture on the first card of the print window of a list."""
    return screen.grab(1).crop((365, 89, 643, 290))


def press_print(screen):
    """Presses **Print** in the print window of a list, and gives the job, if one goes out."""
    screen.click(183, 739)
    end = time.time() + 8
    while screen.printed() is None and time.time() < end:
        time.sleep(0.1)
    time.sleep(0.5)
    return screen.printed()


def copies_of(job):
    """How often each label of a job is printed."""
    return [int(n) for n in re.findall(rb"PRINT 1,(\d+)\r\n", job or b"")]


def print_window(check, path):
    screen = check.open(file=path)
    screen.key("ctrl+p")
    screen.settle(quiet=2.0, seconds=30)
    return screen


# A list without and with the column that says how often each row is printed.
NO_COPIES = "".join(line.rsplit(",", 1)[0] + "\n" for line in LIST_CSV.splitlines())


def r25(check):
    """The list changes under the open print window: nothing is sent, and the cards show the new values."""
    newer = LIST_CSV.replace("Saffron", "Cinnamon")
    fresh = print_window(check, list_label(check, "fresh", rows=newer))
    wanted_card = card(fresh)
    wanted_job = press_print(fresh)
    path = list_label(check, "changed")
    screen = print_window(check, path)
    before = card(screen)
    (path.parent / "list.csv").write_text(newer)
    check.passed("nothing is sent", press_print_once(screen) is None)
    screen.shot(check.folder / "message.png", logical=True)
    screen.key("Return")  # OK of the message
    screen.settle(quiet=2.0, seconds=30)
    screen.shot(check.folder / "after.png", logical=True)
    check.passed("the card shows the new values", difference(card(screen), wanted_card) < 0.2,
                 f"{difference(card(screen), wanted_card):.2f} from the new picture, "
                 f"{difference(card(screen), before):.2f} from the old one; {check.folder / 'after.png'}")
    job = press_print(screen)
    check.passed("the next Print sends what a new window would send", job == wanted_job,
                 f"{len(job or b'')} and {len(wanted_job or b'')} bytes")


def press_print_once(screen):
    """Presses **Print** where nothing should go out, and waits a moment."""
    screen.click(183, 739)
    screen.settle(quiet=1.0, seconds=20)
    time.sleep(1.0)
    return screen.printed()


def r26(check):
    """A column of copies added or taken away by another program, then Ctrl+P."""
    for name, first, then, wanted in (("added", NO_COPIES, LIST_CSV, [2, 1, 3]),
                                      ("taken away", LIST_CSV, NO_COPIES, [1, 1, 1])):
        path = list_label(check, name.split()[0], rows=first)
        screen = check.open(file=path)
        (path.parent / "list.csv").write_text(then)
        screen.key("ctrl+p")
        screen.settle(quiet=2.0, seconds=30)
        shot = screen.shot(check.folder / f"{name.split()[0]}.png", logical=True)
        check.look(f"the column {name}: the choice and the number on the button", shot)
        got = copies_of(press_print(screen))
        check.passed(f"the column {name} before Ctrl+P: the labels of each row", got == wanted, f"{got}; {shot}")
        screen.close()


def r27(check):
    """The same while the print window is open."""
    for name, first, then, wanted in (("added", NO_COPIES, LIST_CSV, [2, 1, 3]),
                                      ("taken away", LIST_CSV, NO_COPIES, [1, 1, 1])):
        folder = name.split()[0]
        path = list_label(check, folder, rows=first)
        screen = print_window(check, path)
        (path.parent / "list.csv").write_text(then)
        check.passed(f"the column {name}: nothing is sent", press_print_once(screen) is None)
        screen.key("Return")
        screen.settle(quiet=2.0, seconds=30)
        if name == "added":
            screen.click(214, 425)  # the choice of the column
            screen.settle()
            screen.click(201, 575)  # "copies", the fifth and last one
            screen.settle()
        shot = screen.shot(check.folder / f"{folder}.png", logical=True)
        check.look(f"the column {name} under the open window: after OK", shot)
        got = copies_of(press_print(screen))
        check.passed(f"the column {name} under the open window: the next Print", got == wanted, f"{got}; {shot}")
        screen.close()


def r28(check):
    """A tick never moves to another row when an emptied, saved row is brought back."""
    rows = "".join(f"{line.split(',')[0]},{line.split(',')[2]}\n" for line in LIST_CSV.splitlines())
    path = list_label(check, "ticks", rows=rows)
    screen = check.open(file=path)
    screen.click(*mirrored(screen, LIST))
    screen.settle(quiet=1.0)
    screen.click(1212, 584)  # the list on the whole page
    screen.settle(quiet=1.0)

    def ticked():
        """The rows, of the first three, whose box is filled."""
        grey = screen.grab(1).convert("L")
        dark = [sum(grey.crop((12, y - 8, 28, y + 8)).histogram()[:100]) for y in (145, 177, 209)]
        return [row for row, count in enumerate(dark, 1) if count > 90]

    for x in (320, 900):  # both cells of row 2
        screen.click(x, 177)
        screen.settle()
        screen.key("ctrl+a")
        screen.key("BackSpace")
        screen.key("Return")
        screen.settle()
    screen.click(1143, 72)  # Save list
    screen.settle(quiet=1.0)
    saved_ = (path.parent / "list.csv").read_text().split()
    check.passed("the emptied row is gone from the file", len(saved_) == 3, saved_)
    screen.click(20, 177)  # the box of the new row 2, "Tea"
    screen.settle()
    check.passed("the new row 2 is ticked", ticked() == [2], ticked())
    screen.key("ctrl+z")
    screen.settle(quiet=1.0)
    shot = screen.shot(check.folder / "undone.png", logical=True)
    check.passed("after Ctrl+Z no tick stands on another row", ticked() == [], f"ticked: {ticked()}; {shot}")


def clipboard_paste(screen, text):
    """Puts `text` on the clipboard of the hidden screen and pastes it with its key."""
    subprocess.run(["wl-copy", "--", text], env=screen.env, check=True)
    screen.key("ctrl+v")
    screen.settle()


def r29(check):
    """No line break of a paste reaches the data of a code or a cell of the list."""
    codes = {"QR code": {"type": "qr", "x_mm": 42.5, "y_mm": 22.5, "width_mm": 15, "height_mm": 15, "data": "x"},
             "Code 128": {"type": "code128", "x_mm": 28, "y_mm": 22.5, "width_mm": 44, "height_mm": 15, "data": "x"}}
    pastes = (("a break at the end", "123456\n", "123456"), ("CR and LF at the end", "123456\r\n", "123456"),
              ("two lines", "one\ntwo", "one two"))
    for name, code in codes.items():
        check.data(f"{name[:2]}/p.csv", "name,code\nfirst,1\nsecond,2\n")
        path = check.data(f"{name[:2]}/paste.json", label_of(code, list={"file": "p.csv"}))
        screen = check.open(file=path)
        screen.click(540, 424)
        screen.settle()

        def field():
            screen.click(1130, 257)
            screen.key("ctrl+a")

        for what, text, wanted in pastes:
            field()
            clipboard_paste(screen, text)
            data = saved(screen, path)["objects"][0]["data"]
            check.passed(f"data of a {name}, {what}", data == wanted, repr(data))
        field()
        screen.type("abcd")
        screen.key("Left")
        screen.key("Left")
        clipboard_paste(screen, "X\nY")
        screen.type("_")
        screen.settle()
        data = saved(screen, path)["objects"][0]["data"]
        check.passed(f"data of a {name}, pasted in the middle: the cursor is behind it", data == "abX Y_cd", repr(data))
        screen.close()
    check.data("cell/c.csv", "name,code\nfirst,1\nsecond,2\n")
    path = check.data("cell/cell.json", label_of(SQUARE, list={"file": "c.csv"}))
    screen = check.open(file=path)
    screen.click(*mirrored(screen, LIST))
    screen.settle(quiet=1.0)
    for what, text, wanted in (("a break at the end", "123\n", "123"), ("tabs and two lines", "a\tb\nc\n", "a b c")):
        screen.click(300, 657)  # the name of row 1
        screen.settle()
        screen.key("ctrl+a")
        clipboard_paste(screen, text)
        screen.shot(check.folder / "cell.png", logical=True)
        screen.key("Return")
        screen.click(1143, 584)  # Save list
        screen.settle(quiet=1.0)
        rows = (path.parent / "c.csv").read_bytes().decode().replace("\r\n", "\n")
        check.passed(f"a cell, {what}", rows == f"name,code\n{wanted},1\nsecond,2\n", repr(rows))


def r30(check):
    """Very long names of the label, the list and an own size: cut off, and every button stays."""
    def named(folder, label_name, list_name):
        check.data(f"{folder}/{list_name}", "name,code\nfirst,1\n")
        return check.data(f"{folder}/{label_name}", label_of(SQUARE, list={"file": list_name}))

    short = named("short", "a.json", "b.csv")
    long_ = named("long", "n" * 200 + ".json", "m" * 200 + ".csv")
    seed = check.folder / "persian"
    screen = check.open(file=short)
    screen.click(*mirrored(screen, PERSIAN))
    screen.settle(quiet=1.0)
    screen.sway_do("kill")  # so that what the window remembers is written
    time.sleep(1.0)
    for part in ("config", "data"):
        shutil.copytree(screen.dir / part, seed / part, dirs_exist_ok=True)
    screen.close()
    for width, height in ((1280, 800), (940, 600)):
        for language in ("en", "fa"):
            persian = language == "fa"
            shots = {}
            for which, path in (("short", short), ("long", long_)):
                screen = check.open(file=path, size=(width, height), seed=seed if persian else None)
                screen.click(*mirrored(screen, LIST, persian))
                screen.settle(quiet=1.0)
                name = f"{which}-{width}-{language}"
                shots[which] = screen.grab(1)
                shots[which].save(check.folder / f"{name}.png")
                screen.close()
            what = f"{width} points, {language}"
            check.look(f"long names at {what}", check.folder / f"long-{width}-{language}.png")
            # The buttons on the two sides of the top bar, which the name lies between.
            left, right = (420, 230) if persian else (230, 420)
            for side, box in (("left", (0, 0, left, 46)), ("right", (width - right, 0, width, 46))):
                d = difference(shots["short"].crop(box), shots["long"].crop(box))
                check.passed(f"{what}: the buttons on the {side} of the top bar stay", d < 0.5, f"{d:.2f}")
            # The buttons of the list: whole and in the window, maybe one line further down.
            middle = height - 216
            wide = (0, 586) if persian else (width - 586, width)
            group = shots["short"].crop((wide[0], middle - 16, wide[1], middle + 16))
            d = min(difference(group, shots["long"].crop((wide[0], middle - 16 + down, wide[1], middle + 16 + down)))
                    for down in range(-4, 61))
            check.passed(f"{what}: the buttons of the list stay", d < 1.0, f"{d:.2f}")
    path = check.data("size/plain.json", label_of(SQUARE))
    for width, height in ((1280, 800), (940, 600)):
        screen = check.open(file=path, size=(width, height))
        screen.click(width - 144, 295)  # "Save this size…"
        screen.settle()
        screen.type("s" * 200)
        screen.key("Return")
        screen.settle(quiet=1.0)
        screen.key("ctrl+n")
        screen.settle(quiet=1.0)
        shot = screen.shot(check.folder / f"size-{width}.png", logical=True)
        check.look(f"the new-label window with a very long name of an own size, {width} points", shot)
        screen.close()


def pixels_like(screen, box, match):
    """Where in `box` of the screen the pixels are that `match(r, g, b)` takes: the box around
    them in points of the window, and their mask. None if there is none."""
    image = screen.grab(1).crop(box).convert("RGB")
    mask = Image.new("L", image.size)
    mask.putdata([255 if match(*pixel) else 0 for pixel in image.getdata()])
    found = mask.getbbox()
    if not found:
        return None
    return (found[0] + box[0], found[1] + box[1], found[2] + box[0], found[3] + box[1]), mask.crop(found)


def cell_border(r, g, b):
    """The blue line around the cell that is typed in."""
    return r < 80 and 60 < g < 140 and b > 170


def focus_colour(r, g, b):
    """Any blue of a focus ring."""
    return b > 190 and b - r > 50 and r < 190


def wide_list(check, folder):
    columns = ["name"] + [f"column{i}" for i in range(2, 15)]
    rows = "".join(",".join(f"r{r}c{c}" for c in range(1, 15)) + "\n" for r in (1, 2, 3))
    check.data(f"{folder}/list.csv", ",".join(columns) + "\n" + rows)
    return check.data(f"{folder}/wide.json", label_of(SQUARE, list={"file": "list.csv"}))


def r31(check):
    """In a wide list the cell that is typed in is always in view."""
    for language in ("en", "fa"):
        persian = language == "fa"
        screen = check.open(file=wide_list(check, language))
        if persian:
            screen.click(*mirrored(screen, PERSIAN))
            screen.settle(quiet=1.0)
        screen.click(*mirrored(screen, LIST, persian))
        screen.settle(quiet=1.0)
        hidden = []

        def look(step):
            screen.settle()
            found = pixels_like(screen, (0, 634, 1280, 742), cell_border)
            whole = False
            if found:
                box, mask = found
                wide, high = mask.size
                # Both upright sides of the line are there: nothing cuts the cell or lies over it.
                sides = [sum(1 for y in range(high) if mask.getpixel((x, y))) for x in (0, wide - 1)]
                whole = wide >= 60 and min(sides) >= 20
            if not whole:
                hidden.append(step)
                screen.shot(check.folder / f"{language}-{len(hidden)}.png", logical=True)

        screen.click(1160 if persian else 120, 657)
        look("first cell")
        for i in range(2, 15):
            screen.key("Tab")
            look(f"Tab to column {i}")
        for i in range(13, 0, -1):
            screen.key("shift+Tab")
            look(f"Shift+Tab to column {i}")
        screen.key("Return")
        look("Enter")
        screen.click(12 if persian else 1268, 657)
        look("a click on a half visible cell")
        check.passed(f"{language}: the typed cell is wholly in view", not hidden,
                     f"not at: {hidden[:4]} ({len(hidden)}); {check.folder}")
        screen.close()


def r32(check):
    """Row numbers from 1000 up in Persian stay inside their column (to be looked at)."""
    rows = "name\n" + "".join(f"product {i}\n" for i in range(1, 1006))
    check.data("many/list.csv", rows)
    path = check.data("many/many.json", label_of(SQUARE, list={"file": "list.csv"}))
    screen = check.open(file=path)
    screen.click(*mirrored(screen, PERSIAN))
    screen.settle(quiet=1.0)
    screen.click(*mirrored(screen, LIST, True))
    screen.settle(quiet=2.0, seconds=30)
    screen.wheel(640, 690, 600)
    screen.settle(quiet=1.0)
    check.look("the last rows and the pager, Persian", screen.shot(check.folder / "last.png", logical=True))


def r33(check):
    """While the list file is read no cell opens, and no row or column is added."""
    content = "name,code\nfirst,1\nsecond,2\n"
    csv = check.data("slow/list.csv", content)
    path = check.data("slow/slow.json", label_of(SQUARE, list={"file": "list.csv"}))
    screen = check.open(file=path)
    screen.click(*mirrored(screen, LIST))
    screen.settle(quiet=1.0)

    def rows():
        screen.move(640, 300)
        screen.settle(quiet=1.0)
        return screen.grab(1).crop((0, 634, 1280, 800))

    before = rows()
    csv.unlink()
    os.mkfifo(csv)  # reading it waits until it is written
    screen.click(912, 584)  # Read again
    time.sleep(0.5)
    screen.click(300, 657)  # a cell
    screen.settle(quiet=1.0)
    opened = pixels_like(screen, (0, 634, 1280, 742), cell_border)
    screen.shot(check.folder / "while.png", logical=True)
    check.passed("a press on a cell opens no field", not opened, check.folder / "while.png")
    # Looked at while the file is still being read: the new table would take an added row away again.
    screen.move(640, 300)
    screen.settle(quiet=1.0)
    reading = screen.grab(1)
    screen.click(728, 584)  # + Row
    screen.click(816, 584)  # + Column
    screen.move(640, 300)
    screen.settle(quiet=1.0)
    shot = screen.shot(check.folder / "added.png", logical=True)
    check.passed('"+ Row" and "+ Column" did nothing while the file is read', difference(reading, screen.grab(1)) < 0.5,
                 f"{difference(reading, screen.grab(1)):.2f}; {shot}")
    screen.key("Escape")
    end = time.time() + 10
    while True:
        try:  # fails while nothing reads the pipe
            pipe = os.open(csv, os.O_WRONLY | os.O_NONBLOCK)
            break
        except OSError:
            if time.time() > end:
                raise RuntimeError('"Read again" did not read the list file') from None
            time.sleep(0.1)
    os.write(pipe, content.encode())
    os.close(pipe)
    time.sleep(1.0)
    csv.unlink()
    csv.write_text(content)
    after = rows()
    shot = screen.shot(check.folder / "after.png", logical=True)
    check.passed("the list is as before after the read", difference(before, after) < 1.0,
                 f"{difference(before, after):.2f}; {shot}")


def r34(check):
    """A focus ring shows on column headers and pager buttons; Tab past Gap leaves no highlight."""
    bad = LIST_CSV.replace("2000000000022", "200").replace("Tea", "a very long name of a tea " * 4)
    path = list_label(check, "ring", rows=bad)
    screen = check.open(file=path)
    screen.click(*mirrored(screen, LIST))
    screen.settle(quiet=1.5)

    def tab_until(what, start, box, presses):
        screen.click(*start)
        screen.settle()
        screen.move(640, 300)
        screen.settle()
        before = screen.grab(1).crop(box)
        for _ in range(presses):
            screen.key("Tab")
            screen.settle(quiet=0.3)
            now = screen.grab(1).crop(box)
            if difference(before, now) > 0.05 and pixels_like(screen, box, focus_colour):
                screen.shot(check.folder / f"{what}.png", logical=True)
                return True
        screen.shot(check.folder / f"{what}.png", logical=True)
        return False

    check.passed("Tab to a column header shows a ring",
                 tab_until("header", (35, 625), (72, 610, 1280, 641), 60), check.folder / "header.png")
    pager = screen.grab(1).crop((300, 505, 760, 553))
    check.look("the pager with a red and a yellow row", screen.shot(check.folder / "pager.png", logical=True))
    marked_ = [x for x in range(pager.width) if any(
        (lambda p: p[0] > 150 and p[0] - p[2] > 60)(pager.getpixel((x, y))) for y in range(pager.height))]
    if marked_:
        box = (300 + marked_[0] - 8, 505, 300 + marked_[-1] + 9, 553)
        check.passed("Tab to the red or yellow pager button shows a ring",
                     tab_until("pager-ring", (540, 560), box, 60), check.folder / "pager-ring.png")
    else:
        check.passed("the pager shows its red and yellow buttons", False, check.folder / "pager.png")
    screen.close()

    screen = check.open(file=check.data("gap/plain.json", label_of(SQUARE)))
    gap = (1012, 186, 1130, 212)
    screen.settle(quiet=1.0)
    before = screen.grab(1).crop(gap)
    screen.click(1200, 137)  # Height
    screen.settle()
    screen.key("Tab")  # into Gap, which selects its number
    screen.settle(quiet=1.0)
    selected = difference(before, screen.grab(1).crop(gap))
    check.passed("Tab into Gap selects its number", selected > 0.5, f"{selected:.2f}")
    screen.key("Tab")
    screen.settle(quiet=1.0)
    shot = screen.shot(check.folder / "gap.png", logical=True)
    check.passed("Tab past Gap leaves its number not highlighted",
                 difference(before, screen.grab(1).crop(gap)) < 0.5,
                 f"{difference(before, screen.grab(1).crop(gap)):.2f}; {shot}")


def dark_button(screen):
    """The middle and the height in view of the lowest dark button in the left part of the window."""
    image = screen.grab(1)
    width = min(image.width, 420)
    pixels = image.load()
    rows = [[x for x in range(width) if sum(pixels[x, y]) < 120] for y in range(image.height)]
    end = None
    for y in range(image.height - 1, -1, -1):
        if len(rows[y]) >= 150:
            end = y if end is None else end
        elif end is not None:
            if end - y >= 10:
                return (rows[end][0] + rows[end][-1]) // 2, (y + 1 + end) // 2, end - y
            end = None
    return None


def brought_into_view(screen, template, x, wheel_at):
    """The top of what looks like `template` at `x`, turning the wheel at `wheel_at` until it is seen."""
    if x < 0 or x + template.width > screen.size[0]:
        return None
    for _ in range(14):
        image = screen.grab(1)
        score, top = min((difference(image.crop((x, y, x + template.width, y + template.height)), template), y)
                         for y in range(48, image.height - template.height + 1))
        if score < 4:
            return top
        screen.wheel(*wheel_at, 1)
        screen.settle()
    return None


def popup_box(before, after, skip):
    """Where something came up, outside the rows `skip` of the control that was pressed."""
    changed = ImageChops.difference(before, after).convert("L").point(lambda v: 255 if v > 8 else 0)
    ImageDraw.Draw(changed).rectangle((0, skip[0], changed.width, skip[1]), fill=0)
    return changed.getbbox()


def pick_last(check, screen, button, name):
    """Opens the list of the control `button` (left, top, right, bottom), turns the wheel in it to its end
    and presses its lowest entry."""
    left, top, right, bottom = button
    before = screen.grab(1)
    screen.click((left + right) // 2, (top + bottom) // 2)
    screen.settle(quiet=1.0)
    skip = (top - 4, bottom + 2) if right - left > 100 else (0, 0)
    after = screen.grab(1)
    if right - left <= 100:  # a tool at the side: what comes up stands beside it
        after.paste(before.crop((0, 0, right + 2, before.height)), (0, 0))
    box = popup_box(before, after, skip)
    if not box:
        return False
    x, y = (box[0] + box[2]) // 2, (box[1] + box[3]) // 2
    screen.wheel(x, y, 400)
    screen.settle(quiet=1.0, seconds=30)
    screen.shot(check.folder / f"{name}.png", logical=True)
    end = screen.grab(1)
    if right - left <= 100:
        end.paste(before.crop((0, 0, right + 2, before.height)), (0, 0))
    box = popup_box(before, end, skip) or box
    screen.click(x, box[3] - 22)
    screen.settle()
    screen.key("ctrl+s")
    screen.settle()
    return True


def r35(check):
    """In a small window: one press of **Print** with a list sends one job, and the wheel reaches the last
    entry of the font list and of **More codes**."""
    listed = check.data("list/l.csv", LIST_CSV).parent / "l.json"
    check.data("list/l.json", label_of({"type": "text", "x_mm": 5, "y_mm": 5, "width_mm": 90,
                                         "height_mm": 20, "text": "{name}", "size_pt": 20},
                                        list={"file": "l.csv"}))

    def text_file(name):
        return check.data(f"{name}/t.json", label_of(HELLO))

    def saved(path):
        return json.loads(path.read_text())["objects"]

    # At the usual size: how the two controls look, and which font is the last.
    path = text_file("usual")
    screen = check.open(file=path)
    screen.key("ctrl+a")
    screen.settle(quiet=1.0)
    usual = screen.grab(1)
    field, tool = usual.crop((1009, 408, 1264, 440)), usual.crop((6, 302, 81, 360))
    first_font = saved(path)[0].get("font")
    screen.click(1136, 423)
    screen.settle(quiet=1.0)
    screen.key("Up")  # from the first entry to the last
    screen.key("Return")
    screen.settle()
    screen.key("ctrl+s")
    screen.settle()
    last_font = saved(path)[0].get("font")
    screen.close()
    check.passed("Up chooses the last font of the list", last_font not in (None, first_font),
                 f"{first_font!r} before, {last_font!r} after")

    for width, height in ((1280, 800), (960, 540), (640, 360)):
        size = f"{width}x{height}"
        if width < 1280:
            screen = check.open(file=listed, size=(width, height))
            screen.key("ctrl+p")
            screen.settle(quiet=2.0, seconds=30)
            screen.shot(check.folder / f"{size}-print.png", logical=True)
            at = dark_button(screen)
            check.passed(f"{size}: the whole print button is in view", at is not None and at[2] >= 36,
                         f"{at[2] if at else 0} points of it")
            jobs = screen.dir / "jobs"
            if at:
                screen.click(*at[:2])
                end = time.time() + 30
                while screen.printed() is None and time.time() < end:
                    time.sleep(0.1)
                time.sleep(2)
                sent = len(jobs.read_text().splitlines()) if jobs.exists() else 0
                check.passed(f"{size}: one press sends one job", sent == 1, f"{sent} jobs")
            screen.close()

        path = text_file(f"{size}-font")
        screen = check.open(file=path, size=(width, height))
        screen.key("ctrl+a")
        screen.settle(quiet=1.0)
        top = brought_into_view(screen, field, width - 271, (width - 144, height // 2))
        check.passed(f"{size}: the font field can be brought into view", top is not None)
        if top is not None:
            button = (width - 271, top, width - 16, top + 32)
            came = pick_last(check, screen, button, f"{size}-fonts")
            font = saved(path)[0].get("font") if came else None
            check.passed(f"{size}: the wheel reaches the last font", font == last_font,
                         f"{font!r}, the last one is {last_font!r}")
        screen.close()

        path = text_file(f"{size}-codes")
        screen = check.open(file=path, size=(width, height))
        top = brought_into_view(screen, tool, 6, (43, height // 2))
        check.passed(f"{size}: More codes can be brought into view", top is not None)
        if top is not None:
            came = pick_last(check, screen, (6, top, 81, top + 58), f"{size}-codes")
            kinds = [o.get("kind") for o in saved(path)[1:]] if came else []
            check.passed(f"{size}: the wheel reaches the last code", kinds == ["databar_expanded_stacked"],
                         f"added: {kinds}")
        screen.close()


def r36(check):
    """At scale 1.25 the thin upper strokes of small letters are there: the bar of the T of **Text**."""
    screen = check.open(scale=1.25)
    screen.settle(quiet=1.0)
    path = screen.shot(check.folder / "letters.png")  # in pixels of the screen
    # The "T" of the word under the first tool, at the top left whatever the size of the window: the first
    # row with something dark in it is its bar.
    crop = Image.open(path).convert("L").crop((40, 110, 52, 116))
    dark = [sum(crop.getpixel((x, y)) < 128 for x in range(crop.width)) for y in range(crop.height)]
    first = next((n for n in dark if n), 0)
    check.passed("the bar of the T is drawn at scale 1.25", first >= 6,
                 f"its row has {first} dark pixels; {path}")
    if not os.access(GPU, os.R_OK | os.W_OK):
        check.look("without a graphics card GTK draws with cairo, which hides this fault", path)


def ring_pixels(screen):
    """Where on the screen something has the blue of a focus ring."""
    r, _, b = screen.grab(1).split()
    bright = ImageChops.multiply(b.point(lambda v: 255 if v > 190 else 0), r.point(lambda v: 255 if v < 190 else 0))
    return ImageChops.multiply(bright, ImageChops.subtract(b, r).point(lambda v: 255 if v > 50 else 0))


def tab_stops(screen, presses):
    """The middle of the ring after each Tab, where one can be seen."""
    stops, before = [], ring_pixels(screen)
    for _ in range(presses):
        screen.key("Tab")
        screen.settle(quiet=0.25)
        now = ring_pixels(screen)
        box = ImageChops.subtract(now, before).getbbox()
        if box and box[2] - box[0] > 12 and box[3] - box[1] > 12:
            stops.append(((box[0] + box[2]) // 2, (box[1] + box[3]) // 2))
        before = now
    return stops


def r37(check):
    """In Persian, Tab goes through a window as in English, mirrored: the window for a new label, the settings
    of a column, and the print window."""
    path = check.data("list/l.json", label_of({"type": "text", "x_mm": 5, "y_mm": 5, "width_mm": 90,
                                               "height_mm": 20, "text": "{name}", "size_pt": 20},
                                              list={"file": "l.csv"}))
    check.data("list/l.csv", LIST_CSV)

    def column(screen, persian):
        screen.key("ctrl+l")
        screen.settle(quiet=1.0)
        screen.click(997 if persian else 283, 626)  # the settings of the first column

    windows = (("new-label", 16, lambda screen, persian: screen.key("ctrl+n")),
               ("column", 14, column),
               ("print", 24, lambda screen, persian: screen.key("ctrl+p")))
    for name, presses, come in windows:
        order = {}
        for language in ("en", "fa"):
            screen = check.open(file=path)
            persian = language == "fa"
            if persian:
                screen.click(*mirrored(screen, PERSIAN))
                screen.settle(quiet=1.0)
            come(screen, persian)
            screen.settle(quiet=1.5, seconds=30)
            stops = tab_stops(screen, presses)
            if persian:
                stops = [(screen.size[0] - x, y) for x, y in stops]
            order[language] = stops
            screen.shot(check.folder / f"{name}-{language}.png", logical=True)
            screen.close()

        def same(stop):
            """The English stop nearest to a Persian one in the same line: the words are not equally wide."""
            near = [other for other in order["en"] if abs(other[1] - stop[1]) <= 22 and abs(other[0] - stop[0]) <= 70]
            return min(near, key=lambda other: abs(other[0] - stop[0]) + abs(other[1] - stop[1]), default=stop)

        persian_stops = [same(stop) for stop in order["fa"]]
        taken = set(zip(persian_stops, persian_stops[1:]))
        steps = list(zip(order["en"], order["en"][1:]))
        missing = [step for step in steps if step not in taken]
        check.passed(f"{name}: there are rings to follow", len(steps) >= 4, f"{len(steps)} steps")
        check.passed(f"{name}: Tab goes the same way in Persian, mirrored", not missing,
                     f"{len(missing)} of {len(steps)} English steps are not taken: {missing[:4]}")


def r38(check):
    """The printer list, the kinds of barcodes and the font field each show one ring when they have the focus."""
    listed = check.data("list/l.json", label_of({"type": "text", "x_mm": 5, "y_mm": 5, "width_mm": 90,
                                                 "height_mm": 20, "text": "{name}", "size_pt": 20},
                                                list={"file": "l.csv"}))
    check.data("list/l.csv", LIST_CSV)
    code = check.data("code/c.json", label_of({"type": "barcode", "x_mm": 30, "y_mm": 20, "width_mm": 40,
                                               "height_mm": 20, "kind": "code39", "data": "ABC-1"}))

    def runs(screen, box):
        """How many separate blue strokes a line from above the field to below it crosses."""
        x = box[2] - 60  # right of the words, left of the arrows
        line = ring_pixels(screen).crop((x, box[1] - 8, x + 1, box[3] + 8))
        on = [line.getpixel((0, y)) > 0 for y in range(line.height)]
        return sum(now and not was for was, now in zip([False, *on], on))

    def seen(name, screen, box, key, presses):
        for _ in range(presses):
            screen.key(key)
            screen.settle(quiet=0.3)
            if runs(screen, box):
                break
        found = runs(screen, box)
        shot = screen.shot(check.folder / f"{name}.png", logical=True)
        check.passed(f"{name}: one ring", found == 2, f"{found} strokes across the field, 2 are one ring; {shot}")

    screen = check.open(file=listed)
    screen.key("ctrl+p")
    screen.settle(quiet=2.0, seconds=30)
    seen("printer", screen, (40, 94, 291, 126), "Tab", 30)
    screen.close()
    for name, box, after in (("barcode-kinds", (1009, 242, 1264, 273), (1136, 327)),
                             ("font", (1009, 482, 1264, 513), (1136, 567))):
        screen = check.open(file=code)
        screen.key("ctrl+a")
        screen.settle(quiet=1.0)
        screen.click(*after)  # the field below it, and from there back
        screen.settle()
        seen(name, screen, box, "shift+Tab", 1)
        screen.close()


def r39(check):
    """A press into **These rows** or into the number after **Always** chooses it."""
    path = check.data("list/l.json", label_of({"type": "text", "x_mm": 5, "y_mm": 5, "width_mm": 90,
                                               "height_mm": 20, "text": "{name}", "size_pt": 20},
                                              list={"file": "l.csv"}))
    check.data("list/l.csv", LIST_CSV)
    screen = check.open(file=path)
    screen.key("ctrl+p")
    screen.settle(quiet=2.0, seconds=30)

    def chosen(y):
        """Whether the round button at this height is filled."""
        return sum(screen.grab(1).convert("L").crop((42, y - 6, 54, y + 6)).histogram()[:100]) > 60

    for name, field, button in (("These rows", (199, 285), 285), ("Always", (154, 465), 465)):
        check.passed(f"{name} is not chosen before", not chosen(button))
        screen.click(*field)
        screen.settle(quiet=1.0)
        shot = screen.shot(check.folder / f"{name.split()[0].lower()}.png", logical=True)
        check.passed(f"a press into its field chooses {name}", chosen(button), shot)


def r40(check):
    """A selected line has handles at its two ends only, and a tiny square none in the middle of its sides."""
    line = {"type": "line", "x_mm": 45, "y_mm": 45, "width_mm": 45, "height_mm": 1}
    # Small enough that the outline does not run through the places of the middle handles.
    tiny = {"type": "rectangle", "x_mm": 60, "y_mm": 20, "width_mm": 1, "height_mm": 1, "line_mm": 0.5}
    for what, item, wanted in (("line", line, {"w", "e"}), ("tiny square", tiny, {"nw", "ne", "se", "sw"})):
        screen = check.open(file=check.data(f"{what.split()[0]}/h.json", label_of(SQUARE, item)))
        screen.settle(quiet=1.0)
        places = Places(screen)
        screen.click(*places(item["x_mm"] + item["width_mm"] / 2, item["y_mm"] + item["height_mm"] / 2))
        screen.settle(quiet=1.0)
        screen.move(2, 798)
        screen.settle(quiet=1.0)
        blue = ring_pixels(screen)
        x, y = places(item["x_mm"] + item["width_mm"] / 2, item["y_mm"] + item["height_mm"] / 2)
        # The handles lie on a frame of the size of the object, but never under 24 points.
        half = [max(item[side] * places.scale, 24) / 2 for side in ("width_mm", "height_mm")]
        there = set()
        for name in ("nw", "n", "ne", "e", "se", "s", "sw", "w"):
            at = x + half[0] * (("e" in name) - ("w" in name)), y + half[1] * (("s" in name) - ("n" in name))
            box = (round(at[0]) - 5, round(at[1]) - 5, round(at[0]) + 5, round(at[1]) + 5)
            if blue.crop(box).histogram()[255] >= 12:
                there.add(name)
        shot = screen.shot(check.folder / f"{what.split()[0]}.png", logical=True)
        check.passed(f"{what}: handles only where they work", there == wanted,
                     f"seen {sorted(there)}, wanted {sorted(wanted)}; {shot}")
        screen.close()


def r41(check):
    """What shows that a thing is pressed, open or selected keeps showing with the pointer on it: the shades are
    those of the window before NSH, light and dark."""
    path = check.data("p/p.json", label_of(SQUARE, HELLO))
    for theme, pressed, opened in (("light", 231, 242), ("dark", 46, 41)):
        screen = check.open(file=path)
        places = Places(screen)
        if theme == "dark":
            screen.click(*mirrored(screen, THEME))
            screen.settle(quiet=1.0)
        screen.click(*places(60, 10))  # the text
        screen.settle(quiet=1.0)

        def shade(name, at, wanted):
            screen.settle(quiet=0.8)
            found = screen.grab(1).getpixel(at)[0]
            shot = screen.shot(check.folder / f"{theme}-{name.split()[0].lower()}.png", logical=True)
            check.passed(f"{theme}: {name}", abs(found - wanted) <= 2, f"shade {found}, wanted {wanted}; {shot}")

        # The button, where it is pressed, and where its ground is read.
        for name, button, ground in (("Italic just pressed", (1142, 540), (1132, 540)),
                                     ("Bold chosen", (1092, 540), (1074, 540)),
                                     ("Centre chosen", (1134, 611), (1122, 611))):
            screen.click(*button)
            shade(name, ground, pressed)
        for name, button, inside, ground in (("More codes with its menu open", (43, 320), (160, 340), (12, 320)),
                                             ("Save as with its menu open", (150, 23), (167, 60), (138, 12))):
            screen.click(*button)
            screen.settle(quiet=1.0)
            screen.glide(*inside, 0.15)
            shade(name, ground, opened)
            screen.key("Escape")
            screen.settle()
        screen.close()

    screen = check.open(file=path, scale=2)
    places = Places(screen)
    screen.click(*places(60, 10))
    screen.move(*places(48, 10))  # on the selected text
    screen.settle(quiet=0.8)
    image = screen.grab(2)
    x, y = places(48, 5)
    column = [image.getpixel((round(x * 2), v)) for v in range(round(y * 2) - 8, round(y * 2) + 9)]
    wide = sum(blue - red > 100 for red, _, blue in column)
    shot = screen.shot(check.folder / "outline.png")
    check.passed("the outline of a selected object under the pointer is 1.5 points", wide == 3,
                 f"{wide} pixels at scale 2; {shot}")


def r42(check):
    """After a shorter list comes, the table shows the row that is on the label, also when it was scrolled far
    down before: another list, one with other columns, and **Read again**."""
    def content(rows, header="name,code", row="product {n},{n}"):
        return header + "\n" + "".join(row.format(n=n) + "\n" for n in range(1, rows + 1))

    same, other = content(12), content(12, "name,shelf", "good {n},{n}")

    def start(folder, text, pages):
        csv = check.data(f"{folder}/list.csv", text)
        screen = check.open(file=check.data(f"{folder}/l.json", label_of(SQUARE, list={"file": "list.csv"})))
        screen.click(*mirrored(screen, LIST))
        screen.settle(quiet=1.0)
        for _ in range(pages):
            screen.key("Page_Down")
        screen.settle(quiet=1.0)
        return screen, csv

    def rows(screen):
        screen.move(640, 300)
        screen.settle(quiet=1.0)
        return screen.grab(1).crop((0, 634, 1260, 800))  # without the scroll bar, which fades

    for how, text, wanted_pages in (("same", same, 0), ("columns", other, 0), ("read", same, 11)):
        screen, _ = start(f"{how}-wanted", text, wanted_pages)
        wanted = rows(screen)
        screen.shot(check.folder / f"{how}-wanted.png", logical=True)
        screen.close()

        screen, csv = start(f"{how}-long", content(200), 77)
        if how == "read":
            csv.write_text(text)
            screen.click(912, 584)  # Read again
        else:
            new = check.data(f"{how}-new/list.csv", text)
            screen.click(1010, 584)  # Change list
            screen.settle(quiet=2.0, seconds=30)
            screen.type(str(new))
            screen.settle()
            screen.key("Return")
        screen.settle(quiet=2.0, seconds=30)
        found = rows(screen)
        shot = screen.shot(check.folder / f"{how}-after.png", logical=True)
        name = {"same": "another list", "columns": "a list with other columns", "read": "Read again"}[how]
        check.passed(f"{name}: the row on the label is in view", difference(wanted, found) < 1.0,
                     f"{difference(wanted, found):.2f}; {shot}")
        screen.close()


def r43(check):
    """A row number of the list is one stop of Tab, its tick: from the tick of row 1 there are the five cells of
    the row, and the sixth stop is the tick of row 2. The window before NSH had no stops at the cells."""
    check.data("l/list.csv", LIST_CSV)
    screen = check.open(file=check.data("l/l.json", label_of(SQUARE, list={"file": "list.csv"})))
    screen.click(*mirrored(screen, LIST))
    screen.settle(quiet=1.0)

    def ring(row):
        """The blue ring around the tick of this row."""
        screen.settle(quiet=0.15)
        box = screen.grab(1).crop((6, 646 + 32 * row, 36, 671 + 32 * row))
        return sum(blue - red > 80 for red, _, blue in box.getdata()) > 30

    for _ in range(60):
        screen.key("Tab")
        if ring(0):
            break
    else:
        check.passed("Tab reaches the tick of row 1", False, f"{screen.shot(check.folder / 'lost.png')}")
        return
    stops = 0
    while stops < 9 and not ring(1):
        screen.key("Tab")
        stops += 1
    shot = screen.shot(check.folder / "second.png", logical=True)
    check.passed("six stops from the tick of row 1 to the tick of row 2", stops == 6, f"{stops} stops; {shot}")


def typed_and_left(screen, field, value, how, other):
    """Types `value` over what the field at `field` holds and leaves it for the one at `other`: with the key
    `how`, or with a press if `how` is "press"."""
    screen.click(*field)
    time.sleep(0.3)
    screen.key("ctrl+a")
    screen.type(value)
    time.sleep(0.3)
    if how == "press":
        screen.click(*other)
    else:
        screen.key(how)
    time.sleep(0.3)
    screen.settle()


def both_ways(first, second):
    """Each of two fields that follow each other, left for the other: with Tab, Shift+Tab and a press. A field
    is its name, its place and two values to type."""
    return [(first, second, "Tab", 0), (second, first, "shift+Tab", 0),
            (first, second, "press", 1), (second, first, "press", 1)]


def r44(check):
    """What is typed in a field is stored when the field is left straight for another one, both ways."""
    def stored_is(where, field, how, other, value, stored):
        way = {"Tab": "Tab", "shift+Tab": "Shift+Tab", "press": f"a press on {other[0]}"}[how]
        shown = stored if isinstance(stored, str) else None if stored is None else f"{stored:g}"
        check.passed(f"{where}: {field[0]}, left with {way}", shown == value, f"typed {value}, stored {shown}")

    # The settings of the printer: the file that Save writes.
    screen = check.open(file=check.data("printer/l.json", label_of(SQUARE)))
    screen.key("ctrl+p")
    time.sleep(1.0)
    screen.settle()
    gear, speed_switch, save = (799, 333), (831, 347), (822, 549)
    file = screen.dir / "config/barchasb/printers.json"

    def stored_settings():
        screen.click(*save)
        time.sleep(0.8)
        screen.settle()
        kept = json.loads(file.read_text()).get("Test_printer", {}) if file.exists() else {}
        screen.click(*gear)
        screen.settle()
        return kept

    screen.click(*gear)
    screen.settle()
    screen.click(*speed_switch)  # its number field is there from now on
    screen.settle()
    stored_settings()
    speed = ("the speed", (640, 376), ("5", "7"), "speed")
    right = ("Shift right", (533, 446), ("2", "4"), "shift_x_mm")
    down = ("Shift down", (745, 446), ("3", "6"), "shift_y_mm")
    for field, other, how, n in both_ways(right, down) + both_ways(speed, right):
        typed_and_left(screen, field[1], field[2][n], how, other[1])
        stored_is("printer settings", field, how, other, field[2][n], stored_settings().get(field[3], 0))
    screen.close()

    # The settings of the label and of objects: the label file that Ctrl+S writes.
    def fields_of(folder, pairs, index=None, select=None):
        path = check.data(f"{folder}/l.json", label_of(SQUARE, FRAME, HELLO))
        screen = check.open(file=path)
        if select:
            screen.click(*Places(screen)(*select))
            screen.settle()
        for field, other, how, n in pairs:
            typed_and_left(screen, field[1], field[2][n], how, other[1])
            label = saved(screen, path, seconds=2)
            kept = label if index is None else label["objects"][index]
            stored_is(folder, field, how, other, field[2][n], kept.get(field[3]))
        screen.close()

    width = ("Width", (1070, 137), ("81", "83"), "width_mm")
    height = ("Height", (1201, 137), ("51", "53"), "height_mm")
    fields_of("label", both_ways(width, height))
    x = ("X", (1070, 396), ("12", "14"), "x_mm")
    y = ("Y", (1201, 396), ("13", "15"), "y_mm")
    w = ("Width", (1070, 459), ("22", "24"), "width_mm")
    # Tab goes from X to Y and on to Width, so X and Width are left for Y by the keys.
    fields_of("object", [(x, y, "Tab", 0), (w, y, "shift+Tab", 0), (x, w, "press", 1), (w, x, "press", 1)],
              index=0, select=(20, 20))
    size = ("Size", (1070, 493), ("16", "18"), "size_pt")
    spacing = ("Line spacing", (1201, 493), ("1.3", "1.7"), "line_spacing")
    fields_of("text", both_ways(size, spacing), index=2, select=(50, 10))

    # The cells of the list: the file that "Save list" writes.
    path = list_label(check, "list")
    csv = path.with_name("list.csv")
    screen = check.open(file=path)
    screen.click(*mirrored(screen, LIST))
    time.sleep(1.0)
    screen.settle()
    first = ("the name in row 1", (131, 656), ("Ginger", "Sumac"), (1, 0))
    second = ("the name in row 2", (131, 687), ("Walnut", "Fig"), (2, 0))
    price = ("the price in row 1", (330, 656), ("111", "222"), (1, 1))
    for field, other, how, n in (both_ways(first, price)[:2] + both_ways(first, second)[2:]):
        typed_and_left(screen, field[1], field[2][n], how, other[1])
        before = csv.stat().st_mtime_ns
        screen.click(1142, 584)  # Save list
        end = time.time() + 2
        while csv.stat().st_mtime_ns == before and time.time() < end:
            time.sleep(0.05)
        time.sleep(0.15)
        row, column = field[3]
        stored_is("list", field, how, other, field[2][n], csv.read_text().splitlines()[row].split(",")[column])
    screen.close()


CHECKS = {n: globals()[f"r{n}"] for n in (*range(6, 13), 14, 15, 16, 17, *range(19, 45))}


def run_checks(argv, checks=CHECKS, kind=Check, parser=None):
    """Runs the checks that are asked for, all without numbers, and ends with 1 if one failed."""
    parser = parser or argparse.ArgumentParser(prog="real_window.py check")
    parser.add_argument("numbers", nargs="*", type=lambda n: int(n.lstrip("rR")))
    parser.add_argument("--app")
    parser.add_argument("--out", help="the folder of the pictures (default: a new temporary one)")
    options = parser.parse_intermixed_args(argv)
    options.app = options.app or str(newest_app())
    options.out = options.out or tempfile.mkdtemp(prefix="barchasb-check-")
    print(f"new: {options.app}\npictures: {options.out}", flush=True)
    failed = 0
    for number in options.numbers or checks:
        one = kind(number, options)
        began = time.time()
        try:
            checks[number](one)
        except Unsafe:
            raise
        except Exception:
            one.passed("the check ran to its end", False, traceback.format_exc()[-900:])
        finally:
            one.finish()
        for state, what, detail in one.results:
            failed += state == "FAIL"
            print(f"R{number:<3}{state}  {what}" + (f"  [{detail}]" if detail else ""))
        print(f"R{number} took {time.time() - began:.0f} s", flush=True)
    raise SystemExit(1 if failed else 0)


def main():
    commands = {"shot": shot, "check": run_checks}
    if len(sys.argv) < 2 or sys.argv[1] not in commands:
        raise SystemExit(__doc__)
    try:
        commands[sys.argv[1]](sys.argv[2:])
    except Unsafe as error:
        raise SystemExit(f"UNSAFE, nothing was done: {error}")


if __name__ == "__main__":
    main()
