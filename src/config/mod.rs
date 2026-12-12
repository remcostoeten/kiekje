mod migrate;
mod unknown;

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use gtk::glib;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use toml::Table;

use crate::editor::{Color, DrawAction, DrawKey, DrawingKeys, KeyConflict};
use crate::ocr::Language;
use crate::shortcuts::{Conflict, ShortcutAction, Shortcuts, Slot};
use crate::storage::{self, ImageFormat, Quality, Template};
use crate::upload::{self, Expiry};
pub use migrate::{MigrateError, VERSION};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: i64,
    #[serde(default)]
    pub general: General,
    #[serde(default)]
    pub storage: Storage,
    #[serde(default)]
    pub saving: Saving,
    #[serde(default)]
    pub capture: Capture,
    #[serde(default)]
    pub overlay: Overlay,
    #[serde(default)]
    pub notifications: Notifications,
    #[serde(default)]
    pub drawing: Drawing,
    #[serde(default)]
    pub upload: Upload,
    #[serde(default)]
    pub recording: Recording,
    #[serde(default)]
    pub text: Text,
    #[serde(default)]
    pub dock: Dock,
    #[serde(default)]
    pub shortcuts: Shortcuts,
    #[serde(skip)]
    unknown: Table,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct General {
    pub check_for_updates: bool,
    pub theme: Theme,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

impl Theme {
    pub fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Dock {
    pub enabled: bool,
    pub corner: Corner,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Corner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::TopRight => "Top right",
            Self::BottomLeft => "Bottom left",
            Self::BottomRight => "Bottom right",
        }
    }

    pub fn is_left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft)
    }

    pub fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopRight)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Upload {
    pub enabled: bool,
    pub provider: String,
    pub expiry: Expiry,
    pub after_capture: bool,
    pub after_recording: bool,
}

impl Upload {
    /// Whether a capture is uploaded as soon as it is saved or kept unsaved.
    ///
    /// Never without `enabled`, so turning uploads off stops every automatic upload too.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// if config.upload.uploads_captures() {
    ///     upload_finished(&session, path, Finished::Capture);
    /// }
    /// ```
    pub fn uploads_captures(&self) -> bool {
        self.enabled && self.after_capture
    }

    /// Whether a finished recording or GIF is uploaded as soon as it is saved.
    ///
    /// Never without `enabled`, so turning uploads off stops every automatic upload too.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// if config.upload.uploads_recordings() {
    ///     upload_finished(&session, path, Finished::Recording);
    /// }
    /// ```
    pub fn uploads_recordings(&self) -> bool {
        self.enabled && self.after_recording
    }
}

impl Default for Upload {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: upload::LITTERBOX.to_owned(),
            expiry: Expiry::default(),
            after_capture: false,
            after_recording: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Recording {
    pub system_audio: bool,
    pub microphone: bool,
    pub format: RecordingFormat,
    pub open_after: OpenAfter,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordingFormat {
    #[default]
    WebM,
    Mp4,
}

impl RecordingFormat {
    pub const ALL: [Self; 2] = [Self::WebM, Self::Mp4];

    pub fn label(self) -> &'static str {
        match self {
            Self::WebM => "WebM",
            Self::Mp4 => "MP4",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::WebM => "webm",
            Self::Mp4 => "mp4",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OpenAfter {
    #[default]
    Off,
    Brave,
    Browser,
}

impl OpenAfter {
    pub const ALL: [Self; 3] = [Self::Off, Self::Brave, Self::Browser];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Brave => "Brave",
            Self::Browser => "Default browser",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Text {
    pub languages: Vec<Language>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Drawing {
    pub color: Color,
    pub size: u32,
    pub opacity: u32,
    pub keys: DrawingKeys,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Saving {
    pub enabled: bool,
    pub keep_unsaved_days: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Capture {
    pub after_selection: AfterSelection,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AfterSelection {
    Finish,
    #[default]
    Edit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Overlay {
    pub magnifier: bool,
    pub magnifier_pixels: u32,
    pub slow_pointer: SlowPointer,
    pub window_snap: bool,
    pub hints: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SlowPointer {
    Quarter,
    #[default]
    Eighth,
    Sixteenth,
}

impl SlowPointer {
    pub const ALL: [Self; 3] = [Self::Quarter, Self::Eighth, Self::Sixteenth];

    pub fn factor(self) -> f64 {
        match self {
            Self::Quarter => 0.25,
            Self::Eighth => 0.125,
            Self::Sixteenth => 0.0625,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Quarter => "1/4 speed",
            Self::Eighth => "1/8 speed",
            Self::Sixteenth => "1/16 speed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Notifications {
    pub enabled: bool,
    pub sound: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Storage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<Folder>,
    pub filename: Template,
    pub format: ImageFormat,
    pub quality: Quality,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Folder {
    source: String,
    path: PathBuf,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("{} is not valid: {source}", path.display())]
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[error("{}: {source}", path.display())]
    Migrate { path: PathBuf, source: MigrateError },
    #[error("could not write {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("{}: {source}", path.display())]
    Shortcuts { path: PathBuf, source: Conflict },
    #[error("{}: {source}", path.display())]
    Keys { path: PathBuf, source: KeyConflict },
    #[error("could not encode the config: {0}")]
    Encode(#[from] toml::ser::Error),
}

#[derive(Debug, Error, PartialEq, Eq)]
#[error("folder `{0}` must be an absolute path or start with `~/`")]
pub struct FolderError(String);

impl Default for Config {
    fn default() -> Self {
        Self {
            version: VERSION,
            general: General::default(),
            storage: Storage::default(),
            saving: Saving::default(),
            capture: Capture::default(),
            overlay: Overlay::default(),
            notifications: Notifications::default(),
            drawing: Drawing::default(),
            upload: Upload::default(),
            recording: Recording::default(),
            text: Text::default(),
            dock: Dock::default(),
            shortcuts: Shortcuts::default(),
            unknown: Table::new(),
        }
    }
}

impl Config {
    /// Names the keys in the file that this build does not know, as dotted paths.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let ignored = config.unknown_keys();
    /// ```
    pub fn unknown_keys(&self) -> Vec<String> {
        unknown::names(&self.unknown)
    }
}

impl Default for Saving {
    fn default() -> Self {
        Self {
            enabled: true,
            keep_unsaved_days: 7,
        }
    }
}

impl Default for Overlay {
    fn default() -> Self {
        Self {
            magnifier: true,
            magnifier_pixels: 15,
            slow_pointer: SlowPointer::default(),
            window_snap: true,
            hints: true,
        }
    }
}

impl Default for Recording {
    fn default() -> Self {
        Self {
            system_audio: true,
            microphone: false,
            format: RecordingFormat::default(),
            open_after: OpenAfter::default(),
        }
    }
}

impl Default for Text {
    fn default() -> Self {
        Self {
            languages: vec![Language::english()],
        }
    }
}

impl Default for Drawing {
    fn default() -> Self {
        Self {
            color: Color::default(),
            size: 3,
            opacity: 100,
            keys: DrawingKeys::default(),
        }
    }
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            enabled: true,
            sound: true,
        }
    }
}

impl Storage {
    /// Returns the folder captures are saved in.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let path = storage::save(&bytes, &config.storage.captures_dir(), &base, format)?;
    /// ```
    pub fn captures_dir(&self) -> PathBuf {
        self.folder
            .as_ref()
            .map_or_else(storage::default_captures_dir, |folder| folder.path.clone())
    }
}

impl Folder {
    fn parse(source: String, home: &Path) -> Result<Self, FolderError> {
        let path = match source.strip_prefix("~/") {
            Some(relative) => home.join(relative),
            None if source == "~" => home.to_path_buf(),
            None => PathBuf::from(&source),
        };
        if !path.is_absolute() {
            return Err(FolderError(source));
        }
        Ok(Self { source, path })
    }
}

impl Folder {
    /// Wraps a chosen absolute folder, written with `~/` when it sits under the home folder.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let folder = Folder::from_path(glib::home_dir().join("Shots"))?;
    /// assert_eq!(String::from(folder), "~/Shots");
    /// ```
    pub fn from_path(path: PathBuf) -> Result<Self, FolderError> {
        Self::chosen(path, &glib::home_dir())
    }

    fn chosen(path: PathBuf, home: &Path) -> Result<Self, FolderError> {
        if !path.is_absolute() {
            return Err(FolderError(path.display().to_string()));
        }
        let source = match path.strip_prefix(home) {
            Ok(relative) if relative.as_os_str().is_empty() => "~".to_owned(),
            Ok(relative) => format!("~/{}", relative.display()),
            Err(_) => path.display().to_string(),
        };
        Ok(Self { source, path })
    }
}

impl TryFrom<String> for Folder {
    type Error = FolderError;

    fn try_from(source: String) -> Result<Self, Self::Error> {
        Self::parse(source, &glib::home_dir())
    }
}

impl From<Folder> for String {
    fn from(folder: Folder) -> Self {
        folder.source
    }
}

/// Returns `$XDG_CONFIG_HOME/kiekje/config.toml`.
///
/// # Examples
///
/// ```ignore
/// let config = config::load_from(&config::path())?;
/// ```
pub fn path() -> PathBuf {
    glib::user_config_dir().join("kiekje").join("config.toml")
}

/// Returns `$XDG_CONFIG_HOME/kiekje/uploaders`, where custom `.sxcu` uploaders live.
///
/// # Examples
///
/// ```ignore
/// let provider = Provider::resolve(&config.upload.provider, &config::uploaders_dir())?;
/// ```
pub fn uploaders_dir() -> PathBuf {
    glib::user_config_dir().join("kiekje").join("uploaders")
}

/// Reads and migrates the config at `path`, or returns `None` when the file does not exist.
///
/// # Examples
///
/// ```ignore
/// let config = load_from(&path())?.unwrap_or_default();
/// ```
pub fn load_from(path: &Path) -> Result<Option<Config>, ConfigError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ConfigError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    parse(&text, path).map(Some)
}

/// Loads the user's config, falling back to defaults and logging why when it can't be used.
///
/// Reads from disk, so call it off the GTK main thread.
///
/// # Examples
///
/// ```ignore
/// let directory = config::load().storage.captures_dir();
/// ```
pub fn load() -> Config {
    match load_from(&path()) {
        Ok(config) => {
            let config = config.unwrap_or_default();
            warn_about(config.unknown_keys());
            config
        }
        Err(error) => {
            warn!("using the default config: {error}");
            if let Some(unusable) = UNUSABLE.get() {
                // Full or closed means the user was already told in this run.
                let _ = unusable.try_send(error.to_string());
            }
            Config::default()
        }
    }
}

static UNUSABLE: OnceLock<async_channel::Sender<String>> = OnceLock::new();
static WARNED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn warn_about(unknown: Vec<String>) {
    let mut warned = WARNED.lock().unwrap_or_else(PoisonError::into_inner);
    if *warned == unknown {
        return;
    }
    if !unknown.is_empty() {
        warn!(
            "this version does not know these config keys and ignores them: {}",
            unknown.join(", ")
        );
    }
    *warned = unknown;
}

/// Returns a receiver that gets the reason when [`load`] has to use the defaults.
///
/// # Examples
///
/// ```ignore
/// let reason = config::watch_unusable().recv().await?;
/// ```
pub fn watch_unusable() -> async_channel::Receiver<String> {
    let (sender, receiver) = async_channel::bounded(1);
    if UNUSABLE.set(sender).is_err() {
        warn!("the config is already being watched");
    }
    receiver
}

/// Writes `config` to `path` through a temporary file and a rename, so readers never see half a file.
///
/// # Examples
///
/// ```ignore
/// save_to(&path(), &config)?;
/// ```
pub fn save_to(path: &Path, config: &Config) -> Result<(), ConfigError> {
    let _writing = writing();
    write(path, config)
}

static WRITES: Mutex<()> = Mutex::new(());

fn writing() -> MutexGuard<'static, ()> {
    // The guarded value is (), so a panic in another writer leaves nothing inconsistent.
    WRITES.lock().unwrap_or_else(PoisonError::into_inner)
}

fn write(path: &Path, config: &Config) -> Result<(), ConfigError> {
    let text = if config.unknown.is_empty() {
        toml::to_string_pretty(config)?
    } else {
        let mut table = Table::try_from(config)?;
        unknown::restore(&mut table, &config.unknown);
        toml::to_string_pretty(&table)?
    };
    storage::write_atomic(path, text.as_bytes()).map_err(|source| ConfigError::Write {
        path: path.to_path_buf(),
        source,
    })
}

/// Writes the default config when none exists yet, so there is a file to edit.
///
/// Touches the disk, so call it off the GTK main thread.
///
/// # Examples
///
/// ```ignore
/// gio::spawn_blocking(|| config::ensure_file(&config::path()));
/// ```
pub fn ensure_file(path: &Path) -> Result<bool, ConfigError> {
    let _writing = writing();
    if path.try_exists().map_err(|source| ConfigError::Read {
        path: path.to_path_buf(),
        source,
    })? {
        return Ok(false);
    }
    write(path, &Config::default())?;
    Ok(true)
}

/// Sets the key for one drawing action in the config at `path` and returns the keys as saved.
///
/// A key another drawing action already uses, or a config that can't be read, leaves the file
/// untouched. Touches the disk, so call it off the GTK main thread.
///
/// # Examples
///
/// ```ignore
/// let keys = config::set_drawing_key(&config::path(), DrawAction::Smaller, DrawKey::Key('-'))?;
/// ```
pub fn set_drawing_key(
    path: &Path,
    action: DrawAction,
    key: DrawKey,
) -> Result<DrawingKeys, ConfigError> {
    let _writing = writing();
    let mut config = load_from(path)?.unwrap_or_default();
    config.drawing.keys.set(action, key);
    if let Some(source) = config.drawing.keys.conflict() {
        return Err(ConfigError::Keys {
            path: path.to_path_buf(),
            source,
        });
    }
    write(path, &config)?;
    Ok(config.drawing.keys)
}

/// Sets one shortcut in the config at `path` and returns the shortcuts as saved.
///
/// The rest of the file is kept. A trigger another action already uses, or a config that
/// can't be read, leaves the file untouched. Touches the disk, so call it off the GTK main thread.
///
/// # Examples
///
/// ```ignore
/// let shortcuts = config::set_shortcut(&config::path(), ShortcutAction::Region, Slot::Off)?;
/// ```
pub fn set_shortcut(
    path: &Path,
    action: ShortcutAction,
    slot: Slot,
) -> Result<Shortcuts, ConfigError> {
    let _writing = writing();
    let mut config = load_from(path)?.unwrap_or_default();
    config.shortcuts.set(action, slot);
    if let Some(source) = config.shortcuts.conflict() {
        return Err(ConfigError::Shortcuts {
            path: path.to_path_buf(),
            source,
        });
    }
    write(path, &config)?;
    Ok(config.shortcuts)
}

/// Applies `change` to the config at `path` and saves it, keeping everything else in the file.
///
/// A config that can't be read is left untouched. Touches the disk, so call it off the GTK
/// main thread.
///
/// # Examples
///
/// ```ignore
/// config::update(&config::path(), |config| config.notifications.sound = false)?;
/// ```
pub fn update(path: &Path, change: impl FnOnce(&mut Config)) -> Result<Config, ConfigError> {
    let _writing = writing();
    let mut config = load_from(path)?.unwrap_or_default();
    change(&mut config);
    write(path, &config)?;
    Ok(config)
}

fn parse(text: &str, path: &Path) -> Result<Config, ConfigError> {
    let parse_error = |source| ConfigError::Parse {
        path: path.to_path_buf(),
        source,
    };
    let table: Table = toml::from_str(text).map_err(parse_error)?;
    let mut table = migrate::migrate(table).map_err(|source| ConfigError::Migrate {
        path: path.to_path_buf(),
        source,
    })?;
    let unknown = unknown::take(&mut table);
    let mut config: Config = table.try_into().map_err(parse_error)?;
    config.unknown = unknown;
    if let Some(source) = config.shortcuts.conflict() {
        return Err(ConfigError::Shortcuts {
            path: path.to_path_buf(),
            source,
        });
    }
    if let Some(source) = config.drawing.keys.conflict() {
        return Err(ConfigError::Keys {
            path: path.to_path_buf(),
            source,
        });
    }
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcuts::Trigger;

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("kiekje-config-{name}-{}", std::process::id()))
            .join("config.toml")
    }

    #[test]
    fn writes_a_chosen_folder_under_home_with_a_tilde() {
        let home = Path::new("/home/ada");
        let folder = Folder::chosen(home.join("Shots/2026"), home).unwrap();
        assert_eq!(String::from(folder.clone()), "~/Shots/2026");
        assert_eq!(folder.path, PathBuf::from("/home/ada/Shots/2026"));
        let outside = Folder::chosen(PathBuf::from("/srv/shots"), home).unwrap();
        assert_eq!(String::from(outside), "/srv/shots");
        assert!(Folder::chosen(PathBuf::from("shots"), home).is_err());
    }

    #[test]
    fn updates_one_setting_and_keeps_the_rest() {
        let path = scratch("update");
        let _ = fs::remove_dir_all(path.parent().unwrap());
        set_shortcut(&path, ShortcutAction::Region, Slot::Off).unwrap();
        let config = update(&path, |config| config.notifications.sound = false).unwrap();
        assert!(!config.notifications.sound);
        let saved = load_from(&path).unwrap().unwrap();
        assert!(!saved.notifications.sound);
        assert_eq!(saved.shortcuts.slot(ShortcutAction::Region), &Slot::Off);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn keeps_every_change_from_concurrent_updates() {
        let path = scratch("concurrent");
        let _ = fs::remove_dir_all(path.parent().unwrap());
        ensure_file(&path).unwrap();
        let sound = {
            let path = path.clone();
            std::thread::spawn(move || {
                for _ in 0..50 {
                    update(&path, |config| config.notifications.sound = false).unwrap();
                }
            })
        };
        for _ in 0..50 {
            set_shortcut(&path, ShortcutAction::Region, Slot::Off).unwrap();
        }
        sound.join().unwrap();
        let saved = load_from(&path).unwrap().unwrap();
        assert!(!saved.notifications.sound);
        assert_eq!(saved.shortcuts.slot(ShortcutAction::Region), &Slot::Off);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn leaves_an_unreadable_config_alone_on_update() {
        let path = scratch("update-broken");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "version = ").unwrap();
        assert!(update(&path, |config| config.notifications.enabled = false).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "version = ");
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    const NEWER: &str = "version = 1\nlater = true\n\n[recording]\nsystem_audio = false\nsomeday = \"soon\"\n\n[drawing.keys]\nlaser = \"k\"\n\n[cloud]\nhost = \"x\"\n";

    #[test]
    fn keeps_known_settings_next_to_unknown_keys() {
        let config = parse(NEWER, Path::new("config.toml")).unwrap();
        assert!(!config.recording.system_audio);
        assert_eq!(
            config.unknown_keys(),
            ["cloud", "drawing.keys.laser", "later", "recording.someday"]
        );
    }

    #[test]
    fn keeps_unknown_keys_through_every_writer() {
        let path = scratch("unknown");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, NEWER).unwrap();
        update(&path, |config| config.notifications.sound = false).unwrap();
        set_shortcut(&path, ShortcutAction::Region, Slot::Off).unwrap();
        set_drawing_key(&path, DrawAction::Smaller, DrawKey::Off).unwrap();
        let saved: Table = toml::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["later"].as_bool(), Some(true));
        assert_eq!(saved["recording"]["someday"].as_str(), Some("soon"));
        assert_eq!(saved["recording"]["system_audio"].as_bool(), Some(false));
        assert_eq!(saved["drawing"]["keys"]["laser"].as_str(), Some("k"));
        assert_eq!(saved["cloud"]["host"].as_str(), Some("x"));
        assert_eq!(saved["notifications"]["sound"].as_bool(), Some(false));
        save_to(&path, &Config::default()).unwrap();
        assert!(load_from(&path).unwrap().unwrap().unknown_keys().is_empty());
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn refuses_a_bad_value_next_to_unknown_keys_and_leaves_the_file() {
        let path = scratch("unknown-bad");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let text = "later = 1\n[overlay]\nhints = 3\n";
        fs::write(&path, text).unwrap();
        assert!(update(&path, |config| config.notifications.sound = false).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn keeps_settings_saved_while_drawing_keys_change() {
        let path = scratch("drawing-race");
        let _ = fs::remove_dir_all(path.parent().unwrap());
        ensure_file(&path).unwrap();
        let drawing = {
            let path = path.clone();
            std::thread::spawn(move || {
                for _ in 0..200 {
                    set_drawing_key(&path, DrawAction::Smaller, DrawKey::Off).unwrap();
                }
            })
        };
        for days in 0..200 {
            update(&path, |config| config.saving.keep_unsaved_days = days).unwrap();
            let saved = load_from(&path).unwrap().unwrap();
            assert_eq!(saved.saving.keep_unsaved_days, days);
        }
        drawing.join().unwrap();
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn reads_a_missing_file_as_none() {
        assert!(load_from(&scratch("missing")).unwrap().is_none());
    }

    #[test]
    fn fills_missing_sections_with_defaults() {
        let config = parse("version = 1", Path::new("config.toml")).unwrap();
        assert_eq!(config, Config::default());
    }

    #[test]
    fn reads_a_custom_folder_and_filename() {
        let config = parse(
            "[storage]\nfolder = \"/srv/shots\"\nfilename = \"shot-{date}\"",
            Path::new("config.toml"),
        )
        .unwrap();
        assert_eq!(config.storage.captures_dir(), PathBuf::from("/srv/shots"));
        assert_eq!(config.storage.filename.to_string(), "shot-{date}");
    }

    #[test]
    fn reads_a_jpeg_format_with_quality() {
        let config = parse(
            "[storage]\nformat = \"jpg\"\nquality = 75",
            Path::new("config.toml"),
        )
        .unwrap();
        assert_eq!(config.storage.format, ImageFormat::Jpeg);
        assert_eq!(config.storage.quality.get(), 75);
    }

    #[test]
    fn rejects_a_quality_above_one_hundred() {
        let parsed = parse("[storage]\nquality = 101", Path::new("config.toml"));
        assert!(matches!(parsed, Err(ConfigError::Parse { .. })));
    }

    #[test]
    fn expands_a_tilde_folder_against_home() {
        let folder = Folder::parse("~/Shots".into(), Path::new("/home/test")).unwrap();
        assert_eq!(folder.path, PathBuf::from("/home/test/Shots"));
        assert_eq!(String::from(folder), "~/Shots");
    }

    #[test]
    fn reads_notification_switches_and_defaults_the_rest() {
        let config = parse("[notifications]\nsound = false", Path::new("config.toml")).unwrap();
        assert_eq!(
            config.notifications,
            Notifications {
                enabled: true,
                sound: false
            }
        );
    }

    #[test]
    fn saves_to_disk_and_keeps_unsaved_captures_a_week_by_default() {
        let older = parse(
            "version = 1\n[storage]\nfilename = \"a\"",
            Path::new("config.toml"),
        )
        .unwrap();
        assert_eq!(
            older.saving,
            Saving {
                enabled: true,
                keep_unsaved_days: 7
            }
        );
        assert_eq!(Config::default().saving, older.saving);
    }

    #[test]
    fn reads_saving_switched_off_and_defaults_the_keep_days() {
        let config = parse("[saving]\nenabled = false", Path::new("config.toml")).unwrap();
        assert!(!config.saving.enabled);
        assert_eq!(config.saving.keep_unsaved_days, 7);
        let custom = parse("[saving]\nkeep_unsaved_days = 2", Path::new("config.toml")).unwrap();
        assert!(custom.saving.enabled);
        assert_eq!(custom.saving.keep_unsaved_days, 2);
    }

    #[test]
    fn rejects_negative_keep_days_and_unknown_saving_keys() {
        assert!(parse("[saving]\nkeep_unsaved_days = -1", Path::new("config.toml")).is_err());
        let newer = parse("[saving]\nkeep = 3", Path::new("config.toml")).unwrap();
        assert_eq!(newer.unknown_keys(), ["saving.keep"]);
    }

    #[test]
    fn edits_inline_after_selection_by_default() {
        let config = parse(
            "[capture]\nafter_selection = \"finish\"",
            Path::new("config.toml"),
        )
        .unwrap();
        assert_eq!(config.capture.after_selection, AfterSelection::Finish);
        assert_eq!(
            Config::default().capture.after_selection,
            AfterSelection::Edit
        );
    }

    #[test]
    fn reads_the_drawing_style_and_defaults_the_rest() {
        let config = parse(
            "[drawing]\ncolor = \"blue\"\nsize = 6",
            Path::new("config.toml"),
        )
        .unwrap();
        assert_eq!(
            config.drawing,
            Drawing {
                color: Color::Blue,
                size: 6,
                opacity: 100,
                keys: DrawingKeys::default()
            }
        );
        let orange = parse("[drawing]\ncolor = \"orange\"", Path::new("config.toml")).unwrap();
        assert_eq!(orange.drawing.color, Color::Accent);
        assert_eq!(Config::default().drawing.size, 3);
    }

    #[test]
    fn reads_drawing_keys_and_an_empty_one_as_off() {
        let config = parse(
            "[drawing.keys]\nbox = \"b\"\nthinner = \"-\"\nstep = \"\"",
            Path::new("config.toml"),
        )
        .unwrap();
        let keys = config.drawing.keys;
        assert_eq!(keys.rectangle, DrawKey::Key('b'));
        assert_eq!(keys.thinner, DrawKey::Key('-'));
        assert_eq!(keys.step, DrawKey::Off);
        assert_eq!(keys.pen, DrawKey::Key('p'));
    }

    #[test]
    fn rejects_drawing_keys_that_clash_or_the_overlay_uses() {
        let clash = parse("[drawing.keys]\nbox = \"p\"", Path::new("config.toml"));
        assert!(matches!(clash, Err(ConfigError::Keys { .. })));
        assert!(parse("[drawing.keys]\npen = \"f\"", Path::new("config.toml")).is_err());
    }

    #[test]
    fn sets_one_drawing_key_and_refuses_a_taken_one() {
        let path = scratch("drawing-keys");
        let _ = fs::remove_dir_all(path.parent().unwrap());
        let keys = set_drawing_key(&path, DrawAction::Smaller, DrawKey::Key('-')).unwrap();
        assert_eq!(keys.thinner, DrawKey::Key('-'));
        let taken = set_drawing_key(&path, DrawAction::Larger, DrawKey::Key('-'));
        assert!(matches!(taken, Err(ConfigError::Keys { .. })));
        let saved = load_from(&path).unwrap().unwrap();
        assert_eq!(saved.drawing.keys.thinner, DrawKey::Key('-'));
        assert_eq!(saved.drawing.keys.thicker, DrawKey::Key(']'));
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn rejects_an_unknown_drawing_colour() {
        assert!(parse("[drawing]\ncolor = \"purple\"", Path::new("config.toml")).is_err());
    }

    #[test]
    fn reads_the_dock_corner_and_defaults_it_off_at_the_top_right() {
        let config = parse(
            "[dock]\nenabled = true\ncorner = \"bottom-left\"",
            Path::new("config.toml"),
        )
        .unwrap();
        assert!(config.dock.enabled);
        assert_eq!(config.dock.corner, Corner::BottomLeft);
        assert_eq!(
            Config::default().dock,
            Dock {
                enabled: false,
                corner: Corner::TopRight
            }
        );
        assert!(parse("[dock]\ncorner = \"middle\"", Path::new("config.toml")).is_err());
    }

    #[test]
    fn reads_the_magnifier_switch_and_defaults_it_on() {
        let config = parse("[overlay]\nmagnifier = false", Path::new("config.toml")).unwrap();
        assert!(!config.overlay.magnifier);
        assert!(Config::default().overlay.magnifier);
        let older = parse("version = 1\n[capture]", Path::new("config.toml")).unwrap();
        assert!(older.overlay.magnifier);
    }

    #[test]
    fn reads_the_loupe_zoom_and_slow_pointer_with_defaults() {
        let config = parse(
            "[overlay]\nmagnifier_pixels = 21\nslow_pointer = \"sixteenth\"",
            Path::new("config.toml"),
        )
        .unwrap();
        assert_eq!(config.overlay.magnifier_pixels, 21);
        assert_eq!(config.overlay.slow_pointer, SlowPointer::Sixteenth);
        let older = parse("[overlay]\nmagnifier = true", Path::new("config.toml")).unwrap();
        assert_eq!(older.overlay.magnifier_pixels, 15);
        assert_eq!(older.overlay.slow_pointer, SlowPointer::Eighth);
    }

    #[test]
    fn defaults_to_the_dark_theme_and_reads_light() {
        assert_eq!(Config::default().general.theme, Theme::Dark);
        let light = parse("[general]\ntheme = \"light\"", Path::new("config.toml")).unwrap();
        assert_eq!(light.general.theme, Theme::Light);
        assert_eq!(light.general.theme.toggled(), Theme::Dark);
        assert!(parse("[general]\ntheme = \"sepia\"", Path::new("config.toml")).is_err());
    }

    #[test]
    fn reads_text_in_english_until_other_languages_are_chosen() {
        let older = parse("version = 1", Path::new("config.toml")).unwrap();
        assert_eq!(older.text.languages, [crate::ocr::Language::english()]);
        let dutch = parse(
            "[text]\nlanguages = [\"eng\", \"nld\"]",
            Path::new("config.toml"),
        )
        .unwrap();
        let names: Vec<&str> = dutch.text.languages.iter().map(|l| l.as_str()).collect();
        assert_eq!(names, ["eng", "nld"]);
        assert!(
            parse(
                "[text]\nlanguages = [\"eng+nld\"]",
                Path::new("config.toml")
            )
            .is_err()
        );
    }

    #[test]
    fn records_system_audio_and_leaves_the_microphone_off_by_default() {
        let older = parse("version = 1", Path::new("config.toml")).unwrap();
        assert_eq!(older.recording, Recording::default());
        assert!(older.recording.system_audio);
        assert!(!older.recording.microphone);
        let custom = parse(
            "[recording]\nsystem_audio = false\nmicrophone = true",
            Path::new("config.toml"),
        )
        .unwrap();
        assert!(!custom.recording.system_audio);
        assert!(custom.recording.microphone);
        assert_eq!(custom.recording.format, RecordingFormat::WebM);
        let newer = parse("[recording]\nvolume = 3", Path::new("config.toml")).unwrap();
        assert_eq!(newer.unknown_keys(), ["recording.volume"]);
    }

    #[test]
    fn reads_the_recording_format_and_defaults_it_to_webm() {
        let older = parse("version = 1", Path::new("config.toml")).unwrap();
        assert_eq!(older.recording.format, RecordingFormat::WebM);
        let mp4 = parse("[recording]\nformat = \"mp4\"", Path::new("config.toml")).unwrap();
        assert_eq!(mp4.recording.format, RecordingFormat::Mp4);
        let webm = parse("[recording]\nformat = \"webm\"", Path::new("config.toml")).unwrap();
        assert_eq!(webm.recording.format, RecordingFormat::WebM);
        assert!(parse("[recording]\nformat = \"mkv\"", Path::new("config.toml")).is_err());
    }

    #[test]
    fn opens_nothing_after_a_recording_unless_asked() {
        let older = parse("version = 1", Path::new("config.toml")).unwrap();
        assert_eq!(older.recording.open_after, OpenAfter::Off);
        for (value, expected) in [("brave", OpenAfter::Brave), ("browser", OpenAfter::Browser)] {
            let config = parse(
                &format!("[recording]\nopen_after = \"{value}\""),
                Path::new("config.toml"),
            )
            .unwrap();
            assert_eq!(config.recording.open_after, expected);
        }
        assert!(
            parse(
                "[recording]\nopen_after = \"firefox\"",
                Path::new("config.toml")
            )
            .is_err()
        );
    }

    #[test]
    fn reads_the_window_snap_switch_and_defaults_it_on() {
        let config = parse("[overlay]\nwindow_snap = false", Path::new("config.toml")).unwrap();
        assert!(!config.overlay.window_snap);
        assert!(config.overlay.magnifier);
        assert!(Config::default().overlay.window_snap);
    }

    #[test]
    fn leaves_the_update_check_off_unless_turned_on() {
        assert!(!Config::default().general.check_for_updates);
        let older = parse(
            "version = 1\n[notifications]\nsound = false",
            Path::new("config.toml"),
        )
        .unwrap();
        assert!(!older.general.check_for_updates);
        let on = parse(
            "[general]\ncheck_for_updates = true",
            Path::new("config.toml"),
        )
        .unwrap();
        assert!(on.general.check_for_updates);
        let newer = parse("[general]\nupdates = true", Path::new("config.toml")).unwrap();
        assert_eq!(newer.unknown_keys(), ["general.updates"]);
    }

    #[test]
    fn leaves_uploads_off_with_a_day_of_expiry_unless_turned_on() {
        let defaults = Config::default().upload;
        assert!(!defaults.enabled);
        assert_eq!(defaults.expiry, Expiry::Day);
        assert_eq!(defaults.provider, "litterbox");
        let on = parse(
            "[upload]\nenabled = true\nexpiry = \"1h\"\nprovider = \"mine\"",
            Path::new("config.toml"),
        )
        .unwrap();
        assert!(on.upload.enabled);
        assert_eq!(on.upload.expiry, Expiry::Hour);
        assert_eq!(on.upload.provider, "mine");
        let newer = parse("[upload]\nhost = \"x\"", Path::new("config.toml")).unwrap();
        assert_eq!(newer.unknown_keys(), ["upload.host"]);
    }

    #[test]
    fn uploads_nothing_on_its_own_unless_turned_on() {
        let defaults = Config::default().upload;
        assert!(!defaults.after_capture);
        assert!(!defaults.after_recording);
        let older = parse(
            "version = 1\n[upload]\nenabled = true\nexpiry = \"12h\"",
            Path::new("config.toml"),
        )
        .unwrap();
        assert!(older.unknown_keys().is_empty());
        assert!(!older.upload.uploads_captures());
        assert!(!older.upload.uploads_recordings());
        let on = parse(
            "[upload]\nenabled = true\nafter_capture = true\nafter_recording = true",
            Path::new("config.toml"),
        )
        .unwrap();
        assert!(on.upload.uploads_captures());
        assert!(on.upload.uploads_recordings());
        let only_recordings = parse(
            "[upload]\nenabled = true\nafter_recording = true",
            Path::new("config.toml"),
        )
        .unwrap();
        assert!(!only_recordings.upload.uploads_captures());
        assert!(only_recordings.upload.uploads_recordings());
    }

    #[test]
    fn never_uploads_on_its_own_while_uploads_are_off() {
        let off = parse(
            "[upload]\nenabled = false\nafter_capture = true\nafter_recording = true",
            Path::new("config.toml"),
        )
        .unwrap();
        assert!(off.upload.after_capture);
        assert!(off.upload.after_recording);
        assert!(!off.upload.uploads_captures());
        assert!(!off.upload.uploads_recordings());
        assert!(
            parse(
                "[upload]\nafter_capture = \"yes\"",
                Path::new("config.toml")
            )
            .is_err()
        );
    }

    #[test]
    fn reads_the_hints_switch_and_defaults_it_on() {
        let config = parse("[overlay]\nhints = false", Path::new("config.toml")).unwrap();
        assert!(!config.overlay.hints);
        assert!(Config::default().overlay.hints);
    }

    #[test]
    fn names_an_unknown_overlay_key() {
        let config = parse("[overlay]\nloupe = true", Path::new("config.toml")).unwrap();
        assert_eq!(config.unknown_keys(), ["overlay.loupe"]);
    }

    #[test]
    fn rejects_an_unknown_after_selection() {
        assert!(
            parse(
                "[capture]\nafter_selection = \"maybe\"",
                Path::new("config.toml")
            )
            .is_err()
        );
    }

    #[test]
    fn reads_shortcuts_and_an_empty_one_as_off() {
        let config = parse(
            "[shortcuts]\ncapture-region = \"super+shift+S\"\ncapture-fullscreen = \"\"",
            Path::new("config.toml"),
        )
        .unwrap();
        assert_eq!(
            config.shortcuts.capture_region,
            Slot::Key(Trigger::parse("SHIFT+LOGO+s").unwrap())
        );
        assert_eq!(config.shortcuts.capture_fullscreen, Slot::Off);
    }

    #[test]
    fn reads_a_config_from_before_window_capture_with_the_window_shortcut_off() {
        let config = parse(
            "version = 1\n[shortcuts]\ncapture-region = \"Print\"\ncapture-fullscreen = \"SHIFT+Print\"",
            Path::new("config.toml"),
        )
        .unwrap();
        assert_eq!(config.shortcuts.capture_window, Slot::Off);
        assert_eq!(config.shortcuts, Shortcuts::default());
    }

    #[test]
    fn reads_a_window_shortcut() {
        let config = parse(
            "[shortcuts]\ncapture-window = \"alt+Print\"",
            Path::new("config.toml"),
        )
        .unwrap();
        assert_eq!(
            config.shortcuts.capture_window,
            Slot::Key(Trigger::parse("ALT+Print").unwrap())
        );
    }

    #[test]
    fn rejects_a_window_shortcut_another_action_uses() {
        let error = parse(
            "[shortcuts]\ncapture-window = \"Print\"",
            Path::new("config.toml"),
        )
        .unwrap_err();
        assert!(matches!(error, ConfigError::Shortcuts { .. }));
    }

    #[test]
    fn leaves_an_unset_window_shortcut_out_of_the_saved_file() {
        let path = scratch("window-off");
        save_to(&path, &Config::default()).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("capture-window"), "{text}");
        let mut config = Config::default();
        config.shortcuts.capture_window = Slot::Key(Trigger::parse("ALT+Print").unwrap());
        save_to(&path, &config).unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("capture-window = \"ALT+Print\"")
        );
        assert_eq!(load_from(&path).unwrap(), Some(config));
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn rejects_a_shortcut_that_breaks_the_rules() {
        let error = parse(
            "[shortcuts]\ncapture-region = \"s\"",
            Path::new("config.toml"),
        )
        .unwrap_err();
        assert!(matches!(error, ConfigError::Parse { .. }));
    }

    #[test]
    fn rejects_one_trigger_on_two_actions() {
        let error = parse(
            "[shortcuts]\ncapture-region = \"Print\"\ncapture-fullscreen = \"Print\"",
            Path::new("config.toml"),
        )
        .unwrap_err();
        assert!(matches!(error, ConfigError::Shortcuts { .. }));
    }

    #[test]
    fn rejects_a_relative_folder() {
        assert_eq!(
            Folder::parse("Shots".into(), Path::new("/home/test")),
            Err(FolderError("Shots".into()))
        );
    }

    #[test]
    fn rejects_an_invalid_filename_template() {
        let error = parse(
            "[storage]\nfilename = \"{weekday}\"",
            Path::new("config.toml"),
        )
        .unwrap_err();
        assert!(matches!(error, ConfigError::Parse { .. }));
    }

    #[test]
    fn names_an_unknown_storage_key() {
        let config = parse("[storage]\nfolders = \"/srv\"", Path::new("config.toml")).unwrap();
        assert_eq!(config.unknown_keys(), ["storage.folders"]);
    }

    #[test]
    fn refuses_a_config_from_a_newer_build() {
        let error = parse("version = 9", Path::new("config.toml")).unwrap_err();
        assert!(matches!(
            error,
            ConfigError::Migrate {
                source: MigrateError::Newer(9),
                ..
            }
        ));
    }

    #[test]
    fn round_trips_through_an_atomic_save() {
        let path = scratch("round-trip");
        let mut config = Config::default();
        config.storage.folder = Some(Folder::parse("/srv/shots".into(), Path::new("/")).unwrap());
        config.storage.filename = Template::parse("{date} {time}").unwrap();
        config.storage.format = ImageFormat::Jpeg;
        config.storage.quality = Quality::try_from(60).unwrap();
        config.shortcuts.capture_fullscreen = Slot::Off;
        config.saving = Saving {
            enabled: false,
            keep_unsaved_days: 3,
        };
        save_to(&path, &config).unwrap();
        save_to(&path, &config).unwrap();
        assert_eq!(load_from(&path).unwrap(), Some(config));
        let leftovers = fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(leftovers, 1);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn sets_one_shortcut_and_keeps_the_rest() {
        let path = scratch("set-shortcut");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "[storage]\nfilename = \"mine\"").unwrap();
        let trigger = Trigger::parse("CTRL+ALT+s").unwrap();
        let shortcuts =
            set_shortcut(&path, ShortcutAction::Region, Slot::Key(trigger.clone())).unwrap();
        assert_eq!(shortcuts.capture_region, Slot::Key(trigger));
        let saved = load_from(&path).unwrap().unwrap();
        assert_eq!(saved.shortcuts, shortcuts);
        assert_eq!(saved.storage.filename.to_string(), "mine");
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn refuses_a_shortcut_another_action_uses() {
        let path = scratch("set-conflict");
        let taken = Shortcuts::default().capture_fullscreen;
        let error = set_shortcut(&path, ShortcutAction::Region, taken).unwrap_err();
        assert!(matches!(error, ConfigError::Shortcuts { .. }));
        assert!(!path.exists());
    }

    #[test]
    fn writes_defaults_only_when_no_file_exists() {
        let path = scratch("ensure");
        assert!(ensure_file(&path).unwrap());
        fs::write(&path, "[storage]\nfilename = \"mine\"").unwrap();
        assert!(!ensure_file(&path).unwrap());
        assert_eq!(
            load_from(&path)
                .unwrap()
                .unwrap()
                .storage
                .filename
                .to_string(),
            "mine"
        );
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
