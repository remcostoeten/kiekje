mod fdo;

use std::path::PathBuf;

pub use fdo::FdoNotifier;

use crate::capture::{BackendKind, Skipped};
use crate::storage::last_miss::MissReason;
use crate::upload::Expiry;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Saved {
        path: PathBuf,
        width: u32,
        height: u32,
        copied: bool,
    },
    Copied {
        width: u32,
        height: u32,
    },
    SaveFailed {
        reason: String,
        copied: bool,
    },
    CaptureFailed {
        reason: String,
    },
    CaptureFellBack {
        failed: Skipped,
        used: BackendKind,
    },
    ClipboardFailed {
        reason: String,
    },
    GalleryMissed {
        reason: MissReason,
    },
    UpdateAvailable {
        version: String,
        url: String,
    },
    MonitorLost,
    RecordingStarted,
    RecordingSaved {
        path: PathBuf,
    },
    RecordingPartial {
        path: PathBuf,
        reason: String,
    },
    RecordingFailed {
        reason: String,
    },
    RecordingNotPaused {
        reason: String,
    },
    GifExporting {
        path: PathBuf,
    },
    GifSaved {
        path: PathBuf,
        width: u32,
        height: u32,
    },
    GifFailed {
        reason: String,
    },
    TextCopied {
        text: String,
    },
    NoText,
    TextFailed {
        reason: String,
    },
    ConfigUnusable {
        reason: String,
    },
    Uploaded {
        name: String,
        link: String,
        expiry: Option<Expiry>,
        copied: bool,
    },
    UploadFailed {
        name: String,
        reason: String,
    },
}

const PREVIEW_LINES: usize = 3;
const PREVIEW_CHARS: usize = 160;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    File(PathBuf),
    Link(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeAction {
    Open,
    ShowInFolder,
    ExportGif,
}

impl NoticeAction {
    pub const ALL: [Self; 3] = [Self::Open, Self::ShowInFolder, Self::ExportGif];
    pub const FILE: [Self; 2] = [Self::Open, Self::ShowInFolder];

    pub fn id(self) -> &'static str {
        match self {
            Self::Open => "default",
            Self::ShowInFolder => "show-in-folder",
            Self::ExportGif => "export-gif",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::ShowInFolder => "Show in folder",
            Self::ExportGif => "Export GIF",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.id() == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urgency {
    Normal,
    Critical,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub summary: &'static str,
    pub body: String,
    pub icon: &'static str,
    pub image: Option<PathBuf>,
    pub actions: Vec<NoticeAction>,
    pub urgency: Urgency,
}

impl Notice {
    /// The file or link a notice's actions open, when it has one.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let target = notice.target();
    /// ```
    pub fn target(&self) -> Option<Target> {
        match self {
            Self::Saved { path, .. }
            | Self::RecordingSaved { path }
            | Self::RecordingPartial { path, .. }
            | Self::GifSaved { path, .. } => Some(Target::File(path.clone())),
            Self::UpdateAvailable { url, .. } | Self::Uploaded { link: url, .. } => {
                Some(Target::Link(url.clone()))
            }
            Self::Copied { .. }
            | Self::SaveFailed { .. }
            | Self::CaptureFailed { .. }
            | Self::CaptureFellBack { .. }
            | Self::ClipboardFailed { .. }
            | Self::GalleryMissed { .. }
            | Self::MonitorLost
            | Self::RecordingStarted
            | Self::RecordingFailed { .. }
            | Self::RecordingNotPaused { .. }
            | Self::GifExporting { .. }
            | Self::GifFailed { .. }
            | Self::TextCopied { .. }
            | Self::NoText
            | Self::TextFailed { .. }
            | Self::ConfigUnusable { .. }
            | Self::UploadFailed { .. } => None,
        }
    }

    /// Turns a capture outcome into notification text, image and actions.
    ///
    /// The body is escaped, because notification daemons may read it as markup.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let content = Notice::Copied { width: 640, height: 480 }.content();
    /// assert_eq!(content.summary, "Screenshot copied");
    /// ```
    pub fn content(&self) -> Content {
        match self {
            Self::Saved {
                path,
                width,
                height,
                copied,
            } => {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let clipboard = if *copied {
                    ", copied to the clipboard"
                } else {
                    ""
                };
                Content {
                    summary: "Screenshot saved",
                    body: escape(&format!("{name}\n{width} x {height}{clipboard}")),
                    icon: "camera-photo",
                    image: Some(path.clone()),
                    actions: NoticeAction::FILE.to_vec(),
                    urgency: Urgency::Normal,
                }
            }
            Self::Copied { width, height } => Content {
                summary: "Screenshot copied",
                body: escape(&format!("{width} x {height} on the clipboard, not saved")),
                icon: "camera-photo",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Normal,
            },
            Self::SaveFailed { reason, copied } => {
                let clipboard = if *copied {
                    "\nThe image is still on the clipboard."
                } else {
                    ""
                };
                Content {
                    summary: "Screenshot not saved",
                    body: escape(&format!("{reason}{clipboard}")),
                    icon: "dialog-error",
                    image: None,
                    actions: Vec::new(),
                    urgency: Urgency::Critical,
                }
            }
            Self::CaptureFailed { reason } => Content {
                summary: "Screenshot failed",
                body: escape(reason),
                icon: "dialog-error",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Critical,
            },
            Self::CaptureFellBack { failed, used } => Content {
                summary: "Capture used a fallback",
                body: escape(&fell_back(failed, *used)),
                icon: "dialog-warning",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Normal,
            },
            Self::ClipboardFailed { reason } => Content {
                summary: "Screenshot not copied",
                body: escape(reason),
                icon: "dialog-error",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Critical,
            },
            Self::GalleryMissed { reason } => Content {
                summary: "Capture not in the gallery",
                body: escape(&format!(
                    "The capture worked, but the gallery does not list it. {}\nTo fix it, {}.",
                    reason.explanation(),
                    reason.fix()
                )),
                icon: "dialog-warning",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Normal,
            },
            Self::UpdateAvailable { version, url } => Content {
                summary: "Kiekje update available",
                body: escape(&format!(
                    "Kiekje {version} is out. This is {}.\n{url}",
                    env!("CARGO_PKG_VERSION")
                )),
                icon: "software-update-available",
                image: None,
                actions: vec![NoticeAction::Open],
                urgency: Urgency::Normal,
            },
            Self::MonitorLost => Content {
                summary: "Screenshot cancelled",
                body: "A monitor was disconnected. The capture was cancelled.".to_owned(),
                icon: "dialog-warning",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Normal,
            },
            Self::RecordingStarted => Content {
                summary: "Recording",
                body: "Pick Stop recording in the tray menu or run kiekje record again to finish."
                    .to_owned(),
                icon: "media-record",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Normal,
            },
            Self::RecordingSaved { path } => Content {
                summary: "Recording saved",
                body: escape(&format!(
                    "{}\nExport GIF makes a looping GIF of the first 30 seconds.",
                    file_name(path)
                )),
                icon: "video-x-generic",
                image: None,
                actions: NoticeAction::ALL.to_vec(),
                urgency: Urgency::Normal,
            },
            Self::RecordingPartial { path, reason } => Content {
                summary: "Recording ended early",
                body: escape(&format!("{} was kept. {reason}", file_name(path))),
                icon: "dialog-warning",
                image: None,
                actions: NoticeAction::FILE.to_vec(),
                urgency: Urgency::Critical,
            },
            Self::RecordingFailed { reason } => Content {
                summary: "Recording failed",
                body: escape(reason),
                icon: "dialog-error",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Critical,
            },
            Self::RecordingNotPaused { reason } => Content {
                summary: "Recording not paused",
                body: escape(&format!("The recording goes on. {reason}")),
                icon: "dialog-warning",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Normal,
            },
            Self::GifExporting { path } => Content {
                summary: "Exporting GIF",
                body: escape(&format!(
                    "{}\nThis takes a moment; the GIF lands next to the recording.",
                    file_name(path)
                )),
                icon: "image-x-generic",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Normal,
            },
            Self::GifSaved {
                path,
                width,
                height,
            } => Content {
                summary: "GIF saved",
                body: escape(&format!("{}\n{width} x {height}", file_name(path))),
                icon: "image-x-generic",
                image: Some(path.clone()),
                actions: NoticeAction::FILE.to_vec(),
                urgency: Urgency::Normal,
            },
            Self::GifFailed { reason } => Content {
                summary: "GIF not made",
                body: escape(reason),
                icon: "dialog-error",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Critical,
            },
            Self::TextCopied { text } => Content {
                summary: "Text copied",
                body: escape(&preview(text)),
                icon: "edit-copy",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Normal,
            },
            Self::NoText => Content {
                summary: "No text found",
                body: "Kiekje read no text in the region. The clipboard is unchanged.".to_owned(),
                icon: "dialog-information",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Normal,
            },
            Self::TextFailed { reason } => Content {
                summary: "Text not copied",
                body: escape(reason),
                icon: "dialog-error",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Critical,
            },
            Self::ConfigUnusable { reason } => Content {
                summary: "Settings not loaded",
                body: escape(&format!(
                    "Kiekje uses the default settings until config.toml is fixed. {}",
                    reason.split_whitespace().collect::<Vec<_>>().join(" ")
                )),
                icon: "dialog-warning",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Critical,
            },
            Self::Uploaded {
                name,
                link,
                expiry,
                copied,
            } => {
                let (summary, done) = if *copied {
                    ("Link copied", "Copied the link to")
                } else {
                    ("Uploaded, link not copied", "Uploaded")
                };
                let expires = expiry.map_or_else(String::new, |expiry| {
                    format!("; it expires after {}", expiry.label())
                });
                Content {
                    summary,
                    body: escape(&format!("{done} {name}{expires}\n{link}")),
                    icon: "edit-copy",
                    image: None,
                    actions: vec![NoticeAction::Open],
                    urgency: Urgency::Normal,
                }
            }
            Self::UploadFailed { name, reason } => Content {
                summary: "Not uploaded",
                body: escape(&format!("{name} was not uploaded: {reason}")),
                icon: "dialog-error",
                image: None,
                actions: Vec::new(),
                urgency: Urgency::Critical,
            },
        }
    }
}

fn fell_back(failed: &Skipped, used: BackendKind) -> String {
    let through = match used {
        BackendKind::Portal => format!("the slower {used}"),
        BackendKind::Kwin | BackendKind::ExtImageCopy | BackendKind::WlrScreencopy => {
            used.to_string()
        }
    };
    let reason = &failed.reason;
    let backend = failed.backend;
    let mut body = format!("The capture worked through {through}. {backend} failed: {reason}.");
    if let Some(fix) = failed.kind.fix() {
        body.push_str(&format!("\nTo fix it, {fix}."));
    }
    body
}

fn preview(text: &str) -> String {
    let lines = text.lines().count();
    let mut shown: String = text
        .lines()
        .take(PREVIEW_LINES)
        .collect::<Vec<_>>()
        .join("\n");
    if shown.chars().count() > PREVIEW_CHARS {
        shown = shown.chars().take(PREVIEW_CHARS).collect::<String>() + "…";
    } else if lines > PREVIEW_LINES {
        shown.push('…');
    }
    shown
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::CaptureError;

    #[test]
    fn shows_a_saved_capture_with_its_image_and_actions() {
        let content = Notice::Saved {
            path: PathBuf::from("/shots/kiekje-region.png"),
            width: 300,
            height: 200,
            copied: true,
        }
        .content();
        assert_eq!(content.summary, "Screenshot saved");
        assert_eq!(
            content.body,
            "kiekje-region.png\n300 x 200, copied to the clipboard"
        );
        assert_eq!(
            content.image,
            Some(PathBuf::from("/shots/kiekje-region.png"))
        );
        assert_eq!(content.actions, NoticeAction::FILE.to_vec());
    }

    #[test]
    fn offers_a_gif_export_on_a_saved_recording() {
        let notice = Notice::RecordingSaved {
            path: PathBuf::from("/videos/kiekje-recording.webm"),
        };
        let content = notice.content();
        assert_eq!(content.summary, "Recording saved");
        assert!(content.body.starts_with("kiekje-recording.webm\n"));
        assert_eq!(content.image, None);
        assert_eq!(
            content.actions,
            vec![
                NoticeAction::Open,
                NoticeAction::ShowInFolder,
                NoticeAction::ExportGif
            ]
        );
        assert_eq!(
            notice.target(),
            Some(Target::File(PathBuf::from("/videos/kiekje-recording.webm")))
        );
    }

    #[test]
    fn shows_a_saved_gif_with_its_image_and_size() {
        let notice = Notice::GifSaved {
            path: PathBuf::from("/videos/kiekje-recording.gif"),
            width: 800,
            height: 450,
        };
        let content = notice.content();
        assert_eq!(content.summary, "GIF saved");
        assert_eq!(content.body, "kiekje-recording.gif\n800 x 450");
        assert_eq!(
            content.image,
            Some(PathBuf::from("/videos/kiekje-recording.gif"))
        );
        assert_eq!(content.actions, NoticeAction::FILE.to_vec());
        assert_eq!(
            notice.target(),
            Some(Target::File(PathBuf::from("/videos/kiekje-recording.gif")))
        );
    }

    #[test]
    fn announces_an_export_without_actions_and_a_failure_as_critical() {
        let exporting = Notice::GifExporting {
            path: PathBuf::from("/videos/kiekje-recording.webm"),
        };
        assert_eq!(exporting.content().summary, "Exporting GIF");
        assert!(exporting.content().actions.is_empty());
        assert_eq!(exporting.target(), None);
        let failed = Notice::GifFailed {
            reason: "no frames".into(),
        }
        .content();
        assert_eq!(failed.urgency, Urgency::Critical);
        assert_eq!(failed.body, "no frames");
    }

    #[test]
    fn copies_without_actions() {
        let content = Notice::Copied {
            width: 1,
            height: 1,
        }
        .content();
        assert!(content.actions.is_empty());
    }

    #[test]
    fn marks_failures_critical() {
        let content = Notice::SaveFailed {
            reason: "Read-only file system".into(),
            copied: true,
        }
        .content();
        assert_eq!(content.urgency, Urgency::Critical);
        assert!(content.body.ends_with("still on the clipboard."));
    }

    #[test]
    fn escapes_markup_in_reasons_and_file_names() {
        let content = Notice::CaptureFailed {
            reason: "<b>&</b>".into(),
        }
        .content();
        assert_eq!(content.body, "&lt;b&gt;&amp;&lt;/b&gt;");
    }

    #[test]
    fn says_the_capture_worked_why_it_fell_back_and_the_fix() {
        let notice = Notice::CaptureFellBack {
            failed: Skipped::new(BackendKind::Kwin, &CaptureError::Unauthorized).unwrap(),
            used: BackendKind::Portal,
        };
        let content = notice.content();
        assert_eq!(content.summary, "Capture used a fallback");
        assert_eq!(
            content.body,
            "The capture worked through the slower xdg-desktop-portal. kwin-screenshot2 failed: KWin refused ScreenShot2 access.\nTo fix it, run kiekje install-desktop-file."
        );
        assert_eq!(content.urgency, Urgency::Normal);
        assert_eq!(notice.target(), None);
    }

    #[test]
    fn names_no_fix_for_a_fallback_the_user_cannot_fix() {
        let content = Notice::CaptureFellBack {
            failed: Skipped::new(
                BackendKind::ExtImageCopy,
                &CaptureError::Wayland("<x>".into()),
            )
            .unwrap(),
            used: BackendKind::WlrScreencopy,
        }
        .content();
        assert_eq!(
            content.body,
            "The capture worked through wlr-screencopy. ext-image-copy-capture failed: Wayland error: &lt;x&gt;."
        );
    }

    #[test]
    fn says_a_capture_missed_the_gallery_why_and_how_to_import_it() {
        let notice = Notice::GalleryMissed {
            reason: MissReason::Newer,
        };
        let content = notice.content();
        assert_eq!(content.summary, "Capture not in the gallery");
        assert_eq!(
            content.body,
            "The capture worked, but the gallery does not list it. A newer Kiekje wrote the library, so this build can't add to it.\nTo fix it, install the Kiekje build that wrote the library or a newer one, then run kiekje import."
        );
        assert_eq!(content.urgency, Urgency::Normal);
        assert_eq!(notice.target(), None);
    }

    #[test]
    fn opens_the_release_page_of_an_update() {
        let notice = Notice::UpdateAvailable {
            version: "0.1.0-alpha.6".into(),
            url: "https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.6".into(),
        };
        let content = notice.content();
        assert!(content.body.contains("Kiekje 0.1.0-alpha.6 is out."));
        assert!(content.body.ends_with("/releases/tag/v0.1.0-alpha.6"));
        assert_eq!(content.actions, vec![NoticeAction::Open]);
        assert_eq!(
            notice.target(),
            Some(Target::Link(
                "https://github.com/remcostoeten/kiekje/releases/tag/v0.1.0-alpha.6".into()
            ))
        );
    }

    #[test]
    fn says_a_disconnected_monitor_cancelled_the_capture() {
        let content = Notice::MonitorLost.content();
        assert_eq!(
            content.body,
            "A monitor was disconnected. The capture was cancelled."
        );
        assert!(content.actions.is_empty());
        assert_eq!(Notice::MonitorLost.target(), None);
    }

    #[test]
    fn previews_copied_text_in_at_most_three_lines() {
        let content = Notice::TextCopied {
            text: "one\ntwo <b>\nthree\nfour".into(),
        }
        .content();
        assert_eq!(content.summary, "Text copied");
        assert_eq!(content.body, "one\ntwo &lt;b&gt;\nthree…");
        let long = Notice::TextCopied {
            text: "x".repeat(400),
        }
        .content();
        assert_eq!(long.body.chars().count(), PREVIEW_CHARS + 1);
    }

    #[test]
    fn says_the_defaults_apply_when_the_config_is_unusable() {
        let content = Notice::ConfigUnusable {
            reason: "config.toml is not valid:\n  |\n1 | version =".into(),
        }
        .content();
        assert_eq!(content.summary, "Settings not loaded");
        assert!(
            content
                .body
                .ends_with("config.toml is not valid: | 1 | version =")
        );
        assert_eq!(content.urgency, Urgency::Critical);
    }

    #[test]
    fn opens_the_link_of_an_upload_and_names_the_expiry() {
        let notice = Notice::Uploaded {
            name: "kiekje-region.png".into(),
            link: "https://litter.catbox.moe/abc123.png".into(),
            expiry: Some(Expiry::Hour),
            copied: true,
        };
        let content = notice.content();
        assert_eq!(content.summary, "Link copied");
        assert_eq!(
            content.body,
            "Copied the link to kiekje-region.png; it expires after 1 hour\nhttps://litter.catbox.moe/abc123.png"
        );
        assert_eq!(content.actions, vec![NoticeAction::Open]);
        assert_eq!(
            notice.target(),
            Some(Target::Link("https://litter.catbox.moe/abc123.png".into()))
        );
        let uncopied = Notice::Uploaded {
            name: "kiekje-region.png".into(),
            link: "https://litter.catbox.moe/abc123.png".into(),
            expiry: None,
            copied: false,
        }
        .content();
        assert_eq!(uncopied.summary, "Uploaded, link not copied");
        assert!(uncopied.body.starts_with("Uploaded kiekje-region.png\n"));
        let failed = Notice::UploadFailed {
            name: "kiekje-recording.webm".into(),
            reason: "the host did not return a link".into(),
        };
        assert_eq!(failed.content().urgency, Urgency::Critical);
        assert_eq!(failed.target(), None);
    }

    #[test]
    fn parses_every_action_from_its_id() {
        for action in NoticeAction::ALL {
            assert_eq!(NoticeAction::parse(action.id()), Some(action));
        }
        assert_eq!(NoticeAction::parse("delete"), None);
    }
}
