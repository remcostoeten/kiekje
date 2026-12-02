use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use gtk::glib;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::write_atomic;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum MissReason {
    Newer,
    Unavailable,
    WriteFailed,
}

impl MissReason {
    /// Says in one sentence why a capture did not reach the gallery.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// assert_eq!(MissReason::Newer.explanation(), "A newer Kiekje wrote the library, so this build can't add to it.");
    /// ```
    pub fn explanation(self) -> &'static str {
        match self {
            Self::Newer => "A newer Kiekje wrote the library, so this build can't add to it.",
            Self::Unavailable => "The library could not be opened.",
            Self::WriteFailed => "The library could not record the file.",
        }
    }

    /// What the user can do so the missed files reach the gallery.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// println!("{}", MissReason::WriteFailed.fix());
    /// ```
    pub fn fix(self) -> &'static str {
        match self {
            Self::Newer => {
                "install the Kiekje build that wrote the library or a newer one, then run kiekje import"
            }
            Self::Unavailable => {
                "check that the disk is not full and the library folder is writable, then run kiekje import"
            }
            Self::WriteFailed => "run kiekje import to add the missed files",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LastMiss {
    pub unix_seconds: i64,
    pub reason: MissReason,
    pub detail: String,
    pub path: PathBuf,
    pub missed: u32,
}

#[derive(Debug, Error)]
pub enum LastMissError {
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
    #[error("could not encode the last gallery miss: {0}")]
    Encode(#[from] toml::ser::Error),
}

static UPDATING: Mutex<()> = Mutex::new(());

/// Returns `$XDG_DATA_HOME/kiekje/last-miss.toml`.
///
/// # Examples
///
/// ```ignore
/// let miss = last_miss::load_from(&last_miss::path())?;
/// ```
pub fn path() -> PathBuf {
    glib::user_data_dir().join("kiekje").join("last-miss.toml")
}

/// Reads the last capture that missed the gallery, or `None` when every capture reached it.
///
/// # Examples
///
/// ```ignore
/// let miss = load_from(&path())?;
/// ```
pub fn load_from(path: &Path) -> Result<Option<LastMiss>, LastMissError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(LastMissError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let stored = toml::from_str(&text).map_err(|source| LastMissError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(Some(stored))
}

/// Loads the last miss from its default path, logging why when the file can't be used.
///
/// # Examples
///
/// ```ignore
/// let miss = last_miss::load();
/// ```
pub fn load() -> Option<LastMiss> {
    load_from(&path()).unwrap_or_else(|error| {
        warn!("ignoring the last gallery miss: {error}");
        None
    })
}

/// Stores that the capture at `capture` missed the gallery for `reason`, counting it with the
/// misses stored before.
///
/// An unreadable earlier file starts the count again. Touches the disk, so call it off the GTK
/// main thread.
///
/// # Examples
///
/// ```ignore
/// note(&path(), MissReason::Newer, &error.to_string(), &saved, now)?;
/// ```
pub fn note(
    path: &Path,
    reason: MissReason,
    detail: &str,
    capture: &Path,
    unix_seconds: i64,
) -> Result<(), LastMissError> {
    let _updating = UPDATING.lock().unwrap_or_else(PoisonError::into_inner);
    let earlier = load_from(path)
        .ok()
        .flatten()
        .map_or(0, |stored| stored.missed);
    let miss = LastMiss {
        unix_seconds,
        reason,
        detail: detail.to_owned(),
        path: capture.to_path_buf(),
        missed: earlier.saturating_add(1),
    };
    let text = toml::to_string_pretty(&miss)?;
    write_atomic(path, text.as_bytes()).map_err(|source| LastMissError::Write {
        path: path.to_path_buf(),
        source,
    })
}

/// Deletes the stored miss, after an import listed every file in the capture folders.
///
/// # Examples
///
/// ```ignore
/// last_miss::clear(&last_miss::path())?;
/// ```
pub fn clear(path: &Path) -> Result<(), LastMissError> {
    let _updating = UPDATING.lock().unwrap_or_else(PoisonError::into_inner);
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(source) => Err(LastMissError::Delete {
            path: path.to_path_buf(),
            source,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_796_000_000;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir()
                .join(format!("kiekje-last-miss-{name}-{}", std::process::id()));
            // A leftover folder from an earlier run may or may not exist.
            let _ = fs::remove_dir_all(&folder);
            Self(folder.join("last-miss.toml"))
        }

        fn note(&self, reason: MissReason, capture: &str) {
            note(&self.0, reason, "schema 9", Path::new(capture), NOW).unwrap();
        }

        fn stored(&self) -> Option<LastMiss> {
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

    #[test]
    fn reads_a_missing_file_as_none() {
        assert_eq!(Scratch::new("missing").stored(), None);
    }

    #[test]
    fn round_trips_the_reason_path_time_and_count() {
        let scratch = Scratch::new("round-trip");
        scratch.note(MissReason::Newer, "/shots/a.png");
        assert_eq!(
            scratch.stored(),
            Some(LastMiss {
                unix_seconds: NOW,
                reason: MissReason::Newer,
                detail: "schema 9".into(),
                path: PathBuf::from("/shots/a.png"),
                missed: 1,
            })
        );
    }

    #[test]
    fn counts_every_miss_and_keeps_the_latest_reason_and_path() {
        let scratch = Scratch::new("count");
        scratch.note(MissReason::Newer, "/shots/a.png");
        scratch.note(MissReason::Newer, "/shots/b.png");
        scratch.note(MissReason::WriteFailed, "/shots/c.png");
        let stored = scratch.stored().unwrap();
        assert_eq!(stored.missed, 3);
        assert_eq!(stored.reason, MissReason::WriteFailed);
        assert_eq!(stored.path, PathBuf::from("/shots/c.png"));
        let files = fs::read_dir(scratch.0.parent().unwrap()).unwrap().count();
        assert_eq!(files, 1);
    }

    #[test]
    fn starts_counting_again_after_a_clear() {
        let scratch = Scratch::new("clear");
        scratch.note(MissReason::Unavailable, "/shots/a.png");
        clear(&scratch.0).unwrap();
        assert_eq!(scratch.stored(), None);
        clear(&scratch.0).unwrap();
        scratch.note(MissReason::Unavailable, "/shots/b.png");
        assert_eq!(scratch.stored().unwrap().missed, 1);
    }

    #[test]
    fn replaces_an_unreadable_file_and_counts_from_one() {
        let scratch = Scratch::new("broken");
        fs::create_dir_all(scratch.0.parent().unwrap()).unwrap();
        fs::write(&scratch.0, "reason = \"gremlins\"").unwrap();
        assert!(matches!(
            load_from(&scratch.0),
            Err(LastMissError::Parse { .. })
        ));
        scratch.note(MissReason::Newer, "/shots/a.png");
        assert_eq!(scratch.stored().unwrap().missed, 1);
    }

    #[test]
    fn names_an_import_in_every_fix() {
        for reason in [
            MissReason::Newer,
            MissReason::Unavailable,
            MissReason::WriteFailed,
        ] {
            assert!(reason.fix().contains("kiekje import"), "{reason:?}");
        }
    }
}
