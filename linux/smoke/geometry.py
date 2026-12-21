import json
import os
import subprocess
import sys
from pathlib import Path

runtime = Path(os.environ["XDG_RUNTIME_DIR"])
sys.stdout = sys.stderr = (runtime / "geometry").open("w", buffering=1)


def query(method):
    return json.loads(subprocess.check_output(["hyprctl", "-j", method]))


def window():
    focused = query("activewindow")
    if focused.get("pid") != os.getppid() or focused.get("title") != "Halves":
        raise RuntimeError("Private test window lost focus")
    return focused


(monitor,) = query("monitors")
width, height = monitor["width"], monitor["height"]
for side, edges in [
    ("Left", [0, 0, width // 2, height]),
    ("Right", [width // 2, 0, width - width // 2, height]),
    ("Up", [0, 0, width, height // 2]),
    ("Down", [0, height // 2, width, height - height // 2]),
]:
    window()
    subprocess.run(["./halves", "place", "snap", side], check=True)
    focused = window()
    actual = focused["at"] + focused["size"]
    if not focused["floating"] or any(abs(a - b) > 1 for a, b in zip(actual, edges)):
        raise RuntimeError(f"{side} expected {edges} got {actual}")
    print("pass", side, actual)
subprocess.run(["./halves", "place", "auto", "Left"], check=True)
if window()["floating"]:
    raise RuntimeError("Auto left the window floating")
print("pass native tiling")
(runtime / "placed").touch()
