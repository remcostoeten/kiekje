use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use gtk::glib;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::write_atomic;
use crate::capture::{BackendChoice, BackendKind, Skipped, unexpected};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LastFallback {
    pub unix_seconds: i64,
    pub used: BackendKind,
    pub failed: Vec<Skipped>,
}

#[derive(Debug, Error)]
pub enum LastFallbackError {
    #[error("could not read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("{} is not valid: {source}", path.display())]
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[error("could not write {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("could not delete {}: {source}", path.display())]
    Delete { path: PathBuf, source: io::Error },
    #[error("could not encode the last capture fallback: {0}")]
    Encode(#[from] toml::ser::Error),
}

/// Returns `$XDG_DATA_HOME/kiekje/last-fallback.toml`.
///
/// # Examples
///
/// ```ignore
/// let fallback = last_fallback::load_from(&last_fallback::path())?;
/// ```
pub fn path() -> PathBuf {
    glib::user_data_dir()
        .join("kiekje")
        .join("last-fallback.toml")
}

/// Reads the last unexpected capture fallback, or `None` when the preferred backend works.
///
/// # Examples
///
/// ```ignore
/// let fallback = load_from(&path())?;
/// ```
pub fn load_from(path: &Path) -> Result<Option<LastFallback>, LastFallbackError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(LastFallbackError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let stored = toml::from_str(&text).map_err(|source| LastFallbackError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(Some(stored))
}

/// Loads the last fallback from its default path, logging why when the file can't be used.
///
/// # Examples
///
/// ```ignore
/// let fallback = last_fallback::load();
/// ```
pub fn load() -> Option<LastFallback> {
    load_from(&path()).unwrap_or_else(|error| {
        warn!("ignoring the last capture fallback: {error}");
        None
    })
}

/// Brings the stored fallback up to date with a capture that `used` one backend after `skipped`.
///
/// An unexpected fallback replaces the file. The file is deleted once an automatic capture skips
/// nothing, or once the backend that failed first takes a capture again, forced or not. Touches
/// the disk, so call it off the GTK main thread.
///
/// # Examples
///
/// ```ignore
/// settle(&path(), BackendChoice::Auto, capture.backend, &capture.skipped, now)?;
/// ```
pub fn settle(
    path: &Path,
    choice: BackendChoice,
    used: BackendKind,
    skipped: &[Skipped],
    unix_seconds: i64,
) -> Result<(), LastFallbackError> {
    let failed = unexpected(choice, skipped);
    if !failed.is_empty() {
        return save_to(
            path,
            &LastFallback {
                unix_seconds,
                used,
                failed,
            },
        );
    }
    let preferred_works = choice == BackendChoice::Auto && skipped.is_empty();
    if preferred_works || failed_first(path, used)? {
        return clear(path);
    }
    Ok(())
}

fn failed_first(path: &Path, backend: BackendKind) -> Result<bool, LastFallbackError> {
    let stored = load_from(path)?;
    Ok(stored
        .and_then(|stored| stored.failed.into_iter().next())
        .is_some_and(|first| first.backend == backend))
}

fn save_to(path: &Path, fallback: &LastFallback) -> Result<(), LastFallbackError> {
    let text = toml::to_string_pretty(fallback)?;
    write_atomic(path, text.as_bytes()).map_err(|source| LastFallbackError::Write {
        path: path.to_path_buf(),
        source,
    })
}

fn clear(path: &Path) -> Result<(), LastFallbackError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(source) => Err(LastFallbackError::Delete {
            path: path.to_path_buf(),
            source,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{CaptureError, SkipKind};

    const NOW: i64 = 1_796_000_000;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!(
                "kiekje-last-fallback-{name}-{}",
                std::process::id()
            ));
            // A leftover folder from an earlier run may or may not exist.
            let _ = fs::remove_dir_all(&folder);
            Self(folder.join("last-fallback.toml"))
        }

        fn settle(&self, choice: BackendChoice, used: BackendKind, skipped: &[Skipped]) {
            settle(&self.0, choice, used, skipped, NOW).unwrap();
        }

        fn stored(&self) -> Option<LastFallback> {
            load_from(&self.0).unwrap()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            if let Some(folder) = self.0.parent() {
                // Tests that store nothing never create the folder.
                let _ = fs::remove_dir_all(folder);
            }
        }
    }

    fn refused() -> Skipped {
        Skipped::new(BackendKind::Kwin, &CaptureError::Unauthorized).unwrap()
    }

    fn absent(backend: BackendKind) -> Skipped {
        Skipped::new(backend, &CaptureError::Absent("not here".into())).unwrap()
    }

    fn broken(backend: BackendKind) -> Skipped {
        Skipped::new(backend, &CaptureError::Wayland("broken pipe".into())).unwrap()
    }

    #[test]
    fn reads_a_missing_file_as_none() {
        assert_eq!(Scratch::new("missing").stored(), None);
    }

    #[test]
    fn round_trips_every_failed_backend_with_its_reason_and_time() {
        let scratch = Scratch::new("round-trip");
        let failed = [
            broken(BackendKind::ExtImageCopy),
            Skipped::new(
                BackendKind::WlrScreencopy,
                &CaptureError::UnsupportedFormat(16),
            )
            .unwrap(),
        ];
        scratch.settle(BackendChoice::Auto, BackendKind::Portal, &failed);
        assert_eq!(
            scratch.stored(),
            Some(LastFallback {
                unix_seconds: NOW,
                used: BackendKind::Portal,
                failed: failed.to_vec(),
            })
        );
    }

    #[test]
    fn replaces_the_last_fallback_and_leaves_no_temporary_file() {
        let scratch = Scratch::new("replace");
        scratch.settle(BackendChoice::Auto, BackendKind::Portal, &[refused()]);
        scratch.settle(
            BackendChoice::Auto,
            BackendKind::Portal,
            &[broken(BackendKind::Kwin)],
        );
        let stored = scratch.stored().unwrap();
        assert_eq!(stored.failed[0].kind, SkipKind::Wayland);
        let files = fs::read_dir(scratch.0.parent().unwrap()).unwrap().count();
        assert_eq!(files, 1);
    }

    #[test]
    fn clears_once_the_preferred_backend_works_again() {
        let scratch = Scratch::new("clear");
        scratch.settle(BackendChoice::Auto, BackendKind::Portal, &[refused()]);
        assert!(scratch.stored().is_some());
        scratch.settle(BackendChoice::Auto, BackendKind::Kwin, &[]);
        assert_eq!(scratch.stored(), None);
        assert!(!scratch.0.exists());
    }

    #[test]
    fn clears_once_the_failed_backend_works_when_forced() {
        let scratch = Scratch::new("forced-clear");
        scratch.settle(BackendChoice::Auto, BackendKind::Portal, &[refused()]);
        scratch.settle(BackendChoice::Kwin, BackendKind::Kwin, &[]);
        assert_eq!(scratch.stored(), None);
    }

    #[test]
    fn keeps_the_fallback_when_only_the_portal_was_forced() {
        let scratch = Scratch::new("forced-portal");
        scratch.settle(BackendChoice::Auto, BackendKind::Portal, &[refused()]);
        let first = scratch.stored();
        assert!(first.is_some());
        scratch.settle(BackendChoice::Portal, BackendKind::Portal, &[]);
        assert_eq!(scratch.stored(), first);
    }

    #[test]
    fn keeps_the_fallback_while_the_failed_backend_is_absent() {
        let scratch = Scratch::new("absent-keep");
        scratch.settle(BackendChoice::Auto, BackendKind::Portal, &[refused()]);
        let first = scratch.stored();
        assert!(first.is_some());
        scratch.settle(
            BackendChoice::Auto,
            BackendKind::Portal,
            &[absent(BackendKind::Kwin)],
        );
        assert_eq!(scratch.stored(), first);
    }

    #[test]
    fn keeps_the_fallback_while_the_first_choice_still_fails() {
        let scratch = Scratch::new("second");
        scratch.settle(
            BackendChoice::Auto,
            BackendKind::Portal,
            &[
                broken(BackendKind::ExtImageCopy),
                broken(BackendKind::WlrScreencopy),
            ],
        );
        let first = scratch.stored();
        assert!(first.is_some());
        scratch.settle(
            BackendChoice::Wlroots,
            BackendKind::WlrScreencopy,
            &[broken(BackendKind::ExtImageCopy)],
        );
        assert_eq!(scratch.stored(), first);
    }

    #[test]
    fn stores_nothing_for_an_expected_fallback() {
        let scratch = Scratch::new("expected");
        scratch.settle(
            BackendChoice::Auto,
            BackendKind::Portal,
            &[absent(BackendKind::Kwin)],
        );
        scratch.settle(
            BackendChoice::Wlroots,
            BackendKind::WlrScreencopy,
            &[broken(BackendKind::ExtImageCopy)],
        );
        assert!(!scratch.0.exists());
    }

    #[test]
    fn clears_an_unreadable_file_once_the_preferred_backend_works() {
        let scratch = Scratch::new("broken");
        fs::create_dir_all(scratch.0.parent().unwrap()).unwrap();
        fs::write(&scratch.0, "used = \"smoke signals\"").unwrap();
        assert!(matches!(
            load_from(&scratch.0),
            Err(LastFallbackError::Parse { .. })
        ));
        scratch.settle(BackendChoice::Auto, BackendKind::Kwin, &[]);
        assert!(!scratch.0.exists());
    }
}
