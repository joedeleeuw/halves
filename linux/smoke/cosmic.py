import subprocess

import gi
from evdev import ecodes
from keys import PROFILES, app, exercise, keyboard, runtime

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk

ANIMATION_US = 200_000
TARGETS = {
    "Left": (8, 8, 628, 784),
    "Right": (644, 8, 628, 784),
    "Up": (8, 8, 1264, 388),
    "Down": (8, 404, 1264, 388),
}


def workspace(action):
    return subprocess.check_output(["./workspace", action], text=True).strip()


def frames():
    start = None

    def tick(widget, clock):
        nonlocal start
        if start is None:
            start = clock.get_frame_time()
        if clock.get_frame_time() - start < ANIMATION_US:
            return True
        Gtk.main_quit()
        return False

    window.add_tick_callback(tick)
    Gtk.main()
    snapshot = [
        tuple(map(int, row.split())) for row in workspace("frames").splitlines()
    ]
    active, other = sorted(snapshot, reverse=True)
    if not window.is_active() or active[0] != 1 or other[0] != 0:
        raise RuntimeError(f"Unexpected focus {snapshot}")
    return active[1:], other[1:]


def send(name, key, phase="key"):
    app["engine"](phase, "--scope", "remap", "--device", name, key)


def check_moves(output):
    app["engine"]("set-mode", "snap")
    events = output.read_loop()
    held = set()

    def move(name, combo, arrow):
        send(name, combo)
        for event in events:
            if event.type != ecodes.EV_KEY:
                continue
            key = ecodes.KEY[event.code].removeprefix("KEY_")
            if not event.value:
                held.discard(key)
                continue
            held.add(key)
            if key == arrow.upper():
                if held != {"LEFTMETA", "LEFTALT", key}:
                    raise RuntimeError(f"Wrong chord {held}")
                subprocess.run(["xdotool", "key", "Super_L+Alt_L+" + arrow], check=True)
                return frames()
        raise RuntimeError("Keyboard stopped")

    _, neighbor = frames()
    for name, modifier, _ in PROFILES:
        send(name, modifier, "keydown")
        for arrow in ("Left", "Right", "Right", "Up", "Down", "Down", "Left"):
            focused, untouched = move(name, arrow, arrow)
            if focused != TARGETS[arrow] or untouched != neighbor:
                raise RuntimeError(f"{arrow}: {focused}, neighbor {untouched}")
        send(name, modifier, "keyup")
        print("pass", name, "all halves, reversals, repeated arrows and neighbor")

    workspace("auto")
    focused, other = frames()
    if (
        subprocess.check_output(["./halves", "status"], text=True).strip()
        != "Halves auto"
    ):
        raise RuntimeError("Unexpected workspace state")
    side = "Right" if focused[0] < other[0] else "Left"
    if move(name, modifier + "+" + side, side) != (other, focused):
        raise RuntimeError("Auto did not swap tiles")
    print("pass native tile swap and workspace state")


with keyboard(runtime, nested=True) as (output, sock):
    workspace("snap")
    windows = [Gtk.Window() for _ in range(2)]
    for window in windows:
        window.set_default_size(480, 300)
        window.show_all()
    window.connect("focus-in-event", lambda *_: Gtk.main_quit())
    Gtk.main()
    exercise(output, sock)
    check_moves(output)
