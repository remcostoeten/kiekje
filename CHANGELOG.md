# Changelog

All notable changes to Kiekje. The full notes for each release, including what was tested, are in [`docs/releases/`](docs/releases/) and on [GitHub Releases](https://github.com/remcostoeten/kiekje/releases).

## [Unreleased]

## [0.1.0-alpha.16] - 2026-12-13

### Added

- Right-click on the editor canvas opens a style menu with the palette and the stroke width, or the font size for text.
- Upload each capture, recording or GIF as soon as it is saved and copy the link, under `[upload] after_capture` and `after_recording`. Both are off by default.
- Open a finished recording or GIF export in Brave or the default browser, under `[recording] open_after` and Open after recording in Settings, Capture. Off by default.
- Import from folders in the gallery and `kiekje import` add files the gallery does not list.

### Fixed

- A recording of a still screen kept its picture but lost its sound after about two seconds in MP4, and took up to 10 seconds to stop.
- Resuming a paused recording made the screen source reconnect and stall, so stopping took 10 seconds and the file could be damaged.
- A capture that the gallery can't list is reported in a notification and in `kiekje doctor`.
- W, Tab and a click on the overlay no longer pick the edge dock's hidden strip or notification popups as a window on Plasma.
- The edge dock moves to the right screen when a monitor is plugged in or moved. It could show on two screens at once.
- Memory that the overlay and the editor free goes back to the system after a capture, so a daemon that runs all day stays smaller.
- Screen readers announce a pinned capture and its keys.
- The gallery names the right switch when uploads are off.

## [0.1.0-alpha.15] - 2026-12-11

### Added

- MP4 with H.264 as a recording format next to WebM, under `[recording] format`, with the encoder chosen at runtime and VA-API first. Settings disables MP4 with the reason when it can't work.
- Pause and resume a running recording with `kiekje record pause` and `kiekje record resume`; the paused time is left out of the file.

- A capture that falls back to another backend because the preferred one failed sends one notification per cause in each daemon run, and `kiekje doctor` shows it until capture recovers.
- Drag a capture from the gallery into another app, as a file and, for PNG and JPEG, as an image. Ctrl+drag does the same from a pin, and a plain drag still moves the pin. Unverified on Hyprland and GNOME.
- Upload to any host as a ShareX `.sxcu` custom uploader, next to Litterbox. Import one with `kiekje upload import` or Import .sxcu in Settings, General, and pick it under Upload to. A token in the file moves to the keyring over the Secret Service. `kiekje upload list` and `kiekje upload token` manage uploaders, and `kiekje doctor` shows the chosen provider and whether its token is stored.
- Recordings can be uploaded from the gallery too, and the gallery footer shows the upload progress.

### Changed

- Uploads stream the file from disk on one shared HTTP connection pool instead of reading it into memory first.
- A config key this version does not know no longer resets every setting. It is ignored, kept when the file is saved, and named in the log and in `kiekje doctor`. A file that can't be used sends one notification.

### Fixed

- Recording a screen or window wider than 2560 pixels without a region, which always failed with a GStreamer negotiation error.
- Recording as a GIF from the overlay, the editor or the dock, which saved the WebM but never made the GIF.
- Changing a drawing key could overwrite another setting saved at the same moment.
- serde_json is updated past RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659.

## [0.1.0-alpha.14] - 2026-11-29

### Fixed

- Captures on KDE Plasma 6.8 go through KWin again instead of falling back to the slower screenshot portal. KWin 6.8 sends QImage format 16 (RGBX8888), which Kiekje read with the format numbers off by one.
- A workaround for a segfault in GTK 4.24's icon cache when the overlay opens: Kiekje holds a reference to every bundled icon at the sizes and scales it draws them. Unverified, as the crash did not reproduce on demand.
- The bundled SQLite and rustix are updated past RUSTSEC-2026-0459 and RUSTSEC-2026-0486.

### Changed

- The daemon loads the stylesheet during its overlay warm-up and probes Tesseract at startup, so its first capture does less work.

## [0.1.0-alpha.13] - 2026-11-08

### Added

- An edge dock: push the pointer into a chosen screen corner and a column of buttons slides out for Capture every screen, Capture region, Record screen, Record a GIF of a region and Copy text from region. Turn it on and pick the corner in Settings, General, stored as `[dock] enabled` (off by default) and `[dock] corner`. Needs layer shell (KDE Plasma, Hyprland, Sway).

## [0.1.0-alpha.12] - 2026-11-06

### Added

- Text capture: a Text mode in the overlay, Copy text (Ctrl+T) in the inline editor, `kiekje capture text`, a tray item and a `capture-text` shortcut read a region with Tesseract and copy its text. Tesseract is optional and loaded at runtime; `[text] languages` picks the languages.
- The keys 1 to 4 pick Screenshot, Video, GIF and Text in the overlay.

### Changed

- The overlay mode bar is opaque, as tall as the tool bar and set apart from it.

### Fixed

- The overlay and the tray popover no longer log GTK style warnings.

## [0.1.0-alpha.11] - 2026-11-05

### Added

- Screen recordings capture system audio, on by default, and optionally the microphone, mixed into one file. Both are switches in Settings and the tray has a microphone toggle.
- `kiekje capture window --id <id> --output <path>` and `kiekje capture fullscreen --output <path>` write one capture to a new file without the overlay, the clipboard, a notification or a gallery entry, and print the path. `--crop x,y,w,h` keeps part of it, in pixels of the capture. Window capture renders the window on its own through KWin, so windows above it do not show. Plasma only.
- `kiekje windows` lists the open windows with the ids `--id` takes, their geometry, application and title.

### Changed

- The settings window is redesigned: a near-black palette, a full-height sidebar with search on `/`, and a live preview of the overlay on the Capture page.
- A capture shortcut may share its key with the record shortcut. The key then captures when nothing records and stops a running recording.
- Global shortcuts pause while you record a new shortcut in Settings.

### Fixed

- The settings window shows minimize, maximize and close again.
- The settings sidebar buttons have an accessible name, so screen readers no longer announce them as unnamed toggles.

## [0.1.0-alpha.10] - 2026-11-01

### Added

- Recording a region from the overlay. The overlay has Screenshot, Video and GIF modes, switched with G or the buttons at its top, and the inline editor has Record (Ctrl+R) and Record GIF (Ctrl+Shift+R). A selection then records that region instead of taking a screenshot, and Record GIF also writes a GIF next to the recording.
- A three second countdown before a recording, with one beep per second when notification sounds are on. The countdown has no window, so nothing of it ends up in the video.
- A `[shortcuts] record` key that starts and stops a recording. It has no default key; set one in Settings.
- Escape cancels a recording on KDE Plasma: press it twice quickly or hold it for two seconds, and the recording is deleted. Escape is a global key only while a recording runs.
- Kiekje remembers the ScreenCast permission per source, so the desktop's picker is skipped on later recordings once access was granted.

### Changed

- `[capture] after_selection` now defaults to `"edit"`: the inline editor opens after every selection. Set it to `"finish"` to copy and save as soon as you let go.

## [0.1.0-alpha.9] - 2026-10-28

### Added

- A "Crisp tool" redesign of every window: warm graphite surfaces, one orange accent, Geist in sentence case, and new symbolic icons. The tray popover is a command palette with keycaps.
- A light theme, switched with `[general] theme = "light"` or the Light theme switch on the General settings page.
- Recordings appear in the gallery with a poster frame, and Export as GIF (Ctrl+G) writes a looping GIF next to the recording.
- `KIEKJE_LOG=error|warn|info|debug` filters the daemon log, and lines read `kiekje: [module] message`.
- A dependency audit workflow runs `cargo deny`.

### Changed

- Hover, focus, selection and checked states no longer add an outline or recolour a border.
- Capturing across monitors grabs only the monitors a selection touches.
- The application code is split into focused modules.
- `rustls-webpki` and `webpki-roots` are updated for RUSTSEC-2026-0381 and RUSTSEC-2026-0382, which affect the update check and uploads.

## [0.1.0-alpha.8] - 2026-10-23

### Added

- The emoji picker searches every Unicode emoji by its English and Dutch names and keywords from CLDR, with typo tolerance, so `vuur`, `insekt` and `rockett` all find something. Chat emoticons such as `:p`, `xD`, `<3` and `(y)` find their emoji, and `:fire:` works too.
- A Recent row in the emoji picker keeps the last eight stamped emoji. The picker works from the keyboard alone: type from anywhere, Down into the rows, arrows between emoji, Enter or Space to use one, Escape to close. Pressing `:` in the editor opens it with the colon typed.
- Text, checks, crosses and emoji can be turned: drag the handle above a selected one or just outside a corner, where a curved arrow shows (Shift keeps 15 degree steps), or press `,` and `.` for 15 degree steps. Both keys can be changed under Drawing keys.
- Several shapes can be selected at once by dragging a frame on empty canvas with Select, with Ctrl+click, or with Ctrl+A. Move, nudge, turn, restyle and delete then apply to all of them and undo as one step. A group has its own frame and turn handle and swings around its centre.
- Gallery search tolerates a typo in the file name and ignores accents.
- Ctrl+plus, Ctrl+minus and Ctrl+0 zoom the settings window.
- The documentation moved to a site built from `docs/` and published to GitHub Pages.

### Changed

- A placed stamp is selected right away and the tool returns to Select, so the preview stops following the pointer.

### Fixed

- Dragging and the stamp preview no longer stutter in the editor window on large screens.

## [0.1.0-alpha.7] - 2026-10-22

### Added

- Check, cross and emoji stamp tools. A faint preview follows the pointer, and a click places the stamp. From the keyboard, the arrow keys move the preview and Space places it.
- The emoji tool has a picker with 64 emoji and a search field that also accepts a pasted emoji. Open it from the toolbar, by right-clicking the image with the emoji tool, or with Shift+F10.
- Scroll resizes the active stamp tool or a selected stamp.
- The stamp tools can get keys under Settings, Shortcuts, Drawing keys. They have none by default.

## [0.1.0-alpha.6] - 2026-10-16

### Added

- Screen recording with `kiekje record`, Record screen in the tray menu or the capture menu. The desktop's picker chooses a screen or window, and running it again saves a WebM file to `~/Videos/Kiekje`. Needs `gst-plugin-pipewire` and `gst-plugins-good`.
- Opt-in temporary upload (off by default): Upload and copy link (Ctrl+U) in the gallery sends a capture to Litterbox, and the link expires after 1, 12, 24 or 72 hours.
- Window capture as its own mode: `kiekje capture window`, a tray item and a shortcut. Works on Plasma 6 and Hyprland.
- Gallery filters for kind, period, dimensions, file size, annotated and unsaved.
- With saving off, captures are copied and kept for 7 days under an Unsaved badge, with a Keep action.
- Digits pick a colour in the editor. Ctrl+scroll changes the size, Shift+scroll the opacity and Alt+scroll the colour.
- An opt-in update check (off by default) and a Check now button in About.
- Settings and `kiekje doctor` say whether a clipboard manager keeps copies after Quit.

### Fixed

- Unplugging a monitor during a selection cancels the capture with one notification.

## [0.1.0-alpha.5] - 2026-10-11

### Added

- Hold Shift while drawing for straight lines at 45 degree steps (line, arrow, pen) and squares or circles (box, ellipse).
- PNG or JPEG saving under Settings > Saving > Format, with a quality slider for JPEG. The clipboard always gets PNG.
- The gallery shows each capture's file type next to its size.
- Rename a capture from the gallery with F2.

### Changed

- GTK 4.14 systems (Ubuntu 24.04, Linux Mint 22) get the full styling. The stylesheet is flattened to plain values at build time.
- Kiekje plays the capture sound itself, so it also works with notification daemons that ignore sound hints, such as mako. Needs the GStreamer base plugins.

### Fixed

- Without the GStreamer base plugins Kiekje logs a warning instead of crashing on capture.

## [0.1.0-alpha.4] - 2026-10-11

### Changed

- The tools, undo, redo and clear are icons in one rounded palette, with colours, size and opacity on the line below. Hover a tool to see its name and key.
- Colours are round dots, and the active one has a ring.
- The grey band behind the editor's toolbar is gone.
- The overlay's inline editor uses the same palette.

## [0.1.0-alpha.3] - 2026-10-10

### Added

- Builds for x86_64 and aarch64: a tarball, a `.deb` and an `.rpm` for each, plus `SHA256SUMS`.
- PKGBUILDs for `kiekje` and `kiekje-bin` attached to the release.
- The binary and packages are checked on Arch, Fedora, openSUSE Tumbleweed, Debian trixie, Ubuntu 24.04 and Ubuntu 25.10 before each release.

### Changed

- gtk4-layer-shell is linked into the binary, so the only runtime dependency is GTK 4.14 or newer.

### Fixed

- GNOME and X11: rendering and copying a capture no longer freezes the UI.
- A second toast on a pinned capture no longer crashes the app.
- Undo, redo or clear while typing text no longer corrupts the drawing.
- Settings saved at the same time no longer overwrite each other.
- A stalled KWin capture times out instead of blocking capture until restart.
- Frames with impossible sizes from the compositor are rejected instead of crashing.
- Save As saves to the path and format you picked.
- A KWin without ScreenShot2 falls back to the portal.
- Long filename templates are limited by the real filename length.
- `manage.sh clean` only deletes Kiekje's own captures.
- `manage.sh backup --with-library` includes the database journal.

## [0.1.0-alpha.2] - 2026-10-10

### Added

- Size (1 to 24 px) and Opacity (10 to 100%) sliders replace Thin, Regular and Bold.
- Right-click the canvas for a menu with every tool, line size, undo, redo and delete.
- Every tool and thinner/thicker lines have a key, changeable under Settings, Shortcuts, Drawing keys.
- Releases ship an x86_64 Linux build with its sha256.

### Changed

- Thinner lines by default: 3 px on a 1080p capture, scaled up to 2x on HiDPI.
- Colour, size and opacity are remembered between editors.
- Changing a slider restyles the selected shape, and a whole drag is one undo step.

## [0.1.0-alpha.1] - 2026-10-06

First alpha: region capture with an overlay, a gallery, an editor with shapes, text and crop, a tray, and settings.

[Unreleased]: https://github.com/remcostoeten/kiekje/compare/v0.1.0-alpha.16...HEAD
[0.1.0-alpha.16]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.16
[0.1.0-alpha.15]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.15
[0.1.0-alpha.14]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.14
[0.1.0-alpha.13]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.13
[0.1.0-alpha.12]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.12
[0.1.0-alpha.11]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.11
[0.1.0-alpha.10]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.10
[0.1.0-alpha.9]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.9
[0.1.0-alpha.8]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.8
[0.1.0-alpha.7]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.7
[0.1.0-alpha.6]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.6
[0.1.0-alpha.5]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.5
[0.1.0-alpha.4]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.4
[0.1.0-alpha.3]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.3
[0.1.0-alpha.2]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.2
[0.1.0-alpha.1]: https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.1
