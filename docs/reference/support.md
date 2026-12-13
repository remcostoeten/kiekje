---
title: Support matrix
description: Which desktops, distributions and features are lab tested, unit tested, seen in use or unverified.
---

# Support matrix

**Lab tested** means it passed in a virtual machine or a headless session in the [lab](/project/lab-results). **Unit tested** means the logic has tests but the behavior has not been seen on a desktop. **Seen in use** means the [log of normal use](/project/lab-results#normal-use-on-plasma) on one physical Plasma machine shows it working. That log is not a test run, and it says nothing about other desktops. **Plasma session** means it passed in the headless but complete Plasma 6.8.2 session of [2026-12-13](/project/lab-results#full-plasma-session-headless), with real KWin, plasmashell, portals and PipeWire but no physical screen. **Unverified** means the code path exists and has not run on that desktop. Test runs on physical hardware are still open in [issue #41](https://github.com/remcostoeten/kiekje/issues/41).

## Desktops

| Desktop | Capture backend | Overlay | Global shortcuts | Status |
| --- | --- | --- | --- | --- |
| KDE Plasma 6, Wayland | KWin `ScreenShot2` over D-Bus, then the Screenshot portal | layer-shell | GlobalShortcuts portal, kglobalaccel | Lab tested on Plasma 6.7.5 and 6.8.4 in a VM. Seen in use on one physical machine with Plasma 6.7.5 and 6.8.2 |
| Hyprland, Omarchy | `ext-image-copy-capture`, then `wlr-screencopy` | layer-shell | Managed `hyprland.conf` include, GlobalShortcuts portal | Lab tested on Hyprland 0.56.2 and 0.57.2 in a VM. Omarchy unverified |
| Sway and other wlroots compositors | `ext-image-copy-capture`, then `wlr-screencopy` | layer-shell | GlobalShortcuts portal where the portal offers it | Lab tested on headless sway 1.9 and 1.12 |
| GNOME, Wayland | xdg-desktop-portal Screenshot | fullscreen window | GlobalShortcuts portal | Lab tested on GNOME 50.5 in a VM. Shortcut keys and overlay focus unverified |
| KDE Plasma, X11 | KWin `ScreenShot2` | fullscreen window | kglobalaccel | Unverified |

## Distributions

The release binary links gtk4-layer-shell statically. CI installs the packages and starts the binary on each distribution below before a release ships. Started means the binary launches and opens its surfaces, not that a desktop was clicked through.

| Distribution | x86_64 | aarch64 | Styling |
| --- | --- | --- | --- |
| Arch Linux | yes | not built | full |
| Fedora | yes | yes | full |
| openSUSE Tumbleweed | yes | not built | full |
| Debian 13 | yes | yes | full |
| Ubuntu 25.10 | yes | not built | full |
| Ubuntu 24.04 | yes | yes | full |

Linux Mint 22 shares Ubuntu 24.04's GTK 4.14 and behaves the same, but is not in CI.

## Not supported

| What | Status | Notes |
| --- | --- | --- |
| X11 capture backend | On hold | Pure X11 sessions other than Plasma have no capture path. `doctor` reports it as unavailable |
| Window capture on GNOME, Sway and X11 | Not built | Needs the compositor to report window geometry, which only Plasma 6 and Hyprland do |
| KWin ScreenShot2 and Hyprland protocols from the Flatpak | Not yet | The sandboxed build uses the portals only |
| Uploads, the update check and text capture in the Flatpak | Not yet | The sandbox has no network permission and the build has no Tesseract |
| macOS, Windows | Not planned | Kiekje is Linux only |
| Test runs on real hardware | Open | One Plasma machine runs Kiekje in normal use. No test run on physical machines with Omarchy, Plasma or GNOME yet |

## Features

### Capture

| Feature | Details | Status |
| --- | --- | --- |
| Frozen-frame selection | The screen is grabbed at trigger time; you select on that still image | Lab tested. Seen in use on Plasma |
| Region capture | Drag to select. The inline editor opens, and Enter copies and saves. With `after_selection = "finish"` letting go does that | Lab tested. Seen in use on Plasma |
| Full screen | Every monitor, stitched into one image | Lab tested. Seen in use on Plasma through the portal, from the edge dock |
| Window capture | The window under the pointer lights up and a click or Enter takes it. Crops the frozen frame | Plasma session. Hyprland unverified |
| Repeat last region | Crops the last selected area again without the overlay | Lab tested on sway. Plasma session |
| Text capture | `kiekje capture text`, the tray, Text on the overlay, Ctrl+T in the inline editor or the edge dock reads a region with Tesseract on this computer and copies the text. Needs `libtesseract.so.5` and language data | Seen in use on Plasma, from the region overlay, the tray and the edge dock. Its own shortcut is unverified |
| Delay | `--delay` up to 60 seconds | Lab tested on sway. Plasma session, with Escape cancelling the countdown |
| Multi-monitor | Selections can cross monitors and mixed scales, cropped at native resolution | Lab tested on Plasma, sway, Hyprland |
| Fractional scaling and rotation | Mapped back to physical pixels | Lab tested on sway and Hyprland virtual outputs. Plasma session at 5760x3240 and scale 1.5, rotation not run there |
| Window snapping | The window under the pointer lights up; click to take it | Plasma session. Hyprland unverified |
| Pixel loupe | Magnifier with position and hex colour under the pointer | Plasma session |
| Colour picker | C copies the hex colour; picked colours are listed in the gallery | Plasma session |
| Hint bar | Lists the overlay keys; ? hides it | Lab tested on sway |
| Monitor unplug | Disconnecting a monitor during a selection closes the overlay and cancels the capture with one notification | Plasma session, by disabling an output |
| Headless capture | `kiekje capture fullscreen --output PATH` and `kiekje capture window --id ID --output PATH` write one file with nothing on screen; `--crop` keeps part of it. `kiekje windows` lists the ids. Window capture and the list work on Plasma only | Run on Plasma 6 on a physical machine |
| Edge dock | Off by default. Five capture and record buttons slide out of a chosen screen corner. Needs layer shell: Plasma, Hyprland or Sway | Plasma: Capture every screen, Capture region and Copy text from region seen in use. Up to 0.1.0-alpha.14, Record screen fails on a screen wider than 2560 pixels and the GIF button makes no GIF. Both are fixed after it. Plasma session: all five buttons. Hyprland and Sway unverified |

### Annotation

| Feature | Details | Status |
| --- | --- | --- |
| Inline editor | Draw on the selection right on the overlay with Accept, Cancel, Save, Save as and Copy | Lab tested on sway |
| Editor window | Opens from the gallery or straight after a capture | Lab tested on sway |
| Tools | Select, box, ellipse, arrow, line, pen, marker, numbered steps, text, check, cross, emoji, pixelate, crop | Lab tested on sway. Emoji search, turning a shape and multi-selection were tried on Plasma 6 for 0.1.0-alpha.8, stamp drawing in a headless render |
| Styling | 7 colours, size 1 to 24 px, opacity 10 to 100%, remembered between editors | Lab tested on sway |
| Edit shapes | Move, resize, nudge, restyle and delete placed shapes | Lab tested on sway |
| Right-click menu | Colour palette, stroke width or font size, undo, redo and delete | Lab tested on sway; the style menu is lab tested on Xvfb and in the Plasma session |
| Rebindable keys | Every tool and thinner or thicker lines | Lab tested on sway |
| Undo and redo | Every change is one undoable step | Unit tested |
| Non-destructive | Saving an edit writes a new `-edited` file; the original stays | Lab tested on sway |

### Output and library

| Feature | Details | Status |
| --- | --- | --- |
| Clipboard | PNG on the clipboard, also from the background daemon on Plasma | Lab tested. Seen in use on Plasma |
| Save to disk | PNG or JPEG in `~/Pictures/Kiekje`, exclusive create, never overwrites | Lab tested. Seen in use on Plasma |
| Unsaved captures | With saving off, captures are kept in the cache under an Unsaved badge with a Keep action, pruned after 7 days | Plasma session for the badge, the filter and Keep. Pruning is unit tested |
| Filename templates | Tokens with a live preview in Settings | Unit and lab tested |
| Pin on screen | Keep a capture floating above other windows; drag, scroll to zoom | Plasma session, opened from the overlay and the command line. Hyprland unverified |
| Drag out | Drag a capture from the gallery, or <kbd>Ctrl</kbd>+drag a pin, into another app | Lab tested on headless KWin, unverified on Hyprland and GNOME |
| Notifications | With the image, Open and Show in folder actions | Lab tested |
| Capture sound | Sound theme shutter or the bundled one, needs the GStreamer base plugins | Lab tested |
| Gallery | Grid and list views, search, sorting, and filters for kind, period, dimensions, file size, annotated and unsaved | Unit tested. Kind and Unsaved run in the Plasma session |
| File actions | Open, show in folder, copy image, copy path, trash, remove, edit, pin, rename | Lab tested on sway |
| Screen recording | `kiekje record` through the ScreenCast portal, WebM (VP8) or MP4 (H.264, VA-API when available) to `~/Videos/Kiekje` | Pipeline lab tested. Up to 0.1.0-alpha.14 it fails on a screen or window wider than 2560 pixels: on a 3840x2160 screen the 3 recordings without a region that were not cancelled all failed. Fixed after it. Plasma session through the real portal: a 1920x1080 and a 5760x3240 screen, WebM and MP4 with x264. VA-API encoding is unverified |
| Region recording | Video or GIF mode on the overlay, or Record in the inline editor, records the selected region of one screen | Seen in use on Plasma, 11 recordings saved. Hyprland, Sway and GNOME unverified |
| Recording countdown and cancel | Three seconds before a recording starts. On Plasma, Escape pressed twice or held cancels a running recording | Cancelling in the countdown and with Escape seen in use on Plasma |
| Pause and resume | From the tray, the capture menu, a shortcut or `kiekje record pause` | Plasma session, WebM and MP4. In 0.1.0-alpha.15 resuming stalls the recording and the file can end up damaged |
| Recording audio | System audio on by default, the microphone optional, mixed into one track | Plasma session: a test tone is present for the whole length. Up to 0.1.0-alpha.15 an MP4 of a still screen loses its sound after about 2 seconds. The microphone is unverified |
| GIF export | Ctrl+G on a recording, Export GIF on its notification, or GIF mode on the overlay | Plasma session, from GIF mode and the edge dock |
| Upload | Off by default. Upload and copy link sends the file to Litterbox with a 1 to 72 hour expiry, or to a host imported as a ShareX `.sxcu` uploader with its token in the keyring | Litterbox run live right after a capture in the Plasma session, and from the gallery in the Xvfb harness; custom uploaders tested against a local server with GNOME Keyring; KWallet untested |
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
| Update check | Off by default. Asks GitHub at startup and at most once a day; Check now in About | Finding a newer release seen in use once. Check now run in the Plasma session. The notification is unverified |
| Clipboard manager notice | Settings and `kiekje doctor` say whether a clipboard manager is running | Plasma session, with Klipper |
| Danger zone | Reset settings, clear gallery, colours or thumbnails, with a two-click guard | Lab tested on sway |
| Single instance | CLI commands talk to the running daemon over D-Bus | Lab tested |
