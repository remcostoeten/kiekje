pub mod clipboard;

use std::fs;
use std::path::PathBuf;

use gtk::prelude::*;

use crate::backends::detect::{self, Environment, LAYER_SHELL};
use crate::backends::windows::{self, WindowSourceKind};
use crate::backends::{Capabilities, backend, candidates};
use crate::capture::monitors::{gdk_monitors, monitor_info};
use crate::capture::{BackendChoice, BackendKind};
use crate::config::{self, Config};
use crate::desktop_file;
use crate::ids::APP_ID;
use crate::ocr::{self, Language};
use crate::overlay;
use crate::pin::{self, Stacking};
use crate::record;
use crate::shortcuts::hyprland;
use crate::storage::{
    self,
    last_fallback::{self, LastFallback},
    last_miss::{self, LastMiss},
};
use crate::style::{Style, pad};
use crate::ui::fonts::{self, FontError};
use crate::upload::{self, Provider, secret};
use clipboard::ClipboardManager;

const BINARY: &str = env!("CARGO_PKG_NAME");
const LABEL_WIDTH: usize = 18;
const BACKEND_WIDTH: usize = 24;
const ROLE_WIDTH: usize = 12;
const PORTALS: [&str; 3] = ["Screenshot", "ScreenCast", "GlobalShortcuts"];
const TRAY_WATCHER: &str = "org.kde.StatusNotifierWatcher";
const BACKENDS: [BackendKind; 4] = [
    BackendKind::Kwin,
    BackendKind::ExtImageCopy,
    BackendKind::WlrScreencopy,
    BackendKind::Portal,
];

enum Overlay {
    LayerShell,
    LayerShellUnusable,
    Fullscreen,
}

enum KwinAccess {
    Ready,
    Stale(PathBuf),
    Missing,
}

enum HyprlandBinds {
    Sourced,
    NotSourced,
    NotWritten,
}

enum Severity {
    Warning,
    Error,
}

struct Problem {
    severity: Severity,
    message: String,
    fix: Option<String>,
}

struct Monitor {
    connector: String,
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    scale: f64,
}

struct Bus {
    daemon_running: bool,
    tray_host: bool,
    portals: Vec<(&'static str, Option<u32>)>,
}

struct Report {
    session_type: String,
    desktop: String,
    overlay: Option<Overlay>,
    pins: Option<Stacking>,
    monitors: Vec<Monitor>,
    bus: Result<Bus, zbus::Error>,
    available: Vec<(BackendKind, Capabilities)>,
    kwin_present: bool,
    kwin_access: Option<KwinAccess>,
    last_fallback: Option<LastFallback>,
    last_miss: Option<LastMiss>,
    window_snap: Option<WindowSourceKind>,
    config_path: PathBuf,
    config: Result<Option<Config>, config::ConfigError>,
    hyprland: Option<HyprlandBinds>,
    fonts: Vec<Result<PathBuf, FontError>>,
    clipboard_manager: Option<ClipboardManager>,
    recording: Result<record::Encoders, record::GstError>,
    mp4: Result<record::Encoders, record::GstError>,
    text: Result<TextSupport, ocr::OcrError>,
    upload: UploadState,
}

enum UploadState {
    Off,
    Ready {
        provider: String,
        host: String,
        token: TokenState,
    },
    Broken {
        provider: String,
        reason: String,
    },
}

enum TokenState {
    NotNeeded,
    Stored,
    Missing,
    Unreadable(String),
}

struct TextSupport {
    version: String,
    installed: Vec<Language>,
    chosen: Vec<Language>,
}

impl TextSupport {
    fn missing(&self) -> Vec<&Language> {
        self.chosen
            .iter()
            .filter(|language| !self.installed.contains(language))
            .collect()
    }
}

/// Prints the capabilities this session exposes, followed by every problem and its fix.
///
/// # Examples
///
/// ```ignore
/// doctor::run();
/// ```
pub fn run() {
    print!("{}", render(&collect(), &Style::stdout()));
}

fn collect() -> Report {
    let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| "unset".into());
    let gtk_ready = gtk::init().is_ok();
    let environment = detect::probe();

    let overlay = gtk_ready.then(|| overlay_mode(&environment));
    let monitors = if gtk_ready {
        gdk_monitors()
            .iter()
            .map(|monitor| {
                let info = monitor_info(monitor);
                Monitor {
                    connector: info.connector,
                    width: info.logical.width,
                    height: info.logical.height,
                    x: info.logical.x,
                    y: info.logical.y,
                    scale: monitor.scale(),
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    let bus = detect::session_bus().map(|connection| Bus {
        daemon_running: detect::name_has_owner(&connection, APP_ID),
        tray_host: detect::name_has_owner(&connection, TRAY_WATCHER),
        portals: PORTALS
            .iter()
            .map(|interface| (*interface, detect::portal_version(&connection, interface)))
            .collect(),
    });

    let config_path = config::path();
    let available = candidates(BackendChoice::Auto, &environment)
        .into_iter()
        .map(|kind| (kind, backend(kind).capabilities()))
        .collect();

    let config = config::load_from(&config_path);
    let audio = match &config {
        Ok(Some(config)) => config.recording,
        Ok(None) | Err(_) => config::Recording::default(),
    };
    let chosen = match &config {
        Ok(Some(config)) => config.text.languages.clone(),
        Ok(None) | Err(_) => config::Text::default().languages,
    };
    let upload_settings = match &config {
        Ok(Some(config)) => config.upload.clone(),
        Ok(None) | Err(_) => config::Upload::default(),
    };
    Report {
        session_type: variable("XDG_SESSION_TYPE"),
        desktop: variable("XDG_CURRENT_DESKTOP"),
        overlay,
        pins: gtk_ready.then(pin::stacking),
        monitors,
        bus,
        available,
        kwin_present: environment.has_kwin(),
        kwin_access: environment.has_kwin().then(kwin_access),
        last_fallback: last_fallback::load(),
        last_miss: last_miss::load(),
        window_snap: windows::choose(windows::hyprland::socket_path().is_some(), &environment),
        config,
        config_path,
        hyprland: std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").map(|_| hyprland_binds()),
        fonts: fonts::locate(&fonts::search_dirs()),
        clipboard_manager: clipboard::detect(),
        recording: record::check(audio),
        mp4: record::check(config::Recording {
            format: config::RecordingFormat::Mp4,
            ..audio
        }),
        text: text_support(chosen),
        upload: upload_state(upload_settings),
    }
}

fn upload_state(settings: config::Upload) -> UploadState {
    if !settings.enabled {
        return UploadState::Off;
    }
    let provider = settings.provider;
    match Provider::resolve(&provider, &config::uploaders_dir()) {
        Err(error) => UploadState::Broken {
            provider,
            reason: error.to_string(),
        },
        Ok(resolved) => {
            let token = match &resolved {
                Provider::Custom(uploader) if uploader.needs_secret() => {
                    match secret::exists(&uploader.name, &uploader.host()) {
                        Ok(true) => TokenState::Stored,
                        Ok(false) => TokenState::Missing,
                        Err(error) => TokenState::Unreadable(error.to_string()),
                    }
                }
                Provider::Custom(_) | Provider::Litterbox => TokenState::NotNeeded,
            };
            UploadState::Ready {
                host: resolved.host(),
                provider,
                token,
            }
        }
    }
}

fn upload_line(report: &Report, style: &Style) -> String {
    match &report.upload {
        UploadState::Off => style.dim("off"),
        UploadState::Broken { provider, .. } => style.warn(&format!("{provider}, unusable")),
        UploadState::Ready {
            provider,
            host,
            token,
        } => match token {
            TokenState::NotNeeded => style.good(&format!("{provider}, {host}")),
            TokenState::Stored => style.good(&format!("{provider}, {host}, token in the keyring")),
            TokenState::Missing => style.warn(&format!("{provider}, {host}, no token")),
            TokenState::Unreadable(_) => {
                style.warn(&format!("{provider}, {host}, keyring unavailable"))
            }
        },
    }
}

fn upload_problems(report: &Report) -> Option<Problem> {
    match &report.upload {
        UploadState::Broken { provider, reason } => Some(Problem {
            severity: Severity::Warning,
            message: format!("Uploads can't go to {provider}: {reason}"),
            fix: Some(format!(
                "fix or import {} again, or pick another provider in Settings, General",
                storage::tilde(&upload::custom::path(&config::uploaders_dir(), provider))
            )),
        }),
        UploadState::Ready {
            provider,
            token: TokenState::Missing,
            ..
        } => Some(Problem {
            severity: Severity::Warning,
            message: format!("The {provider} uploader needs a token and none is stored"),
            fix: Some(format!(
                "run kiekje upload token {provider}, or paste it in Settings, General"
            )),
        }),
        UploadState::Ready {
            provider,
            token: TokenState::Unreadable(reason),
            ..
        } => Some(Problem {
            severity: Severity::Warning,
            message: format!("The token for {provider} can't be read: {reason}"),
            fix: Some("start a Secret Service such as GNOME Keyring or KWallet".into()),
        }),
        UploadState::Off | UploadState::Ready { .. } => None,
    }
}

fn text_support(chosen: Vec<Language>) -> Result<TextSupport, ocr::OcrError> {
    Ok(TextSupport {
        version: ocr::version()?,
        installed: ocr::installed_languages()?,
        chosen,
    })
}

fn hyprland_binds() -> HyprlandBinds {
    let include = hyprland::include_path();
    if !include.exists() {
        HyprlandBinds::NotWritten
    } else if hyprland::is_sourced(
        &hyprland::main_config_path(),
        &include,
        &gtk::glib::home_dir(),
    ) {
        HyprlandBinds::Sourced
    } else {
        HyprlandBinds::NotSourced
    }
}

fn overlay_mode(environment: &Environment) -> Overlay {
    if overlay::uses_layer_shell() {
        Overlay::LayerShell
    } else if environment.has_global(LAYER_SHELL) {
        Overlay::LayerShellUnusable
    } else {
        Overlay::Fullscreen
    }
}

fn kwin_access() -> KwinAccess {
    let path = desktop_file::installed_path();
    let Ok(contents) = fs::read_to_string(&path) else {
        return KwinAccess::Missing;
    };
    let current = std::env::current_exe()
        .and_then(|path| path.canonicalize())
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    let exec_matches = contents.lines().any(|line| {
        line.strip_prefix("Exec=")
            .is_some_and(|exec| exec.trim_start_matches('"').starts_with(&current))
    });
    if exec_matches {
        KwinAccess::Ready
    } else {
        KwinAccess::Stale(path)
    }
}

fn unavailable_reason(kind: BackendKind, report: &Report) -> &'static str {
    match kind {
        BackendKind::Kwin => "KWin is not the compositor of this session",
        BackendKind::ExtImageCopy | BackendKind::WlrScreencopy => {
            "this compositor does not offer it"
        }
        BackendKind::Portal if report.bus.is_err() => "no session bus",
        BackendKind::Portal => "no Screenshot portal",
    }
}

fn traits(capabilities: &Capabilities) -> String {
    [
        if capabilities.cursor {
            "can include the pointer"
        } else {
            "no pointer"
        },
        if capabilities.native_resolution {
            "full resolution"
        } else {
            "may be scaled down"
        },
        if capabilities.sandbox_compatible {
            "works in Flatpak"
        } else {
            "not in Flatpak"
        },
    ]
    .join(", ")
}

fn text_capture(report: &Report, style: &Style) -> String {
    match &report.text {
        Ok(support) if support.missing().is_empty() => style.good(&format!(
            "Tesseract {}, {}",
            support.version,
            names(&support.chosen)
        )),
        Ok(support) => style.warn(&format!(
            "Tesseract {}, no data for {}",
            support.version,
            names(support.missing())
        )),
        Err(ocr::OcrError::NotInstalled) => {
            style.warn(&format!("unavailable, {}", ocr::NOT_INSTALLED))
        }
        Err(error) => style.warn(&format!("unavailable, {error}")),
    }
}

fn names<'a>(languages: impl IntoIterator<Item = &'a Language>) -> String {
    languages
        .into_iter()
        .map(Language::as_str)
        .collect::<Vec<_>>()
        .join(" ")
}

fn problems(report: &Report) -> Vec<Problem> {
    let mut found = Vec::new();
    found.extend(upload_problems(report));
    match &report.text {
        Ok(support) if !support.missing().is_empty() => found.push(Problem {
            severity: Severity::Warning,
            message: format!(
                "Text capture has no language data for {}",
                names(support.missing())
            ),
            fix: Some(format!(
                "install the Tesseract data for it, such as tesseract-data-{}, or pick another language in Settings",
                support.missing()[0].as_str()
            )),
        }),
        Ok(_) => {}
        Err(error) => found.push(Problem {
            severity: Severity::Warning,
            message: format!("Text capture is unavailable: {error}"),
            fix: Some("install tesseract and tesseract-data-eng".into()),
        }),
    }
    let reinstall = Some(format!("run {BINARY} install-desktop-file"));

    if report.overlay.is_none() {
        found.push(Problem {
            severity: Severity::Error,
            message: "GTK could not initialize, so there is no overlay".into(),
            fix: Some("run doctor from inside a graphical session".into()),
        });
    }
    if let Some(Overlay::LayerShellUnusable) = report.overlay {
        found.push(Problem {
            severity: Severity::Warning,
            message: "The compositor offers layer-shell but GTK cannot use it, so the overlay uses fullscreen windows".into(),
            fix: None,
        });
    }
    match &report.bus {
        Err(error) => found.push(Problem {
            severity: Severity::Error,
            message: format!("The session bus is unavailable: {error}"),
            fix: None,
        }),
        Ok(bus) => {
            let shortcuts = bus
                .portals
                .iter()
                .any(|(name, version)| *name == "GlobalShortcuts" && version.is_some());
            if !bus.tray_host {
                found.push(Problem {
                    severity: Severity::Warning,
                    message: "No tray host is running, so Kiekje has no tray icon".into(),
                    fix: Some(tray_fix(report).into()),
                });
            }
            if !shortcuts {
                found.push(Problem {
                    severity: Severity::Warning,
                    message: "No GlobalShortcuts portal, so Print and Shift+Print are not bound"
                        .into(),
                    fix: None,
                });
            }
        }
    }
    if report.available.is_empty() {
        found.push(Problem {
            severity: Severity::Error,
            message: "No capture backend is available".into(),
            fix: Some("install xdg-desktop-portal with a backend for this desktop".into()),
        });
    }
    match &report.kwin_access {
        Some(KwinAccess::Missing) => found.push(Problem {
            severity: Severity::Warning,
            message: "KWin only allows ScreenShot2 for an app with a desktop file".into(),
            fix: reinstall,
        }),
        Some(KwinAccess::Stale(path)) => found.push(Problem {
            severity: Severity::Warning,
            message: format!(
                "{} points at another binary, so KWin may refuse ScreenShot2",
                storage::tilde(path)
            ),
            fix: reinstall,
        }),
        Some(KwinAccess::Ready) | None => {}
    }
    found.extend(fallback_problems(report));
    found.extend(miss_problem(report));
    match report.hyprland {
        Some(HyprlandBinds::NotWritten) => found.push(Problem {
            severity: Severity::Warning,
            message:
                "Hyprland registers the shortcuts without keys and the bind file is not written yet"
                    .into(),
            fix: Some(format!("run {BINARY} daemon once, it writes the bind file")),
        }),
        Some(HyprlandBinds::NotSourced) => found.push(Problem {
            severity: Severity::Warning,
            message: "Hyprland does not read Kiekje's bind file, so Print does nothing".into(),
            fix: Some(format!(
                "add `{}` to {}",
                hyprland::source_line(&hyprland::include_path()),
                storage::tilde(&hyprland::main_config_path())
            )),
        }),
        Some(HyprlandBinds::Sourced) | None => {}
    }
    let missing: Vec<String> = report
        .fonts
        .iter()
        .filter_map(|found| found.as_ref().err().map(ToString::to_string))
        .collect();
    if !missing.is_empty() {
        found.push(Problem {
            severity: Severity::Warning,
            message: format!("{}, so the UI uses the system font", missing.join("; ")),
            fix: Some(
                "reinstall the package, which puts the fonts in /usr/share/kiekje/fonts".into(),
            ),
        });
    }
    if let Ok(Some(config)) = &report.config {
        let unknown = config.unknown_keys();
        if !unknown.is_empty() {
            found.push(Problem {
                severity: Severity::Warning,
                message: format!(
                    "This version does not know these config keys and ignores them: {}",
                    unknown.join(", ")
                ),
                fix: Some(format!(
                    "update Kiekje, or remove them from {} if they are typos",
                    storage::tilde(&report.config_path)
                )),
            });
        }
    }
    if let Err(error) = &report.config {
        found.push(Problem {
            severity: Severity::Warning,
            message: format!(
                "The config can't be used, so defaults apply: {}",
                error
                    .to_string()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            fix: Some(format!(
                "fix {} or delete it to get the defaults back",
                storage::tilde(&report.config_path)
            )),
        });
    }
    found
}

fn fallback_problems(report: &Report) -> Vec<Problem> {
    let Some(fallback) = &report.last_fallback else {
        return Vec::new();
    };
    let when = gtk::glib::DateTime::from_unix_local(fallback.unix_seconds)
        .and_then(|time| time.format("%Y-%m-%d %H:%M"))
        .map_or_else(
            |_| "The last capture".to_owned(),
            |time| format!("The capture of {time}"),
        );
    fallback
        .failed
        .iter()
        .filter(|failed| {
            report
                .available
                .iter()
                .any(|(available, _)| *available == failed.backend)
        })
        .map(|failed| Problem {
            severity: Severity::Warning,
            message: format!(
                "{when} fell back from {} to {}: {}",
                failed.backend, fallback.used, failed.reason
            ),
            fix: failed.kind.fix().map(str::to_owned),
        })
        .collect()
}

fn miss_problem(report: &Report) -> Option<Problem> {
    let miss = report.last_miss.as_ref()?;
    let when = gtk::glib::DateTime::from_unix_local(miss.unix_seconds)
        .and_then(|time| time.format("%Y-%m-%d %H:%M"))
        .map_or_else(|_| "lately".to_owned(), |time| format!("on {time}"));
    let missed = match miss.missed {
        0 | 1 => format!("A capture saved {when} is not in the gallery"),
        count => format!("{count} captures are not in the gallery, the last saved {when}"),
    };
    Some(Problem {
        severity: Severity::Warning,
        message: format!("{missed} ({}): {}", storage::tilde(&miss.path), miss.detail),
        fix: Some(miss.reason.fix().to_owned()),
    })
}

fn tray_fix(report: &Report) -> &'static str {
    if report.hyprland.is_some() {
        "add \"tray\" to a modules list in ~/.config/waybar/config.jsonc and restart waybar"
    } else if report.desktop.contains("GNOME") {
        "install the AppIndicator and KStatusNotifierItem Support extension"
    } else {
        "start a panel with a system tray (StatusNotifierItem) area"
    }
}

fn field(style: &Style, label: &str, value: &str) -> String {
    format!("  {}{value}\n", style.dim(&pad(label, LABEL_WIDTH)))
}

fn recording(report: &Report, style: &Style) -> String {
    let screen_cast = report.bus.as_ref().is_ok_and(|bus| {
        bus.portals
            .iter()
            .any(|(name, version)| *name == "ScreenCast" && version.is_some())
    });
    match (&report.recording, screen_cast) {
        (Err(reason), _) => style.warn(&format!("unavailable, {reason}")),
        (Ok(_), false) => style.warn("unavailable, no ScreenCast portal"),
        (Ok(encoders), true) => style.good(&format!("ScreenCast portal, {encoders}")),
    }
}

fn mp4(report: &Report, style: &Style) -> String {
    match &report.mp4 {
        Ok(encoders) => style.good(&format!(
            "H.264 with {}, {} with {}",
            encoders.video.name(),
            encoders.audio.codec(),
            encoders.audio.name()
        )),
        Err(reason) => style.warn(&format!("unavailable, {reason}")),
    }
}

fn render(report: &Report, style: &Style) -> String {
    let mut text = format!(
        "{}  {}\n\n",
        style.accent(&format!("{BINARY} doctor")),
        style.dim(&format!("v{}", env!("CARGO_PKG_VERSION"))),
    );

    text.push_str(&format!("{}\n", style.bold("Session")));
    text.push_str(&field(style, "type", &report.session_type));
    text.push_str(&field(style, "desktop", &report.desktop));
    let overlay = match report.overlay {
        Some(Overlay::LayerShell) => style.good("layer-shell"),
        Some(Overlay::LayerShellUnusable | Overlay::Fullscreen) => "fullscreen windows".into(),
        None => style.error("unavailable"),
    };
    text.push_str(&field(style, "overlay", &overlay));
    if let Some(pins) = report.pins {
        let pins = if pins.stays_on_top() {
            style.good("kept on top")
        } else {
            style.warn("on top not guaranteed")
        };
        text.push_str(&field(style, "pins", &pins));
    }
    let snap = match report.window_snap {
        Some(source) => style.good(&source.to_string()),
        None => style.dim("unavailable, drag to select"),
    };
    text.push_str(&field(style, "window snap", &snap));
    let window = match report.window_snap {
        Some(source) => style.good(&source.to_string()),
        None => style.warn(&format!("unavailable, {}", windows::UNAVAILABLE)),
    };
    text.push_str(&field(style, "window capture", &window));
    if let Ok(bus) = &report.bus {
        let daemon = if bus.daemon_running {
            style.good("running")
        } else {
            style.dim("not running")
        };
        text.push_str(&field(style, "daemon", &daemon));
        let tray = if bus.tray_host {
            style.good("tray host found")
        } else {
            style.warn("no tray host")
        };
        text.push_str(&field(style, "tray", &tray));
    }
    let keeper = match report.clipboard_manager {
        Some(manager) => style.good(manager.name()),
        None => style.warn("none found, copies are lost when Kiekje quits"),
    };
    text.push_str(&field(style, "clipboard", &keeper));
    text.push_str(&field(style, "recording", &recording(report, style)));
    text.push_str(&field(style, "mp4 recording", &mp4(report, style)));
    text.push_str(&field(style, "text capture", &text_capture(report, style)));
    text.push_str(&field(style, "upload", &upload_line(report, style)));
    if report.kwin_present {
        let access = match report.kwin_access {
            Some(KwinAccess::Ready) => style.good("desktop file installed"),
            Some(KwinAccess::Stale(_)) => style.warn("desktop file outdated"),
            Some(KwinAccess::Missing) | None => style.warn("no desktop file"),
        };
        text.push_str(&field(style, "kwin access", &access));
    }
    if let Some(binds) = &report.hyprland {
        let state = match binds {
            HyprlandBinds::Sourced => style.good("sourced"),
            HyprlandBinds::NotSourced => style.warn("not sourced"),
            HyprlandBinds::NotWritten => style.warn("not written"),
        };
        text.push_str(&field(style, "hyprland binds", &state));
    }
    text.push('\n');

    text.push_str(&format!("{}\n", style.bold("Storage")));
    let path = storage::tilde(&report.config_path);
    let (status, effective) = match &report.config {
        Ok(Some(config)) => (path, config.clone()),
        Ok(None) => (
            format!("{path} {}", style.dim("(not written yet)")),
            Config::default(),
        ),
        Err(_) => (
            format!("{path} {}", style.warn("(invalid)")),
            Config::default(),
        ),
    };
    text.push_str(&field(style, "config", &status));
    let fonts = if report.fonts.iter().all(Result::is_ok) {
        "Geist and Geist Mono".to_owned()
    } else {
        style.warn("missing, system font used")
    };
    text.push_str(&field(style, "fonts", &fonts));
    text.push_str(&field(
        style,
        "folder",
        &storage::tilde(&effective.storage.captures_dir()),
    ));
    text.push_str(&field(
        style,
        "file name",
        &format!("{}.png", effective.storage.filename),
    ));
    text.push('\n');

    text.push_str(&format!("{}\n", style.bold("Monitors")));
    if report.monitors.is_empty() {
        text.push_str(&format!("  {}\n", style.dim("none found")));
    }
    for monitor in &report.monitors {
        let geometry = format!(
            "{}x{} at {},{}, scale {}",
            monitor.width, monitor.height, monitor.x, monitor.y, monitor.scale
        );
        text.push_str(&field(style, &monitor.connector, &geometry));
    }
    text.push('\n');

    if let Ok(bus) = &report.bus {
        text.push_str(&format!("{}\n", style.bold("Portals")));
        for (name, version) in &bus.portals {
            let value = version.map_or_else(
                || style.error("unavailable"),
                |version| format!("v{version}"),
            );
            text.push_str(&field(style, name, &value));
        }
        text.push('\n');
    }

    text.push_str(&format!("{}\n", style.bold("Capture backends")));
    for (index, (kind, capabilities)) in report.available.iter().enumerate() {
        let role = if index == 0 { "used first" } else { "fallback" };
        text.push_str(&format!(
            "  {} {}{}{}\n",
            style.good("●"),
            style.bold(&pad(&kind.to_string(), BACKEND_WIDTH)),
            pad(role, ROLE_WIDTH),
            style.dim(&traits(capabilities)),
        ));
    }
    for kind in BACKENDS.into_iter().filter(|kind| {
        report
            .available
            .iter()
            .all(|(available, _)| available != kind)
    }) {
        text.push_str(&format!(
            "  {} {}{}\n",
            style.dim("○"),
            style.dim(&pad(&kind.to_string(), BACKEND_WIDTH)),
            style.dim(unavailable_reason(kind, report)),
        ));
    }
    if !report.available.is_empty() {
        text.push_str(&format!(
            "  {}\n",
            style.dim("If the first one fails, the next one down takes over.")
        ));
    }
    text.push('\n');

    let found = problems(report);
    if found.is_empty() {
        text.push_str(&format!("{}\n\n", style.good("No problems found.")));
        return text;
    }
    text.push_str(&format!("{}\n", style.bold("Problems")));
    for problem in found {
        let mark = match problem.severity {
            Severity::Warning => style.warn("!"),
            Severity::Error => style.error("✗"),
        };
        text.push_str(&format!("  {mark} {}\n", problem.message));
        if let Some(fix) = problem.fix {
            text.push_str(&format!("    {}\n", style.dim(&fix)));
        }
    }
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{CaptureError, Skipped};

    const PLAIN: Style = Style { color: false };

    fn report() -> Report {
        Report {
            session_type: "wayland".into(),
            desktop: "KDE".into(),
            overlay: Some(Overlay::LayerShell),
            pins: Some(Stacking::Layer),
            monitors: vec![Monitor {
                connector: "DP-2".into(),
                width: 3840,
                height: 2160,
                x: 0,
                y: 0,
                scale: 1.0,
            }],
            bus: Ok(Bus {
                daemon_running: false,
                tray_host: true,
                portals: PORTALS.iter().map(|name| (*name, Some(2))).collect(),
            }),
            available: vec![(BackendKind::Kwin, backend(BackendKind::Kwin).capabilities())],
            kwin_present: true,
            kwin_access: Some(KwinAccess::Ready),
            last_fallback: None,
            last_miss: None,
            window_snap: Some(WindowSourceKind::Kwin),
            config_path: PathBuf::from("/etc/kiekje/config.toml"),
            config: Ok(None),
            hyprland: None,
            fonts: fonts::FILES
                .iter()
                .map(|file| Ok(PathBuf::from(file)))
                .collect(),
            clipboard_manager: Some(ClipboardManager::Klipper),
            recording: Ok(record::Encoders {
                video: record::VideoEncoder::Vp8,
                audio: record::AudioEncoder::Opus,
            }),
            mp4: Ok(record::Encoders {
                video: record::VideoEncoder::VaH264,
                audio: record::AudioEncoder::FdkAac,
            }),
            text: Ok(TextSupport {
                version: "5.5.0".into(),
                installed: vec![Language::english()],
                chosen: vec![Language::english()],
            }),
            upload: UploadState::Off,
        }
    }

    #[test]
    fn reports_the_upload_provider_and_a_missing_token() {
        assert!(render(&report(), &PLAIN).contains("upload            off"));
        let mut missing = report();
        missing.upload = UploadState::Ready {
            provider: "mine".into(),
            host: "i.example.dev".into(),
            token: TokenState::Missing,
        };
        let text = render(&missing, &PLAIN);
        assert!(text.contains("upload            mine, i.example.dev, no token"));
        assert!(text.contains("run kiekje upload token mine"));
        let mut broken = report();
        broken.upload = UploadState::Broken {
            provider: "gone".into(),
            reason: "could not read it".into(),
        };
        assert!(render(&broken, &PLAIN).contains("Uploads can't go to gone"));
    }

    #[test]
    fn lists_text_capture_with_its_languages_or_why_not() {
        assert!(render(&report(), &PLAIN).contains("text capture      Tesseract 5.5.0, eng"));
        let mut dutch = report();
        if let Ok(support) = &mut dutch.text {
            support
                .chosen
                .push(Language::try_from("nld".to_owned()).unwrap());
        }
        let rendered = render(&dutch, &PLAIN);
        assert!(rendered.contains("text capture      Tesseract 5.5.0, no data for nld"));
        assert!(rendered.contains("tesseract-data-nld"));
        let mut bare = report();
        bare.text = Err(ocr::OcrError::NotInstalled);
        assert!(
            render(&bare, &PLAIN)
                .contains("text capture      unavailable, Tesseract is not installed")
        );
    }

    #[test]
    fn lists_mp4_recording_with_its_encoders_or_why_not() {
        assert!(
            render(&report(), &PLAIN)
                .contains("mp4 recording     H.264 with vah264enc, AAC with fdkaacenc")
        );
        let mut bare = report();
        bare.mp4 = Err(record::GstError::MissingElement {
            element: "x264enc".into(),
            package: "the GStreamer ugly plugins",
        });
        assert!(render(&bare, &PLAIN).contains(
            "mp4 recording     unavailable, GStreamer has no x264enc element, install the GStreamer ugly plugins"
        ));
    }

    #[test]
    fn says_why_recording_is_unavailable() {
        assert!(
            render(&report(), &PLAIN)
                .contains("recording         ScreenCast portal, WebM, VP8 and Opus")
        );
        let mut bare = report();
        bare.recording = Err(record::GstError::NotInstalled);
        assert!(
            render(&bare, &PLAIN)
                .contains("recording         unavailable, GStreamer is not installed")
        );
        let mut portalless = report();
        if let Ok(bus) = &mut portalless.bus {
            bus.portals.retain(|(name, _)| *name != "ScreenCast");
        }
        assert!(
            render(&portalless, &PLAIN)
                .contains("recording         unavailable, no ScreenCast portal")
        );
    }

    #[test]
    fn names_the_source_line_when_hyprland_ignores_the_binds() {
        let mut hypr = report();
        hypr.hyprland = Some(HyprlandBinds::NotSourced);
        let text = render(&hypr, &PLAIN);
        assert!(text.contains("hyprland binds    not sourced"));
        assert!(text.contains("! Hyprland does not read Kiekje's bind file"));
        assert!(text.contains("source = "));
    }

    #[test]
    fn stays_quiet_when_hyprland_sources_the_binds() {
        let mut hypr = report();
        hypr.hyprland = Some(HyprlandBinds::Sourced);
        let text = render(&hypr, &PLAIN);
        assert!(text.contains("hyprland binds    sourced"));
        assert!(text.contains("No problems found."));
    }

    #[test]
    fn lists_unavailable_backends_with_a_reason() {
        let text = render(&report(), &PLAIN);
        assert!(text.contains(
            "● kwin-screenshot2        used first  can include the pointer, full resolution, not in Flatpak"
        ));
        assert!(text.contains("○ wlr-screencopy          this compositor does not offer it"));
        assert!(text.contains("○ xdg-desktop-portal      no Screenshot portal"));
    }

    #[test]
    fn reports_no_problems_for_a_ready_session() {
        assert!(render(&report(), &PLAIN).contains("No problems found."));
    }

    #[test]
    fn names_the_fix_for_a_stale_desktop_file() {
        let mut stale = report();
        stale.kwin_access = Some(KwinAccess::Stale(PathBuf::from("/tmp/kiekje.desktop")));
        let text = render(&stale, &PLAIN);
        assert!(text.contains("! /tmp/kiekje.desktop points at another binary"));
        assert!(text.contains(&format!("run {BINARY} install-desktop-file")));
    }

    fn refused_by_kwin() -> LastFallback {
        LastFallback {
            unix_seconds: 1_796_000_000,
            used: BackendKind::Portal,
            failed: vec![Skipped::new(BackendKind::Kwin, &CaptureError::Unauthorized).unwrap()],
        }
    }

    #[test]
    fn shows_the_last_fallback_with_its_backend_time_reason_and_fix() {
        let mut fallen = report();
        fallen.last_fallback = Some(refused_by_kwin());
        let text = render(&fallen, &PLAIN);
        let time = gtk::glib::DateTime::from_unix_local(1_796_000_000)
            .and_then(|time| time.format("%Y-%m-%d %H:%M"))
            .unwrap();
        assert!(text.contains(&format!(
            "! The capture of {time} fell back from kwin-screenshot2 to xdg-desktop-portal: KWin refused ScreenShot2 access\n    run kiekje install-desktop-file\n"
        )));
    }

    #[test]
    fn reports_no_fallback_of_a_backend_this_session_lacks() {
        let mut gnome = report();
        gnome.available = vec![(
            BackendKind::Portal,
            backend(BackendKind::Portal).capabilities(),
        )];
        gnome.last_fallback = Some(refused_by_kwin());
        assert!(render(&gnome, &PLAIN).contains("No problems found."));
    }

    #[test]
    fn shows_how_many_captures_missed_the_gallery_and_how_to_import_them() {
        let mut missed = report();
        missed.last_miss = Some(LastMiss {
            unix_seconds: 1_796_000_000,
            reason: last_miss::MissReason::Newer,
            detail: "the library was written by a newer build (schema 9, this build reads up to 4)"
                .into(),
            path: PathBuf::from("/shots/kiekje-region.png"),
            missed: 109,
        });
        let text = render(&missed, &PLAIN);
        let time = gtk::glib::DateTime::from_unix_local(1_796_000_000)
            .and_then(|time| time.format("%Y-%m-%d %H:%M"))
            .unwrap();
        assert!(text.contains(&format!(
            "! 109 captures are not in the gallery, the last saved on {time} (/shots/kiekje-region.png): the library was written by a newer build (schema 9, this build reads up to 4)\n    install the Kiekje build that wrote the library or a newer one, then run kiekje import\n"
        )));
    }

    #[test]
    fn names_a_single_capture_that_missed_the_gallery() {
        let mut missed = report();
        missed.last_miss = Some(LastMiss {
            unix_seconds: 1_796_000_000,
            reason: last_miss::MissReason::WriteFailed,
            detail: "library database: disk I/O error".into(),
            path: PathBuf::from("/shots/a.png"),
            missed: 1,
        });
        let text = render(&missed, &PLAIN);
        assert!(text.contains("! A capture saved on "));
        assert!(
            text.contains("is not in the gallery (/shots/a.png): library database: disk I/O error")
        );
        assert!(text.contains("run kiekje import to add the missed files"));
    }

    #[test]
    fn shows_the_default_storage_when_no_config_exists() {
        let text = render(&report(), &PLAIN);
        assert!(text.contains("/etc/kiekje/config.toml (not written yet)"));
        assert!(text.contains("kiekje-{mode}-{date}-{time}.png"));
    }

    #[test]
    fn warns_about_an_invalid_config() {
        let mut invalid = report();
        invalid.config = Err(config::ConfigError::Migrate {
            path: PathBuf::from("/etc/kiekje/config.toml"),
            source: config::MigrateError::Newer(9),
        });
        let text = render(&invalid, &PLAIN);
        assert!(text.contains("/etc/kiekje/config.toml (invalid)"));
        assert!(text.contains("! The config can't be used, so defaults apply: /etc/kiekje/config.toml: version 9 is newer"));
        assert!(text.contains("fix /etc/kiekje/config.toml or delete it"));
    }

    #[test]
    fn warns_when_a_bundled_font_is_missing() {
        let mut missing = report();
        missing.fonts[1] = Err(FontError::Missing(fonts::FILES[1]));
        let text = render(&missing, &PLAIN);
        assert!(text.contains("missing, system font used"));
        assert!(text.contains("! GeistMono-Variable.ttf is not installed in any kiekje/fonts folder, so the UI uses the system font"));
        assert!(!render(&report(), &PLAIN).contains("system font"));
    }

    #[test]
    fn flags_a_session_without_backends_as_an_error() {
        let mut empty = report();
        empty.available.clear();
        empty.kwin_present = false;
        empty.kwin_access = None;
        assert!(render(&empty, &PLAIN).contains("✗ No capture backend is available"));
    }

    #[test]
    fn says_when_pins_may_fall_behind_other_windows() {
        assert!(render(&report(), &PLAIN).contains("pins              kept on top"));
        let mut gnome = report();
        gnome.overlay = Some(Overlay::Fullscreen);
        gnome.pins = Some(Stacking::Toplevel);
        assert!(render(&gnome, &PLAIN).contains("pins              on top not guaranteed"));
    }

    #[test]
    fn says_when_no_clipboard_manager_keeps_copies() {
        assert!(render(&report(), &PLAIN).contains("clipboard         Klipper"));
        let mut bare = report();
        bare.clipboard_manager = None;
        assert!(
            render(&bare, &PLAIN)
                .contains("clipboard         none found, copies are lost when Kiekje quits")
        );
    }

    #[test]
    fn lists_window_capture_with_its_source_or_as_unavailable() {
        assert!(render(&report(), &PLAIN).contains("window capture    kwin-scripting"));
        let mut gnome = report();
        gnome.window_snap = None;
        let text = render(&gnome, &PLAIN);
        assert!(text.contains(&format!(
            "window capture    unavailable, {}",
            windows::UNAVAILABLE
        )));
    }

    #[test]
    fn names_the_waybar_fix_when_hyprland_has_no_tray_host() {
        let mut hypr = report();
        hypr.hyprland = Some(HyprlandBinds::Sourced);
        if let Ok(bus) = &mut hypr.bus {
            bus.tray_host = false;
        }
        let text = render(&hypr, &PLAIN);
        assert!(text.contains("no tray host"));
        assert!(text.contains("~/.config/waybar/config.jsonc"));
    }
}
