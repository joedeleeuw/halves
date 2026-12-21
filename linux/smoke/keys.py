import json
import os
import runpy
import subprocess
import sys
import tempfile
from contextlib import closing, contextmanager
from pathlib import Path

import evdev
from evdev import ecodes

os.chdir(Path(__file__).resolve().parents[1])
app = runpy.run_path("halves")
wm = app["desktop"]()
runtime = app["RUNTIME"]
label = "Halves Smoke " + str(os.getpid())
terminal = sys.argv[1:] == ["terminal"]
PROFILES = [
    ("Magic Keyboard", "Super_L", "Alt_L"),
    ("Adv360 Pro Keyboard", "Super_L", "Alt_L"),
    ("Logitech USB Receiver", "Alt_L", "Super_L"),
]


def output_device():
    subprocess.run(["udevadm", "settle"], check=True)
    for folder in Path("/sys/class/input").glob("event*"):
        if (folder / "device/name").read_text().strip() == label:
            output = evdev.InputDevice("/dev/input/" + folder.name)
            if output.name != label:
                raise RuntimeError("Wrong device")
            output.grab()
            return output
    raise RuntimeError("Missing private device")


def exercise(output, socket):
    failures = []

    def command(*args):
        return subprocess.check_output(
            ["./xremap", "--socket", socket, *args], text=True
        ).strip()

    def chord(combo, expected):
        command("key", "--scope", "remap", "--device", name, combo)
        pressed = set()
        emitted = []
        for event in output.read():
            if event.type != ecodes.EV_KEY:
                continue
            key = ecodes.KEY[event.code].removeprefix("KEY_")
            if event.value == 1:
                pressed.add(key)
                if key not in modifiers:
                    emitted.append(pressed.copy())
            else:
                pressed.discard(key)
        if pressed or emitted != [set(expected.split())]:
            failures.append(
                f"{combo} expected {expected}, emitted {emitted}, held {pressed}"
            )

    modifiers = {
        side + key
        for side in ("LEFT", "RIGHT")
        for key in ("ALT", "CTRL", "SHIFT", "META")
    }
    for name, cmd, opt in PROFILES:
        command("set-mode", "keyboard")
        chord(cmd + "+C", "RIGHTCTRL LEFTSHIFT C" if terminal else "RIGHTCTRL C")
        chord(cmd + "+V", "RIGHTCTRL LEFTSHIFT V" if terminal else "RIGHTCTRL V")
        chord(cmd + "+Left", "HOME")
        chord(cmd + "+Right", "END")
        chord(
            cmd + "+Shift+Right", "RIGHTCTRL PAGEDOWN" if terminal else "LEFTSHIFT END"
        )
        chord(opt + "+Left", "LEFTCTRL LEFT")
        chord(cmd + "+Space", "LEFTMETA SPACE")
        chord(cmd + "+Tab", "LEFTALT TAB")
        if terminal:
            chord("Ctrl_L+C", "LEFTCTRL C")
            chord(cmd + "+K", "RIGHTCTRL L")
            if wm == "hypr":
                chord("Ctrl_L+" + opt + "+2", "LEFTMETA LEFTALT 2")
        else:
            chord("Ctrl_L+A", "HOME")
            chord(cmd + "+Q", "LEFTMETA Q")
    if failures:
        raise RuntimeError("\n".join(dict.fromkeys(failures)))
    print(
        "pass",
        wm,
        "terminal" if terminal else "desktop",
        "on",
        len(app["APPLE"]),
        "keyboard profiles",
    )


@contextmanager
def keyboard(folder, *, nested=False):
    config = app["config"](wm, "keyboard")
    if nested:
        if runtime != Path.home() / "run" or wm != "cosmic":
            raise RuntimeError("Expected the isolated COSMIC desktop")
        sock = app["SOCKET"]
    else:
        sock = folder / "probe.sock"
        config["ipc"] = {"socket": str(sock), "inject": True}
    config_file = folder / "keys.yml"
    config_file.write_text(json.dumps(config))
    runner = subprocess.Popen(
        [
            "./xremap",
            "--desktop",
            wm,
            "--device",
            label + " Source",
            "--watch=device",
            "--output-device-name",
            label,
            "--no-window-logging",
            "--allow-launch",
            "true" if nested else "false",
            config_file,
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    try:
        for line in runner.stdout:
            if "No device was selected" in line:
                break
        else:
            raise RuntimeError("Private instance failed to start")
        with closing(output_device()) as device:
            yield device, sock
    finally:
        runner.terminate()
        runner.wait()


if __name__ == "__main__":
    with (
        tempfile.TemporaryDirectory(dir=runtime) as temp,
        keyboard(Path(temp)) as (device, sock),
    ):
        exercise(device, sock)
