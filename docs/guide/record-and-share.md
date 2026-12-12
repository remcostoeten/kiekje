---
title: Record and share
description: WebM or MP4 screen and region recording through the ScreenCast portal, GIF export and opt-in temporary upload links.
---

# Record and share

Region recording has been seen in use on one physical KDE Plasma machine. Up to 0.1.0-alpha.14, recording a screen or window wider than 2560 pixels fails with a GStreamer negotiation error; [record a region](#record-a-region) on such a screen instead. In those versions recording as a GIF, from the overlay, the editor or the dock, saves the WebM but makes no GIF; export the GIF from the gallery instead. Both are fixed in the next release, and the fixes are unverified on a real desktop. Recording audio, GIF export from a real recording and the live upload are unverified on a real desktop. The [support matrix](/reference/support) has the status per feature and the [lab results](/project/lab-results#normal-use-on-plasma) have the counts.

## Screen recording

```bash
kiekje record
```

`kiekje record`, Record screen in the tray menu or the capture menu starts a recording. Your desktop's own ScreenCast picker chooses a screen or a window. A three second countdown follows with one beep per second when `[notifications] sound` is on, and no window, so nothing of it ends up in the video. Escape on KDE, the `[shortcuts] record` key or Stop recording in the tray abandons the recording during the countdown. Run the command again, pick Stop recording, or press the Start or stop a recording shortcut (`[shortcuts] record`, off until you set a key in Settings) to stop and save. The file is WebM (VP8) or MP4 (H.264), as [chosen in Settings](#webm-or-mp4), in `~/Videos/Kiekje`, and a notification offers Open, Show in folder and Export GIF. A finished recording also appears in the gallery with a poster frame as its thumbnail, a Video badge and its own Recording filter. Edit, Pin and Copy image are off for recordings; Upload works for them too.

With **Open after recording** set to Brave or Default browser in Settings, Capture, a finished recording and any GIF export open there on their own. It is off by default.

On KDE Plasma, pressing Escape twice quickly, or holding it for two seconds, cancels the recording and deletes it. Escape is a global key only while a recording runs, so other apps do not get it until the recording ends. Stopping and saving stays on `kiekje record`, the `[shortcuts] record` key and Stop recording in the tray. Other desktops have no Escape cancel yet.

### Pause and resume

```sh
kiekje record pause
kiekje record resume
```

While a recording runs, the tray menu and the capture menu have Pause recording, which turns into Resume recording while it is paused. The Pause or resume a recording shortcut (`[shortcuts] pause-recording`, off until you set a key in Settings) does the same. The paused time is left out of the file, and sound and video stay in sync after it. A region recording shows Paused over the region and turns its outline grey while paused. Stopping a paused recording saves what was recorded before the pause. Pause and resume are unverified on a real desktop.

## Record a region

With the inline editor open on the overlay, **Record** (<kbd>Ctrl</kbd>+<kbd>R</kbd>) and **Record GIF** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>R</kbd>) sit next to Copy and Pin. They record the selected region instead of taking a screenshot. The overlay closes, the desktop's picker asks for the screen the region is on, and the recording is cropped to the region. Run `kiekje record` again, or pick Stop recording, to stop. Record GIF also writes a GIF next to the recording when it is saved.

You can also choose before selecting: <kbd>G</kbd> on the overlay, or the Screenshot, Video and GIF buttons at its top, switches what the selection makes.

The region has to sit on one screen, and the screen you pick must be the one you selected it on. The frame is not frozen while recording; the overlay only chooses the region.

## GIF export

**Export as GIF** (<kbd>Ctrl</kbd>+<kbd>G</kbd>) on a recording in the gallery, or Export GIF on the Recording saved notification, writes a looping GIF next to the recording. The GIF runs at 10 frames per second, is at most 800 px wide and is cut after 30 seconds. While it runs the gallery footer shows a spinner and a notification says the export started; when it is done a GIF saved notification shows the result with Open and Show in folder, and the gallery selects the new file. GIFs carry a GIF badge, are listed under the Recording filter next to their source, and can be uploaded; Edit, Pin and Copy image are off for them. One export runs at a time.

Recording goes through the ScreenCast portal and a GStreamer pipeline with `pipewiresrc`. GStreamer is loaded at runtime with `dlopen`, like the capture sound, so it stays optional.

| Needs | Package on Arch |
| --- | --- |
| GStreamer PipeWire plugin | `gst-plugin-pipewire` |
| GStreamer good plugins | `gst-plugins-good` |
| A ScreenCast portal | `xdg-desktop-portal-kde`, `-hyprland`, `-wlr` or `-gnome` |

Without them the recording fails with a notification naming the package, and `kiekje doctor` shows the same under `recording`.

Recordings capture system audio by default and the microphone when you turn it on, mixed into one track. Settings has a switch for each, and the tray menu has one for the microphone.

## WebM or MP4

Settings, Capture, Recording has **Video format** with WebM and MP4, stored as `[recording] format`. WebM, the default, is VP8 with Opus sound. MP4 is H.264, which more phones and video editors open.

```toml
[recording]
format = "mp4"   # "webm" or "mp4"
```

For MP4 Kiekje looks up the H.264 encoder when the recording starts and takes the first one GStreamer has: `vah264enc` (VA-API, on the graphics card), `vaapih264enc` (the older VA-API plugin), `x264enc`, then `openh264enc`. Sound is AAC through `fdkaacenc` or `avenc_aac` when one is installed, and Opus otherwise. The MP4 is written in one second fragments, so a recording that stops on an error still plays up to that point.

| MP4 needs | Package on Arch |
| --- | --- |
| `mp4mux` | `gst-plugins-good` |
| `h264parse`, `vah264enc` | `gst-plugins-bad`, with a VA-API driver such as `intel-media-driver` or `mesa` for `vah264enc` |
| `x264enc`, when there is no VA-API encoder | `gst-plugins-ugly` |
| `avenc_aac` for AAC sound, optional | `gst-libav` |

Without `mp4mux`, `h264parse` or any H.264 encoder, the MP4 choice in Settings is off with the reason, and a config set to `"mp4"` makes the recording fail with a notification naming the package. `kiekje doctor` lists the encoders it would use under `mp4 recording`. The gallery's poster frame and GIF export decode the MP4, which needs an H.264 decoder such as `avdec_h264` from `gst-libav`.

MP4 recording is unverified on a real desktop; its pipeline has unit tests only.

Next on the list: pause and resume. It does not exist yet.

## Upload links

Off by default. Settings, General, Sharing has **Upload and copy links**, **Upload to** and, for Litterbox, **Link expires after**. With it on, **Upload and copy link** (<kbd>Ctrl</kbd>+<kbd>U</kbd>) in the gallery sends the capture, recording or GIF to the chosen provider, shows the progress in the gallery footer and copies the link.

```toml
[upload]
enabled = true
provider = "litterbox"   # or the name of an uploader you imported
expiry = "24h"           # Litterbox only: "1h", "12h", "24h" or "72h"
```

**Upload each capture** and **Upload each recording**, under the same switch, send a file without a click. A capture goes up as soon as it is saved; with saving off (`[saving] enabled = false`) the unsaved copy goes up. A recording goes up when it is saved, and every GIF export goes up when it is done; a recording made as a GIF sends only the GIF. When the upload is done, the link replaces the image on the clipboard and a Link copied notification shows it, with Open for the link. A failed upload shows one notification and keeps the file. Both are off by default and do nothing while uploads are off.

```toml
[upload]
enabled = true
after_capture = true
after_recording = true
```

Uploading right after a capture or recording is unverified on a real desktop and against a live host.

What leaves your machine is the one file you picked, or with the switches above every new capture or recording, uploaded as `capture.<extension>`, so the file name stays local. The file streams from disk, so a large recording does not have to fit in memory. Anyone with the link can open the file. The [privacy page](/guide/privacy) lists every request Kiekje can make.

### Litterbox

The default provider. [Litterbox](https://litterbox.catbox.moe) takes files up to 1 GB and deletes them after 1, 12, 24 or 72 hours. Kiekje can't delete them earlier.

### Your own host

Any host that takes an HTTP upload can be added as a ShareX custom uploader (`.sxcu`), such as Zipline, XBackBone, Chibisafe or a Worker of your own. **Import .sxcu** in Settings, or `kiekje upload import FILE`, checks the file and copies it to `~/.config/kiekje/uploaders/<name>.sxcu`. The name comes from the file name, in lowercase.

Kiekje reads these fields of the file:

| Field | Meaning |
| --- | --- |
| `RequestMethod` | `POST` (default), `PUT` or `PATCH` |
| `RequestURL` | Where the file goes, `https://` or `http://` |
| `Parameters` | Added to the URL as a query string |
| `Headers` | Sent with the request |
| `Body` | `MultipartFormData` (default) or `Binary`, the file alone |
| `Arguments` | Extra form fields next to the file |
| `FileFormName` | The form field that holds the file, needed for `MultipartFormData` |
| `URL` | Where the link is in the reply: `{json:files[0].url}`, `{response}` or text around them. Defaults to `{response}` |
| `DeletionURL` | Read the same way, when the host returns one |

`{filename}` in a request field becomes `capture.<extension>`. Other ShareX syntax, such as `{regex:...}` or `{random}`, makes the import fail with the field that uses it. Fields Kiekje does not read, such as `ThumbnailURL`, are named after the import.

### Tokens

A token never has to live in a file. On import, Kiekje moves one header that holds a token (`Authorization`, or a name with token, key, secret or password in it) to your keyring and writes `{secret}` in its place. `{secret}` works in any header, parameter, argument or the URL. To set or replace a token later, paste it in Settings next to **Token**, or pipe it in:

```sh
kiekje upload token mine < token.txt
```

A stored token belongs to the uploader name and its host, so an uploader imported again with another `RequestURL` needs its token set again. Kiekje sends a token only over `https://`, or plain `http://` to `localhost`. The keyring is the Secret Service on the session bus, which GNOME Keyring and KWallet provide. Without one, or when more than one header holds a token, the tokens stay in the uploader file. Uploader files are always readable by you only. `kiekje doctor` shows the chosen provider and whether its token is stored.
