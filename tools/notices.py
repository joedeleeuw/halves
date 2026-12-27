import json
import subprocess
import sys
from pathlib import Path


def notice(component, license_path):
    print(component, license_path.read_text().strip(), "", sep="\n\n")


packages = json.load(sys.stdin)["packages"]
rust = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
notice("Blood runtime", Path("tiling/LICENSE-Blood"))
notice("Rust standard library", rust / "LICENSE-MIT")
rune = next(pkg for pkg in packages if pkg["name"] == "rune")
root = Path(rune["manifest_path"]).parents[2]
notice("Rune and procwatch", root / "LICENSE")
notice("Rune SVG", root / "crates/rune-svg/LICENSE-BSD-3-CLAUSE")
notice("Inter", root / "crates/rune-text-fonts/assets/Inter-LICENSE.txt")
print("Unicode Character Database 17.0.0\nCopyright © 1991-2025 Unicode, Inc.\n")

for pkg in packages:
    if pkg["source"] and pkg["source"].startswith("registry+"):
        folder = Path(pkg["manifest_path"]).parent
        if pkg["name"] == "unicode-ident":
            notice("Unicode License v3", folder / "LICENSE-UNICODE")
        license_path, = folder.glob("LICENSE-MIT*")
        notice(f"{pkg['name']} {pkg['version']}", license_path)
