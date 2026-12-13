<p align="center">
  <img src="docs/branding/kiekje-icon-720.png" width="88" alt="Kiekje logo" />
</p>

<h1 align="center">Kiekje</h1>

**Kiekje** *(noun)*
/ˈkik.jə/, *Dutch slang, "a quick snapshot or photo."*

A screenshot tray app for Linux. Kiekje grabs the screen the moment you trigger it, shows that frozen frame so you can pick the part you want, then copies it, saves it and keeps it in a gallery. It targets KDE Plasma and Hyprland (Omarchy) on Wayland.

<p align="center">
  <img src="https://shieldcn.dev/github/remcostoeten/kiekje/ci.svg?font=jetbrains-mono" alt="CI" />
  <img src="https://shieldcn.dev/github/remcostoeten/kiekje/license.svg?font=jetbrains-mono" alt="license" />
  <img src="https://shieldcn.dev/badge/core-Rust-black.svg?font=jetbrains-mono&logo=rust" alt="core: Rust" />
  <img src="https://shieldcn.dev/badge/toolkit-GTK%204-black.svg?font=jetbrains-mono" alt="toolkit: GTK 4" />
  <img src="https://shieldcn.dev/badge/display-Wayland-black.svg?font=jetbrains-mono" alt="display: Wayland" />
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/remcostoeten/kiekje/v0.1.0-alpha.14/landing/public/shots/editor.webp" width="100%" alt="The Kiekje annotation editor with the tool palette at the top and a capture of code below it, marked up with a box, an arrow, text, two numbered steps and a pixelated line." />
</p>

> [!WARNING]
> Kiekje is pre-release and ships alphas only. Most of it has been tested in virtual machines and headless sessions. On real hardware, one KDE Plasma machine has run it in normal use, and its log is summarised in the [lab results](https://remcostoeten.github.io/kiekje/project/lab-results#normal-use-on-plasma). That log is not a test run. Test runs on real hardware with Omarchy, Plasma and GNOME are still open and tracked in [issue #41](https://github.com/remcostoeten/kiekje/issues/41).

## Supported

Status legend: **Lab tested** means it passed in a VM or headless session. **Unit tested** means the logic has tests but nobody has seen it on a desktop. **Seen in use** means the [log of normal use](https://remcostoeten.github.io/kiekje/project/lab-results#normal-use-on-plasma) on one Plasma machine shows it working, which is weaker than a test run. **Plasma session** means it passed in a [full headless Plasma 6.8.2 session](https://remcostoeten.github.io/kiekje/project/lab-results#full-plasma-session-headless). **Unverified** means the code path exists but has not run on that desktop yet.

### Desktops

| Desktop | Capture backend | Overlay | Global shortcuts | Status |
| --- | --- | --- | --- | --- |
| KDE Plasma 6, Wayland | KWin `ScreenShot2` over D-Bus, then the Screenshot portal | layer-shell | GlobalShortcuts portal, kglobalaccel | Lab tested on Plasma 6.7.5 and 6.8.4 in a VM. Seen in use on one physical machine with Plasma 6.7.5 and 6.8.2 |
| Hyprland, Omarchy | `ext-image-copy-capture`, then `wlr-screencopy` | layer-shell | managed `hyprland.conf` include, GlobalShortcuts portal | Lab tested on Hyprland 0.56.2 and 0.57.2 in a VM. Omarchy unverified |
| Sway and other wlroots compositors | `ext-image-copy-capture`, then `wlr-screencopy` | layer-shell | GlobalShortcuts portal where the portal offers it | Lab tested on headless sway 1.9 and 1.12 |
| GNOME, Wayland | xdg-desktop-portal Screenshot | fullscreen window | GlobalShortcuts portal | Lab tested on GNOME 50.5 in a VM. Shortcut keys and overlay focus unverified |
| KDE Plasma, X11 | KWin `ScreenShot2` | fullscreen window | kglobalaccel | Unverified |

The backend is picked at runtime from the Wayland registry, D-Bus names and portal versions, never from which binaries are installed. Run `kiekje doctor` to see what your session supports.

### Distributions

The release binary links gtk4-layer-shell statically. CI installs and starts it on every distribution below before a release ships.

| Distribution | x86_64 | aarch64 | Styling |
| --- | --- | --- | --- |
| Arch Linux | yes | not built | full |
| Fedora | yes | yes | full |
| openSUSE Tumbleweed | yes | not built | full |
| Debian 13 | yes | yes | full |
| Ubuntu 25.10 | yes | not built | full |
| Ubuntu 24.04 | yes | yes | full |

Linux Mint 22 shares Ubuntu 24.04's GTK 4.14 and behaves the same, but is not in CI. Started in CI means the binary launches and opens its surfaces. It does not mean a desktop was clicked through on that distribution.

### Packages

| Format | Architectures | Status |
| --- | --- | --- |
| Tarball with `install.sh` | x86_64, aarch64 | Attached to each release |
| `.deb` | x86_64, aarch64 | Attached to each release |
| `.rpm` | x86_64, aarch64 | Attached to each release |
| AUR `kiekje`, `kiekje-bin` | x86_64 | Published from every tagged release |
| Flatpak bundle | x86_64 | Attached to each release, not on Flathub. Unverified on desktops |
| Nix flake | x86_64, aarch64 | `nix profile install github:remcostoeten/kiekje` |
| From source with Cargo | any | Works |

## Not supported

| What | Status | Notes |
| --- | --- | --- |
| X11 capture backend | On hold | Pure X11 sessions other than Plasma have no capture path. `doctor` reports it as unavailable. |
| KWin ScreenShot2 and the Hyprland protocols from the Flatpak | Not yet | The sandboxed build uses the portals for capture and global shortcuts. It has no network permission and no Tesseract, so uploads, the update check and text capture do not work in it. |
| macOS, Windows | Not planned | Kiekje is Linux only. |
| Window capture on GNOME, Sway and X11 | Not built | Window capture needs the compositor to report where its windows are, which only Plasma 6 and Hyprland do. Elsewhere the tray item and shortcut are disabled, `kiekje capture window` exits with an error and `doctor` lists it as unavailable. |
| Test runs on real hardware | Open | One Plasma machine runs Kiekje in normal use. No test run on physical machines with Omarchy, Plasma or GNOME yet. See [issue #41](https://github.com/remcostoeten/kiekje/issues/41). |

## Features

### Capture

| Feature | Details | Status |
| --- | --- | --- |
| Frozen-frame selection | The screen is grabbed at trigger time; you select on that still image | Lab tested. Seen in use on Plasma |
| Region capture | Drag to select. The inline editor opens, and Enter copies and saves. With `after_selection = "finish"` letting go does that | Lab tested. Seen in use on Plasma |
| Full screen | Every monitor, stitched into one image | Lab tested. Seen in use on Plasma through the portal, from the edge dock |
| Window capture | `kiekje capture window`, the tray or its own shortcut opens the overlay in window mode: the window under the pointer lights up and a click or Enter takes it. It crops the frozen frame, so anything on top of the window is in the capture | Plasma session. Hyprland unverified |
| Repeat last region | Crops the last selected area again without the overlay | Lab tested on sway. Plasma session |
| Copy text | `kiekje capture text`, the tray, its own shortcut or Text in the overlay reads the region with Tesseract on this computer and copies the text. Needs `libtesseract.so.5` and language data | Seen in use on Plasma, from the region overlay, the tray and the edge dock. Its own shortcut is unverified |
| Delay | `--delay` up to 60 seconds | Lab tested on sway. Plasma session, with Escape cancelling the countdown |
| Multi-monitor | Selections can cross monitors and mixed scales, cropped at native resolution | Lab tested on Plasma, sway, Hyprland |
| Fractional scaling and rotation | Mapped back to physical pixels | Lab tested on sway and Hyprland virtual outputs. Plasma session at 5760x3240 and scale 1.5, rotation not run there |
| Window snapping | The window under the pointer lights up; click to take it | Plasma session. Hyprland unverified |
| Pixel loupe | Magnifier with position and hex colour under the pointer | Plasma session |
| Colour picker | C copies the hex colour; picked colours are listed in the gallery | Plasma session |
| Hint bar | Lists the overlay keys; `?` hides it | Lab tested on sway |
| Monitor unplug | Disconnecting a monitor during a selection closes the overlay and cancels the capture with one notification; nothing is saved | Plasma session, by disabling an output |
| Headless capture | `kiekje capture fullscreen --output PATH` and `kiekje capture window --id ID --output PATH` write one file with nothing on screen; `--crop` keeps part of it. `kiekje windows` lists the ids. Window capture and the list work on Plasma only | Run on Plasma 6 on a physical machine |
| Edge dock | Off by default. Five capture and record buttons slide out of a chosen screen corner. Needs layer shell: Plasma, Hyprland or Sway | Plasma: Capture every screen, Capture region and Copy text from region seen in use. Up to 0.1.0-alpha.14, Record screen fails on a screen wider than 2560 pixels and the GIF button makes no GIF. Both are fixed after it. Plasma session: all five buttons. Hyprland and Sway unverified |

### Annotation

| Feature | Details | Status |
| --- | --- | --- |
| Inline editor | Draw on the selection right on the overlay, Spectacle style, with Accept, Cancel, Save, Save as and Copy | Lab tested on sway |
| Editor window | Opens from the gallery or straight after a capture | Lab tested on sway |
| Tools | Select, box, ellipse, arrow, line, pen, marker, numbered steps, text, check, cross, emoji, pixelate, crop | Lab tested on sway. Emoji search, turning a shape and multi-selection were tried on Plasma 6 for 0.1.0-alpha.8, stamp drawing in a headless render |
| Styling | 7 colours, size slider (1 to 24 px), opacity slider (10 to 100%), remembered between editors | Lab tested on sway |
| Edit shapes | Move, resize, nudge, restyle and delete placed shapes | Lab tested on sway |
| Right-click menu | Every tool, line size, undo, redo and delete | Lab tested on sway; the style menu is lab tested on Xvfb and in the Plasma session |
| Rebindable keys | Every tool and thinner or thicker lines, set in Settings, Shortcuts, Drawing keys | Lab tested on sway |
| Undo and redo | Every change is one undoable step | Unit tested |
| Non-destructive | Saving an edit writes a new `-edited` file; the original stays | Lab tested on sway |

### Output and library

| Feature | Details | Status |
| --- | --- | --- |
| Clipboard | PNG on the clipboard, also from the background daemon on Plasma | Lab tested. Seen in use on Plasma |
| Save to disk | PNG or JPEG in `~/Pictures/Kiekje`, exclusive create, never overwrites | Lab tested. Seen in use on Plasma |
| Unsaved captures | With saving off, captures go to `~/.cache/kiekje/unsaved`, show an Unsaved badge, and Keep moves one to the folder. Pruned after 7 days | Plasma session for the badge, the filter and Keep. Pruning is unit tested |
| Filename templates | e.g. `kiekje-{mode}-{date}-{time}`, live preview in Settings | Unit and lab tested |
| Pin on screen | Keep a capture floating above other windows; drag, scroll to zoom | Plasma session, opened from the overlay and the command line. Hyprland unverified |
| Drag out | Drag a capture from the gallery, or <kbd>Ctrl</kbd>+drag a pin, into another app | Lab tested on headless KWin, unverified on Hyprland and GNOME |
| Notifications | With the image, Open and Show in folder actions | Lab tested |
| Capture sound | Sound theme shutter or the bundled one, needs the GStreamer base plugins | Lab tested |
| Gallery | Grid and list views, search, sorting, and filters for kind, period, dimensions, file size, annotated and unsaved | Unit tested. Kind and Unsaved run in the Plasma session |
| File actions | Open, show in folder, copy image, copy path, trash, remove, edit, pin, rename | Lab tested on sway |
| Screen recording | `kiekje record`, Record screen in the tray menu or the capture menu. The desktop's ScreenCast picker chooses a screen or window; running it again stops and saves WebM (VP8), or MP4 (H.264) with `[recording] format = "mp4"`, to `~/Videos/Kiekje`. `kiekje record pause` and `resume` leave a span out. Needs the GStreamer PipeWire plugin and the good plugins; `doctor` says what is missing | Pipeline lab tested. Up to 0.1.0-alpha.14 it fails on a screen or window wider than 2560 pixels: on a 3840x2160 screen the 3 recordings without a region that were not cancelled all failed. Fixed after it. Plasma session through the real portal: a 1920x1080 and a 5760x3240 screen, WebM and MP4 with x264. VA-API encoding is unverified |
| Region recording | Video or GIF mode on the overlay, or Record in the inline editor, records the selected region of one screen | Seen in use on Plasma, 11 recordings saved. Hyprland, Sway and GNOME unverified |
| Recording countdown and cancel | Three seconds before a recording starts. On Plasma, Escape pressed twice or held cancels a running recording | Cancelling in the countdown and with Escape seen in use on Plasma |
| Recording audio | System audio on by default, the microphone optional, mixed into one track | Plasma session: a test tone is present for the whole length. Up to 0.1.0-alpha.15 an MP4 of a still screen loses its sound after about 2 seconds. The microphone is unverified |
| GIF export | Ctrl+G on a recording, Export GIF on its notification, or GIF mode on the overlay | Plasma session, from GIF mode and the edge dock |
| Upload | Off by default. When on, Upload and copy link (Ctrl+U) in the gallery sends the file to [Litterbox](https://litterbox.catbox.moe), where the link expires after 1, 12, 24 or 72 hours, or to a host imported as a ShareX `.sxcu` uploader with its token in the keyring, and copies the link | Litterbox run live right after a capture in the Plasma session, and from the gallery in the Xvfb harness; custom uploaders tested against a local server with GNOME Keyring; KWallet untested |
| Missing files | Detects moved or deleted files and lets you relink them | Lab tested on sway. Detection in the Plasma session |
| Large libraries | Thumbnails load only for visible items; 10,000 captures tested | Lab tested on sway |

### App

| Feature | Details | Status |
| --- | --- | --- |
| Tray | Styled popover on left click, native menu on right click | Lab tested on Plasma. Icon and native menu captures seen in use on Plasma. Waybar and GNOME unverified |
| Global shortcuts | Print for a region, Shift+Print for every screen, and window, text and record shortcuts without a default key, rebindable with a recorder | Lab tested on Plasma and Hyprland. Region key seen in use on Plasma. A window capture from its shortcut is unverified |
| Settings | Capture, Shortcuts, Saving, General, Doctor and About pages | Lab tested on sway |
| Start at login | Toggle in Settings | Plasma session: the autostart entry is written. A real login is unverified |
| Doctor | Reports what the session supports and how to fix the rest | Lab tested |
| Update check | Off by default. When on, asks GitHub for a newer release at startup and at most once a day, with one notification per new version. Check now on the About page works either way | Finding a newer release seen in use once. Check now run in the Plasma session. The notification is unverified |
| Clipboard manager notice | Settings and `kiekje doctor` say whether a clipboard manager such as Klipper, GPaste, CopyQ or cliphist is running. Without one, copied captures are lost when Kiekje quits | Plasma session, with Klipper |
| Danger zone | Reset settings, clear gallery, colours or thumbnails, with a two-click guard | Lab tested on sway |
| Single instance | CLI commands talk to the running daemon over D-Bus | Lab tested |

## Keys

### Overlay, before selecting

| Key | Action |
| --- | --- |
| Drag | Select a region |
| Click | Take the window under the pointer (Plasma 6, Hyprland) |
| F | Take the monitor under the pointer |
| W, Enter | Take the hovered window |
| Shift+R | Take the last region |
| D, or a tool key | Start drawing first, pick the region afterwards with S |
| 1, 2, 3, 4 | Screenshot, Video, GIF or Text mode. G cycles them |
| Z | Show or hide the loupe |
| C | Copy the colour under the pointer |
| ? | Show or hide the hint bar |
| Esc | Cancel |

### Overlay, window capture

| Key | Action |
| --- | --- |
| Click | Take the window under the pointer |
| Enter, W | Take the hovered window |
| ? | Show or hide the hint bar |
| Esc | Cancel |

### Inline editor

| Key | Action |
| --- | --- |
| Enter | Accept: copy and save |
| Esc | Cancel |
| Ctrl+C | Copy only |
| Ctrl+S | Save only |
| Ctrl+Shift+S | Save as |
| Ctrl+R | Record the region |
| Ctrl+Shift+R | Record the region as a GIF |
| Ctrl+T | Copy the text in the region |
| Arrows | Move the region |
| Ctrl+Arrows | Resize the region |
| Ctrl+Z | Undo |
| Ctrl+Shift+Z, Ctrl+Y | Redo |
| Shift while drawing | Straight line at 45 degree steps (line, arrow, pen), square or circle (box, ellipse) |

### Drawing tools (defaults, rebindable)

| Key | Tool |
| --- | --- |
| V | Select |
| R | Box |
| E | Ellipse |
| A | Arrow |
| L | Line |
| P | Pen |
| M | Marker |
| N | Numbered step |
| T | Text |
| Y | Check |
| U | Cross |
| I | Emoji |
| X | Pixelate |
| C | Crop (editor window) |
| [ and ] | Thinner and thicker lines |

## Commands

| Command | What it does |
| --- | --- |
| `kiekje daemon` | Start the background instance with the tray |
| `kiekje capture [region]` | Freeze the screen and select an area (default) |
| `kiekje capture fullscreen` | Capture every screen |
| `kiekje capture window` | Freeze the screen and pick a window (Plasma 6, Hyprland) |
| `kiekje capture repeat` | Capture the last region again |
| `kiekje capture text` | Select a region and copy the text in it (needs Tesseract) |
| `kiekje capture ... --delay <s>` | Wait before grabbing the frame |
| `kiekje capture ... --edit` | Annotate before copying and saving |
| `kiekje capture ... --no-save` | Copy only |
| `kiekje capture fullscreen --output <path>` | Write every screen to a new file, with nothing on screen |
| `kiekje capture window --id <id> --output <path>` | Write one window to a new file (Plasma only) |
| `kiekje windows` | List the open windows with their ids (Plasma only) |
| `kiekje menu` | Open or close the capture menu |
| `kiekje gallery` | Open the gallery |
| `kiekje settings` | Open settings |
| `kiekje pin <path>` | Keep an image on screen above other windows |
| `kiekje record` | Start recording the screen, or stop and save the recording |
| `kiekje doctor` | Report what this session supports |
| `kiekje install-desktop-file` | Register the launcher entry, required on KDE |
| `kiekje quit` | Stop the running instance |
| `kiekje help`, `kiekje version` | Help and version |

## Install

### Arch Linux (AUR)

```bash
yay -S kiekje-bin
```

`kiekje-bin` installs the release binary. `yay -S kiekje` builds the same version from source.

### One line

```bash
curl -fsSL https://raw.githubusercontent.com/remcostoeten/kiekje/master/get.sh | bash
```

It picks the `.deb`, `.rpm` or tarball for your system from the newest release, checks it against `SHA256SUMS` and installs it with sudo. Setting `KIEKJE_VERSION` to a release tag pins that release, `KIEKJE_FORMAT=tarball` skips the native package.

### Release packages

Download from [Releases](https://github.com/remcostoeten/kiekje/releases). Each release has x86_64 and aarch64 builds.

```bash
sudo apt install ./kiekje_VERSION-1_amd64.deb                              # Ubuntu, Debian, Mint
sudo dnf install ./kiekje-VERSION-1.x86_64.rpm                             # Fedora
sudo zypper install --allow-unsigned-rpm ./kiekje-VERSION-1.x86_64.rpm     # openSUSE
```

The tarball works anywhere else:

```bash
tar -xzf kiekje-VERSION-x86_64-linux.tar.gz
cd kiekje-VERSION-x86_64-linux
sudo packaging/install.sh ./kiekje
```

### Flatpak

Download `kiekje.flatpak` from the [latest release](https://github.com/remcostoeten/kiekje/releases/latest), then run:

```bash
flatpak install --user ./kiekje.flatpak
```

The Flatpak uses the desktop portals for capture and global shortcuts.

### Nix

```bash
nix profile install github:remcostoeten/kiekje
```

This needs the `nix-command` and `flakes` experimental features. Without them, add `--extra-experimental-features 'nix-command flakes'`.

### From source

```bash
sudo pacman -S --needed rust gtk4 gtk4-layer-shell
git clone https://github.com/remcostoeten/kiekje.git
cd kiekje
cargo install --path . --locked
kiekje install-desktop-file
```

Other distributions need GTK 4.14 or newer and gtk4-layer-shell 1.1. [.github/workflows/ci.yml](.github/workflows/ci.yml) shows how to build gtk4-layer-shell from source.

## Getting started

1. Run `kiekje daemon`, or turn on Start Kiekje at login in Settings.
2. On KDE, run `kiekje install-desktop-file` once. KWin only allows screenshots from an app with a desktop file.
3. On Hyprland, add the `source` line that `kiekje doctor` prints to your `hyprland.conf` so the Print binds load.
4. Press Print, drag, and press Enter. The region is on your clipboard and in `~/Pictures/Kiekje`.

Settings live in `~/.config/kiekje/config.toml`. The inline editor opens after every selection by default. Set `[capture] after_selection = "finish"` to copy and save as soon as you let go.

Set `[saving] enabled = false`, or switch off Save captures to the folder in Settings, to only copy captures. Each one still lands in the gallery as Unsaved, kept in `~/.cache/kiekje/unsaved` for `keep_unsaved_days` (7 by default) and deleted at the first start after that. Keep in the gallery moves it to the capture folder. The editor's Save and Save as always write to the folder.

## Privacy

**Kiekje makes no network requests unless you ask for them.** There are no analytics. The update check is off by default. When you turn it on in Settings, General, or press Check now on the About page, Kiekje sends one request to `api.github.com` for the list of Kiekje releases. The request carries a `kiekje/<version>` user agent and nothing else about you or your captures.

Uploading is off by default too. With Upload and copy links on in Settings, General, Upload and copy link sends the one file you picked as `capture.<extension>`, so the file name stays on your machine, to `litterbox.catbox.moe` or to the host of a `.sxcu` uploader you imported. Anyone with the link can open the file. Litterbox deletes it after the chosen expiry and Kiekje can't delete it earlier.

| Data | Location |
| --- | --- |
| Captures | `~/Pictures/Kiekje` (configurable) |
| Recordings | `~/Videos/Kiekje` |
| Settings | `$XDG_CONFIG_HOME/kiekje` |
| Gallery index | `$XDG_DATA_HOME/kiekje` |
| Thumbnails, unsaved captures | `$XDG_CACHE_HOME/kiekje` |
| Last update check | `$XDG_DATA_HOME/kiekje/update-check.toml` |

The guarantee stops at your desktop: a copied image sits on the clipboard where other apps can read it, and notifications, the screenshot portal and the tray go through your desktop's own services.

## Development

Needs Rust 1.85 or newer (edition 2024), GTK 4.14 and gtk4-layer-shell 1.1.

```bash
cargo build                                                                     # debug build
cargo run -- doctor                                                             # what this session supports
cargo test                                                                      # unit tests
cargo fmt --all && cargo clippy --all-targets --all-features -- -D warnings     # what CI checks
```

The documentation site is at [remcostoeten.github.io/kiekje](https://remcostoeten.github.io/kiekje/) and lives in [docs/](docs/). Architecture, capability matrix and phases are in [docs/project/proposal.md](docs/project/proposal.md). Layout, rules and code style are in [AGENTS.md](AGENTS.md). See [CONTRIBUTING.md](.github/CONTRIBUTING.md) for pull requests and [SECURITY.md](.github/SECURITY.md) to report a vulnerability.

<br/>

xxx,<br/>
[Remco Stoeten](https://remcostoeten.com)<br/>
<small>MIT</small><br/>
<small>PS The bundled Geist fonts are under the SIL Open Font License, see [resources/fonts/OFL.txt](resources/fonts/OFL.txt). The emoji names in `resources/emoji` come from Unicode CLDR under the Unicode License, see [resources/emoji/LICENSE.txt](resources/emoji/LICENSE.txt).</small>
