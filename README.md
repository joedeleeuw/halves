# Halves

Press ⌘ and an arrow key to move the current window to that half of the screen.

[Download for Mac](https://github.com/joedeleeuw/halves/releases/latest/download/Halves.zip) · [Download for Linux](https://github.com/joedeleeuw/halves/releases/latest/download/Halves-linux-x86_64.tar.gz)

## Mac

Requires Apple silicon and macOS 27 or later. Unzip the download, move Halves to Applications and open it.

The first time you open Halves, a guide appears next to System Settings. Drag Halves into the list or select it if it’s already there, then allow it to move and resize windows. On macOS 27.3 and 27.4, Apple calls this **System & App Protection Override**.

Halves starts in Snap. Click the menu bar icon to switch modes.

| Mode | What happens |
| --- | --- |
| Snap | ⌘← moves the window to the left half. ⌘→, ⌘↑ and ⌘↓ work the same way. Other windows stay put. |
| Auto | Snap a window to the left. The next window opens on the right. A third splits the right side. |
| Keyboard | ⌘ and the arrow keys move the cursor through text again. |

In Snap, two windows can overlap. In Auto, drag the edge between two windows to resize both. Drag a window out to float it and snap it again to put it back. Quit other automatic tilers before using Auto.

Right-click the menu bar icon for **Open at Login** and **Quit Halves**. If you still need to grant access, **Allow Accessibility Access…** reopens the guide.

## Linux

Requires x86-64, Wayland and either COSMIC or Hyprland 0.57. Use Command on an Apple or Adv360 Pro keyboard and Alt on a PC keyboard.

Extract the download and run `./linux/install` as your desktop user. The installer verifies the [xremap](https://github.com/xremap/xremap) checksum, installs it in `~/.local/share/halves` and disables Toshy at startup. Run `halves restore` to stop Halves and restore the previous services and login entries.

| Command | What it does |
| --- | --- |
| `halves status` | Shows the current mode and the tiling state of visible COSMIC workspaces. |
| `halves snap` | Floats the selected window on Hyprland. Sets visible COSMIC workspaces to floating. |
| `halves auto` | Returns the selected window to Hyprland tiling on the next Command + arrow. Enables tiling on visible COSMIC workspaces. |
| `halves keyboard` | Restores text navigation and keeps the other Mac shortcuts. |

On COSMIC, bind Super + Alt + each arrow to the corresponding Move action. In Snap, each press selects a half. In Auto, the arrows move tiles.

<details>
<summary>Linux requirements and shortcuts</summary>

You need Python 3, systemd user services, keyboard read access and write access to `/dev/uinput`. COSMIC also needs curl, a C compiler, pkg-config, wayland-scanner, Wayland client headers and wayland-protocols.

Command+C and Command+V send Ctrl+C and Ctrl+V in apps and Ctrl+Shift+C and Ctrl+Shift+V in terminals. Physical Ctrl+C still interrupts a command.

On COSMIC, Halves follows the focused window’s workspace. In floating mode, each snap resets the previous split with a maximize request before Move. Halves sends Move through xremap’s user-only socket and leaves workspace settings alone at login.

</details>

## Build

The Mac app uses [Rune](https://github.com/anomalyco/rune) for the menu bar and panels. [Blood](https://github.com/anomalyco/blood#get-started) handles Snap and Auto across displays and Spaces. Cargo builds the tiling library with the compiler pinned in `tiling/package.blood`. Auto uses macOS Accessibility and the private `_AXUIElementGetWindow` symbol to identify windows.

Install Xcode, Rust, Blood and an Apple Development certificate. Run `./build.sh` to build, sign and open Halves in `~/Applications`.

<details>
<summary>Run the window and keyboard checks</summary>

On Mac, quit Halves and give your terminal Accessibility access. The checks only move temporary windows.

```sh
cargo build --release --locked
smoke/run.sh
```

The Linux checks use a private virtual keyboard and require `PYTHON` to point to an interpreter with evdev. Run `linux/smoke/run` with GTK 3 and PyGObject and `linux/smoke/terminal` with COSMIC Terminal or foot.

For a separate desktop session, run `linux/smoke/cosmic` with Xvfb, xdotool and system Python with evdev, or `linux/smoke/hypr` on Hyprland.

</details>

## Release

Start with a clean checkout, Homebrew Rust, a Developer ID Application certificate and a saved notarytool profile. Set `NOTARY_PROFILE` to the profile name.

```sh
./build.sh --release "$NOTARY_PROFILE"
./release.sh
```

The first command signs and notarizes the Mac app. The second verifies it and packages the Linux installer. Both downloads are in `build/release`.

To publish, install [pilot](https://go.marshaller.app/pilot/install.sh) with Node 24 or later. Run `pilot login` once on this Mac and click Connect in the browser.

Push the release commit. Run `pilot release` to preview the files from `./release.sh`. Save your notes in `build/notes.md` and run `pilot release production --notes build/notes.md`. To package and publish in one step, run `./release.sh --publish build/notes.md`.

`pilot` uploads the Mac and Linux files from this Mac. Mobile Release Party checks the uploads, tags the commit with the version from `Info.plist` and publishes the GitHub release. Each release includes versioned and fixed download names and `SHA256SUMS`.
