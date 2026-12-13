---
title: Gallery
description: Browse, search and filter captures, drag them into other apps, keep unsaved ones, relink moved files, pin captures and reuse picked colours.
---

# Gallery

`kiekje gallery`, the tray or the capture menu opens the gallery. It lists every capture Kiekje made, newest first, from an SQLite index in `$XDG_DATA_HOME/kiekje`. Thumbnails are generated on a worker pool, cached in `$XDG_CACHE_HOME/kiekje/thumbs` and decoded only for the items on screen. Scrolling stays smooth with 10,000 captures in the lab.

## Views, search and filters

Switch between a grid of cards and a list with details. The search box matches the file name. Filters sit in a row of chips:

| Filter | Options |
| --- | --- |
| Kind | Region, full screen, window, recording |
| Period | Today, this week, this month, a date range |
| Dimensions | Width and height bounds |
| File size | Size bounds |
| Annotated | Captures with an edited copy |
| Unsaved | Captures kept in the cache |

Sorting covers date, name, size and dimensions. The filters are unit tested, and the kind and Unsaved filters ran in a full headless Plasma session.

## File actions

Right-click a capture, or use the buttons on a selected card:

| Action | What it does |
| --- | --- |
| Open | Opens the file with the default app |
| Show in folder | Reveals it in the file manager |
| Copy image, Copy path | Puts the PNG or the path on the clipboard |
| Edit | Opens the [editor](/guide/annotate); saves a new `-edited` file |
| Pin | Keeps the capture floating above other windows |
| Rename | <kbd>F2</kbd> renames the file in place |
| Upload and copy link | <kbd>Ctrl</kbd>+<kbd>U</kbd>, only with [upload links](/guide/record-and-share#upload-links) turned on |
| Remove from gallery | Drops the record, keeps the file |
| Move to trash | Trashes the file through the desktop's trash and drops the record |

Permanent deletion is never the default.

## Drag a capture into another app

Drag a card in the grid or a row in the list onto a chat, a browser upload field or a file manager. The thumbnail follows the pointer. The gallery selects one capture at a time, so each drag takes the one under the pointer:

- A PNG or JPEG offers its file and the image itself. The target app picks one.
- A recording, a GIF or a file of another type offers its file only.
- An unsaved capture offers its file in the cache, which Kiekje prunes later, so keep it first if the other app only links to it.
- A missing capture can't be dragged. The gallery checks for missing files when it loads the list, so a file removed after that still drags and the other app receives nothing.

Kiekje offers the file as a copy only. The other app still gets the path and can act on it: Dolphin's drop menu lists **Move Into New Folder** next to **Copy Here**, and choosing it moves the capture out of your capture folder. A Flatpak app that takes the file gets access to it through the document portal, and GTK grants that access with write permission.

From the keyboard, **Copy image** (<kbd>Ctrl</kbd>+<kbd>C</kbd>) covers still images and **Copy path** (<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd>) covers every capture that is not missing. Dragging was run on a headless KWin 6.8.2 session into Brave, Dolphin, a GTK app and a Qt app, and on X11 under Xvfb. It is unverified on a physical Plasma desktop, on Hyprland and on GNOME, and into Flatpak apps.

## Unsaved captures

With `[saving] enabled = false`, or **Save captures to the folder** switched off, captures are copied but not written to the capture folder. Each one still lands in the gallery with an Unsaved badge, kept in `$XDG_CACHE_HOME/kiekje/unsaved`. **Keep** moves it to the capture folder. Anything older than `keep_unsaved_days` (7 by default) is pruned at the first start after that.

The editor's Save and Save as always write to the capture folder, whatever this setting says.

## Missing files

On startup and when the gallery opens, every record is checked against disk. A file that moved or disappeared gets a Missing badge. A moved file that reappears inside the capture folders is relinked by size and hash. You can also relink one by hand or remove the record.

## Import files the gallery misses

A capture is saved even when it can't be added to the gallery, for example when an older build of Kiekje finds a library written by a newer one. Kiekje then notifies once per reason and `kiekje doctor` shows how many captures missed the gallery.

**Import from folders** in the sidebar, or `kiekje import` on the command line, adds every PNG, JPEG, GIF, WebM and MP4 file in the capture folder and in `~/Videos/Kiekje` that the gallery does not list yet. Subfolders are not searched. The date comes from the file's modification time and the mode from its name, with region for images and fullscreen for recordings when the name has no mode in it. Files that are already listed keep their records. When a newer build wrote the library, the import adds nothing and says so.

## Pinned captures

Pin from the overlay, the gallery or the command line:

```bash
kiekje pin ~/Pictures/Kiekje/kiekje-region-2026-10-16-14-02-11.png
```

A pinned capture floats above other windows. Drag it, scroll to zoom, <kbd>Esc</kbd> closes it. On KWin, Hyprland and Sway it is a layer-shell surface and stays on top. On GNOME the window manager decides, and `doctor` says `pins: on top not guaranteed`.

<kbd>Ctrl</kbd>+drag takes the image out of the pin into another app. A pin opened from a file, or saved with **Save as**, offers that file and a PNG of the image. A pin made on the overlay has no file, so it offers the PNG only, and an app that accepts nothing but files refuses the drop. From the keyboard, <kbd>Ctrl</kbd>+<kbd>C</kbd> copies the image.

## Colours

Colours copied from the loupe with <kbd>C</kbd> are listed under Colours in the gallery, newest first, each with the hex value and a copy action. Clear colours in the danger zone empties the list.

## Danger zone

The About page in Settings holds the destructive actions behind a two-click guard: reset settings, clear gallery, clear colours and clear thumbnails. Clearing the gallery drops the index only; files stay where they are.
