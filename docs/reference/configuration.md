---
title: Configuration
description: Every key in config.toml with its default, and the filename template tokens.
---

# Configuration

Settings live in `$XDG_CONFIG_HOME/kiekje/config.toml`, normally `~/.config/kiekje/config.toml`. Kiekje writes the file with defaults on first start, saves it through a temporary file and a rename, and applies most changes immediately. The Settings window edits the same file. Kiekje ignores keys it doesn't know, keeps them when it saves, and names them in the log and in `kiekje doctor`. Resetting settings removes them. A value it can't read, or a file that isn't TOML, is rejected: defaults apply, the file stays as it is, one notification per daemon run says why when notifications are on, and `kiekje doctor` names the problem.

The full default file:

```toml
version = 1

[general]
check_for_updates = false
theme = "dark"

[storage]
filename = "kiekje-{mode}-{date}-{time}"
format = "png"
quality = 90

[saving]
enabled = true
keep_unsaved_days = 7

[capture]
after_selection = "edit"

[overlay]
magnifier = true
magnifier_pixels = 15
slow_pointer = "eighth"
window_snap = true
hints = true

[notifications]
enabled = true
sound = true

[drawing]
color = "orange"
size = 3
opacity = 100

[drawing.keys]
select = "v"
box = "r"
ellipse = "e"
arrow = "a"
line = "l"
pen = "p"
marker = "m"
step = "n"
text = "t"
check = "y"
cross = "u"
emoji = "i"
pixelate = "x"
crop = "c"
thinner = "["
thicker = "]"
turn_left = ","
turn_right = "."

[upload]
enabled = false
provider = "litterbox"
expiry = "24h"
after_capture = false
after_recording = false

[recording]
system_audio = true
microphone = false
format = "webm"
open_after = "off"

[text]
languages = ["eng"]

[dock]
enabled = false
corner = "top-right"

[shortcuts]
capture-region = "Print"
capture-fullscreen = "SHIFT+Print"
```

## `version`

The config format version. Kiekje migrates older files on load and refuses newer ones. Currently `1`.

## `[general]`

| Key | Default | Meaning |
| --- | --- | --- |
| `check_for_updates` | `false` | Ask the GitHub releases API for a newer version at startup and at most once a day, with one notification per new version |
| `theme` | `"dark"` | `"dark"` or `"light"`. Applies to every window at once. Settings has a Light theme switch on the General page. `gdbus call --session --dest dev.remcostoeten.Kiekje --object-path /dev/remcostoeten/Kiekje --method org.gtk.Actions.Activate toggle-theme [] {}` flips it and saves the choice |

## `[storage]`

| Key | Default | Meaning |
| --- | --- | --- |
| `folder` | unset | Where captures are saved. Absolute, or starting with `~/`. Unset means `$XDG_PICTURES_DIR/Kiekje` |
| `filename` | `"kiekje-{mode}-{date}-{time}"` | The filename template, without extension |
| `format` | `"png"` | `"png"` or `"jpeg"` (`"jpg"` is accepted). The clipboard always gets PNG |
| `quality` | `90` | JPEG quality from 1 to 100. Ignored for PNG |

### Filename tokens

| Token | Value |
| --- | --- |
| `{mode}` | `region`, `fullscreen`, `window` or `repeat` |
| `{date}` | `YYYY-MM-DD` |
| `{time}` | `HH-MM-SS` |
| `{year}`, `{month}`, `{day}` | The date parts |
| `{hour}`, `{minute}`, `{second}` | The time parts |
| `{width}`, `{height}` | The capture size in pixels |

Text around the tokens is kept as is. A template that would exceed the file system's name length is rejected. Files are created exclusively, so two captures in the same second never overwrite each other. Settings shows a live preview.

## `[saving]`

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `true` | Write captures to the folder. Off: copy only, keep them in the cache as Unsaved |
| `keep_unsaved_days` | `7` | Days an unsaved capture stays in `$XDG_CACHE_HOME/kiekje/unsaved` before it is pruned at startup |

## `[capture]`

| Key | Default | Meaning |
| --- | --- | --- |
| `after_selection` | `"edit"` | `"edit"` keeps the overlay open with the drawing tools. `"finish"` copies and saves when you let go |

## `[overlay]`

| Key | Default | Meaning |
| --- | --- | --- |
| `magnifier` | `true` | Show the loupe with the pixel colour. <kbd>Z</kbd> hides it for one capture |
| `magnifier_pixels` | `15` | How many pixels the loupe shows across |
| `slow_pointer` | `"eighth"` | Pointer speed while holding <kbd>Shift</kbd>: `"quarter"`, `"eighth"` or `"sixteenth"` |
| `window_snap` | `true` | Highlight the window under the pointer and take it with one click. Plasma 6 and Hyprland |
| `hints` | `true` | Show the key hint bar at the bottom of the overlay |

## `[notifications]`

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `true` | Show a notification after each capture, with Open and Show in folder |
| `sound` | `true` | Play the capture sound and the recording countdown beeps. Uses the sound theme's shutter or a bundled fallback and needs the GStreamer base plugins |

## `[drawing]`

| Key | Default | Meaning |
| --- | --- | --- |
| `color` | `"orange"` | `"orange"`, `"red"`, `"yellow"`, `"green"`, `"blue"`, `"white"` or `"black"` |
| `size` | `3` | Line width in pixels, 1 to 24 |
| `opacity` | `100` | 10 to 100 |

All three are written back when you change them in an editor.

### `[drawing.keys]`

One key per drawing action, pressed without modifiers. A letter, a digit or punctuation; an empty string turns the key off. Two actions can't share a key, and a config that does is rejected.

| Key | Default | Action |
| --- | --- | --- |
| `select` | `"v"` | Select tool |
| `box` | `"r"` | Box |
| `ellipse` | `"e"` | Ellipse |
| `arrow` | `"a"` | Arrow |
| `line` | `"l"` | Line |
| `pen` | `"p"` | Pen |
| `marker` | `"m"` | Marker |
| `step` | `"n"` | Numbered step |
| `text` | `"t"` | Text |
| `check` | `"y"` | Check |
| `cross` | `"u"` | Cross |
| `emoji` | `"i"` | Emoji |
| `pixelate` | `"x"` | Pixelate |
| `crop` | `"c"` | Crop, editor window only |
| `thinner` | `"["` | Thinner lines |
| `thicker` | `"]"` | Thicker lines |
| `turn_left` | `","` | Turn the selected text or stamp 15 degrees left |
| `turn_right` | `"."` | Turn the selected text or stamp 15 degrees right |

## `[upload]`

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `false` | Turn on Upload and copy link in the gallery |
| `provider` | `"litterbox"` | Where uploads go: `"litterbox"`, or the name of an uploader in `~/.config/kiekje/uploaders`. See [upload links](/guide/record-and-share#upload-links) |
| `expiry` | `"24h"` | How long a Litterbox link lives: `"1h"`, `"12h"`, `"24h"` or `"72h"` |
| `after_capture` | `false` | Upload each capture as soon as it is saved, or kept unsaved with `[saving] enabled = false`, and copy the link in place of the image. Only with `enabled` on |
| `after_recording` | `false` | Upload each finished recording and each GIF export, and copy the link. A recording made as a GIF uploads the GIF only. Only with `enabled` on |

## `[recording]`

| Key | Default | Meaning |
| --- | --- | --- |
| `system_audio` | `true` | Record what plays on the default output |
| `microphone` | `false` | Record the default input. With `system_audio` on, both are mixed into one track |
| `format` | `"webm"` | `"webm"` records VP8 in WebM. `"mp4"` records H.264 in MP4 with `vah264enc`, `vaapih264enc`, `x264enc` or `openh264enc`, the first one installed, and AAC sound when `fdkaacenc` or `avenc_aac` is installed, Opus otherwise. With `"mp4"` and no H.264 encoder, recording fails with a notification naming the package |
| `open_after` | `"off"` | Open a finished video or GIF in `"brave"` or the default `"browser"`. Brave falls back to the default browser when no Brave desktop entry exists |

## `[text]`

| Key | Default | Meaning |
| --- | --- | --- |
| `languages` | `["eng"]` | The Tesseract languages text capture reads in, by their data file names such as `"eng"`, `"nld"` or `"chi_sim"`. An empty list reads English. A language without installed data is skipped |

## `[dock]`

| Key | Default | Meaning |
| --- | --- | --- |
| `enabled` | `false` | Show the edge dock: push the pointer into the chosen screen corner and a column of buttons slides out for Capture every screen, Capture region, Record screen, Record a GIF of a region and Copy text from region. It slides back 350 ms after the pointer leaves and hides before a capture starts. Needs layer shell (KDE Plasma, Hyprland, Sway) |
| `corner` | `"top-right"` | `"top-left"`, `"top-right"`, `"bottom-left"` or `"bottom-right"`. A screen whose corner edge touches another screen gets no dock there, so crossing between screens doesn't pop it |

## `[shortcuts]`

| Key | Default | Action |
| --- | --- | --- |
| `capture-region` | `"Print"` | Freeze the screen and select a region |
| `capture-fullscreen` | `"SHIFT+Print"` | Capture every monitor |
| `capture-window` | off | Freeze the screen and pick a window |
| `capture-text` | off | Freeze the screen and copy the text in a region |
| `record` | off | Start a recording, or stop the one that is running |
| `pause-recording` | off | Pause the running recording, or resume a paused one |

A shortcut is modifiers and a key joined with `+`: `CTRL`, `ALT`, `SHIFT` and `LOGO` (also written `SUPER` or `META`), then a key name such as `Print`, `F9` or `s`. An empty string turns a shortcut off. The recorder in Settings enforces the same rules the parser does:

- A letter, digit or punctuation key needs <kbd>Ctrl</kbd>, <kbd>Alt</kbd> or <kbd>Super</kbd>, or it would fire while typing. <kbd>Print</kbd> and the function keys work on their own.
- Two actions can't share a trigger.
- Combinations the desktop reserves are refused.

Shortcuts are registered through the GlobalShortcuts portal, kglobalaccel or the Hyprland include, whichever the session offers. See [Desktops](/guide/desktops).
