# Halves

Use ⌘←, ⌘→, ⌘↑ and ⌘↓ to place the focused window on the left, right, top or bottom of the display.

## Mac

Open Halves on Apple silicon with macOS 27 or later. On first launch, a guide opens beside System Settings. Drag the Halves icon from the guide into the app list, or select Halves if it’s already there. Approve window control in macOS. On macOS 27.3 and 27.4, the pane is called **System & App Protection Override**. The guide closes when access is granted.

Right-click the Halves menu bar icon and choose **Allow Accessibility Access…** to reopen the guide. Click the menu bar icon to pick a mode. Right-click for the same choices by name, **Open at Login** and **Quit Halves**.

- **Keyboard** gives ⌘ and the arrows back to your apps.
- **Snap** moves just the focused window. This is the default.
- **Auto** tiles ordinary resizable windows on each display. Snap one left and the next window opens on the right. A third splits the right side. Drag a window out to float it, then snap it to rejoin. Resize a shared edge to adjust the split.

Run one automatic tiler at a time. Auto uses the macOS Accessibility API and the private `_AXUIElementGetWindow` symbol to match windows on the visible desktop.

Blood runs Snap and Auto, including layouts for each display and Space, shared edges and window size limits. Rune handles the menu bar and panel. Cargo builds the tiling engine as a static library with the Blood version pinned in `tiling/package.blood`.

With Xcode, Rust and [Blood](https://github.com/anomalyco/blood#get-started) installed, `./build.sh` signs with an Apple Development identity and opens the app in `~/Applications`. Run `cargo build --release --locked && smoke/run.sh` with Halves quit and the terminal granted Accessibility. The smoke limits placement to its own temporary windows.

Use `./build.sh --release <notary-profile>` with Homebrew Rust, a Developer ID Application certificate and a saved notarytool profile to produce a notarized app and ZIP in `build/release`.

## Linux

Run `./linux/install` as your desktop user in a Wayland session on x86-64 COSMIC or Hyprland 0.57. The installer needs Python 3, systemd user services, keyboard read access and permission to write to `/dev/uinput`. COSMIC also needs curl, a C compiler, pkg-config, wayland-scanner, Wayland client headers and wayland-protocols.

Halves installs a checksum-verified [xremap](https://github.com/xremap/xremap) binary under `~/.local/share/halves`. It saves and disables Toshy startup entries. Run `halves restore` to stop Halves and restore the previous services and login entries.

Use the Command key on Apple and Adv360 Pro keyboards, or Alt on a PC keyboard. Copy and paste use Ctrl+C and Ctrl+V in desktop apps and Ctrl+Shift+C and Ctrl+Shift+V in terminals. Physical Ctrl+C still interrupts a terminal command.

| Command | What changes |
| --- | --- |
| `halves status` | Shows the current mode, including the live tiling state of visible COSMIC workspaces. |
| `halves keyboard` | Restores Mac-style line and document navigation. Other keyboard shortcuts stay active. |
| `halves snap` | Floats and sizes the selected window on Hyprland. Sets visible COSMIC workspaces to floating. Each Command+arrow chooses one half, even after another snap. |
| `halves auto` | Returns the selected window to Hyprland tiling on the next Command+arrow. Enables tiling on visible COSMIC workspaces. Arrows move tiles using the desktop's layout. |

On COSMIC, bind Super+Alt+each arrow to the corresponding Move action. Halves follows the focused window's workspace. In floating mode it resets the previous snap with a maximize request immediately before Move. Tiled workspaces use Move directly. Halves leaves workspace settings alone at login.

On COSMIC, Halves enables input commands on xremap's user-only socket so it can send Move while Command is held.

The Linux smokes use a private virtual keyboard with exclusive output capture. Set `PYTHON` to a Python interpreter with evdev and run `linux/smoke/run` (requires GTK 3 and PyGObject) and `linux/smoke/terminal` (COSMIC Terminal or foot). On COSMIC, `linux/smoke/cosmic` checks window positions and native tiling in a separate desktop using Xvfb, xdotool and the system Python with evdev and PyGObject. On Hyprland, `linux/smoke/hypr` checks terminal shortcuts and geometry in a separate nested session.
