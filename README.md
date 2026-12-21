# Halves

Press ⌘ and an arrow key to snap the focused window to the left, right, top, or bottom half of its display.

[Download Halves for Apple silicon](https://github.com/joedeleeuw/halves/releases/latest/download/Halves.zip) · macOS 27 or later

Unzip Halves, move it to Applications, and open it. Turn on **Halves** in **System Settings → Privacy & Security → Accessibility** so it can move and resize windows.

<img src="images/switch.png" width="112" height="52" alt="Halves menu with the keyboard selected and the split window on the right">

Click the menu bar icon and choose the split window to enable snapping. This takes over ⌘←, ⌘→, ⌘↑, and ⌘↓ in every app. Choose the keyboard to get text navigation back. Right-click the menu bar icon for **Open at Login** and **Quit Halves**.

With [Spaceman](https://github.com/anomalyco/spaceman) running, Halves floats the window you snap and leaves automatic tiling on for the others. Press ⌥⇧Space to return it to the layout if you use Spaceman’s default shortcuts.

## Build

With Xcode and Rust installed, run `./build.sh` to build, sign with an Apple Development identity, and launch a local copy in `~/Applications`.

For distribution, run `./build.sh --release <notary-profile>` with Homebrew Rust, a Developer ID Application certificate, and a saved notarytool keychain profile. The signed and notarized ZIP files go in `build/release`.
