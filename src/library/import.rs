use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use gtk::gdk_pixbuf::Pixbuf;
use thiserror::Error;

use super::{Library, LibraryError, NewCapture, is_video, thumbs};
use crate::capture::CaptureMode;
use crate::config;
use crate::record;
use crate::storage::last_miss;

const EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webm", "mp4"];
const GUESSED_MODES: [CaptureMode; 3] = [
    CaptureMode::Fullscreen,
    CaptureMode::Window,
    CaptureMode::Region,
];

#[derive(Debug, Error)]
pub enum ImportError {
    #[error(
        "a newer Kiekje wrote the library (schema {0}), so this build adds nothing to it; install that build or a newer one and import again"
    )]
    Newer(i64),
    #[error(transparent)]
    Library(LibraryError),
}

impl From<LibraryError> for ImportError {
    fn from(error: LibraryError) -> Self {
        match error {
            LibraryError::Newer(version) => Self::Newer(version),
            other => Self::Library(other),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    pub added: usize,
    pub unreadable: usize,
}

impl Imported {
    /// Says in a sentence or two how many files were added and how many could not be read.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// assert_eq!(Imported { added: 1, unreadable: 0 }.summary(), "Added 1 file to the gallery.");
    /// ```
    pub fn summary(self) -> String {
        let added = match (self.added, self.unreadable) {
            (0, 0) => {
                return "Nothing to import, the gallery lists every file in the capture folders."
                    .to_owned();
            }
            (0, _) => "Added no files.".to_owned(),
            (1, _) => "Added 1 file to the gallery.".to_owned(),
            (count, _) => format!("Added {count} files to the gallery."),
        };
        match self.unreadable {
            0 => added,
            1 => format!("{added} Skipped 1 file that could not be read."),
            count => format!("{added} Skipped {count} files that could not be read."),
        }
    }
}

/// Returns the folders an import looks in: the capture folder from the config and the recordings
/// folder.
///
/// # Examples
///
/// ```ignore
/// let imported = import::import_into(&library::path(), &last_miss::path(), &import::folders())?;
/// ```
pub fn folders() -> Vec<PathBuf> {
    let mut folders = vec![config::load().storage.captures_dir(), record::folder()];
    folders.dedup();
    folders
}

/// Adds the images and recordings in the capture folders that the library does not list yet.
///
/// Refuses with [`ImportError::Newer`] and writes nothing when a newer build wrote the library.
/// Reads every new file, so call it off the GTK main thread.
///
/// # Examples
///
/// ```ignore
/// let imported = import::run()?;
/// println!("added {}", imported.added);
/// ```
pub fn run() -> Result<Imported, ImportError> {
    import_into(&super::path(), &last_miss::path(), &folders())
}

/// Adds the unlisted images and recordings in `folders` to the library at `library`, and clears
/// the stored miss at `last` once it worked.
///
/// # Examples
///
/// ```ignore
/// let imported = import_into(&library::path(), &last_miss::path(), &[captures])?;
/// ```
pub fn import_into(
    library: &Path,
    last: &Path,
    folders: &[PathBuf],
) -> Result<Imported, ImportError> {
    let mut opened = Library::open(library)?;
    let listed = opened.paths()?;
    let found = unlisted(folders.iter().flat_map(|folder| files_in(folder)), &listed);
    let mut captures = Vec::with_capacity(found.len());
    let mut unreadable = 0;
    for path in found {
        match describe(&path) {
            Some(capture) => captures.push(capture),
            None => unreadable += 1,
        }
    }
    let added = opened.add_unlisted(&captures)?;
    if let Err(error) = last_miss::clear(last) {
        warn!("{error}");
    }
    Ok(Imported { added, unreadable })
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    match fs::read_dir(folder) {
        Ok(entries) => entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .collect(),
        Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
        Err(error) => {
            warn!("could not read {}: {error}", folder.display());
            Vec::new()
        }
    }
}

fn importable(path: &Path) -> bool {
    let visible = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| !name.starts_with('.'));
    let known = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        });
    visible && known && path.to_str().is_some()
}

fn unlisted(
    candidates: impl IntoIterator<Item = PathBuf>,
    listed: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = candidates
        .into_iter()
        .filter(|path| importable(path) && !listed.contains(path))
        .collect();
    found.sort();
    found.dedup();
    found
}

fn guess_mode(path: &Path) -> CaptureMode {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let words: Vec<&str> = stem.split(['-', '_', ' ', '.']).collect();
    let fallback = if is_video(path) {
        CaptureMode::Fullscreen
    } else {
        CaptureMode::Region
    };
    GUESSED_MODES
        .into_iter()
        .find(|mode| words.contains(&mode.file_label()))
        .unwrap_or(fallback)
}

fn describe(path: &Path) -> Option<NewCapture> {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) => {
            warn!("skipped {}: {error}", path.display());
            return None;
        }
    };
    let (width, height) = if is_video(path) {
        thumbs::video_size(path).unwrap_or_else(|error| {
            warn!("recording size unknown: {error}");
            (0, 0)
        })
    } else {
        let Some((_, width, height)) = Pixbuf::file_info(path) else {
            warn!("skipped {}: not a readable image", path.display());
            return None;
        };
        (
            u32::try_from(width).unwrap_or(0),
            u32::try_from(height).unwrap_or(0),
        )
    };
    let created_us = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .and_then(|elapsed| i64::try_from(elapsed.as_micros()).ok())
        .unwrap_or_default();
    Some(NewCapture {
        path: path.to_path_buf(),
        mode: guess_mode(path),
        width,
        height,
        bytes: metadata.len(),
        created_us,
        unsaved: false,
        annotated: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("kiekje-import-{name}-{}", std::process::id()));
        // A leftover folder from an earlier run may or may not exist.
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn write_png(path: &Path, width: u32, height: u32) {
        let file = fs::File::create(path).unwrap();
        let mut encoder = png::Encoder::new(file, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let pixels = vec![0u8; usize::try_from(width * height * 4).unwrap()];
        writer.write_image_data(&pixels).unwrap();
    }

    #[test]
    fn counts_images_and_recordings_the_library_does_not_list() {
        let listed = HashSet::from([PathBuf::from("/shots/listed.png")]);
        let found = unlisted(
            [
                "/shots/listed.png",
                "/shots/new.png",
                "/shots/photo.JPG",
                "/videos/clip.webm",
                "/videos/clip.gif",
                "/videos/clip.mp4",
                "/shots/notes.txt",
                "/shots/.hidden.png",
                "/shots/config.toml.4-2.tmp",
                "/shots/new.png",
            ]
            .map(PathBuf::from),
            &listed,
        );
        assert_eq!(
            found,
            [
                "/shots/new.png",
                "/shots/photo.JPG",
                "/videos/clip.gif",
                "/videos/clip.mp4",
                "/videos/clip.webm",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn reports_how_many_files_were_added_and_skipped() {
        let summary = |added, unreadable| Imported { added, unreadable }.summary();
        assert_eq!(
            summary(0, 0),
            "Nothing to import, the gallery lists every file in the capture folders."
        );
        assert_eq!(summary(1, 0), "Added 1 file to the gallery.");
        assert_eq!(
            summary(109, 2),
            "Added 109 files to the gallery. Skipped 2 files that could not be read."
        );
        assert_eq!(
            summary(0, 1),
            "Added no files. Skipped 1 file that could not be read."
        );
    }

    #[test]
    fn guesses_the_mode_from_the_file_name() {
        let mode = |name: &str| guess_mode(Path::new(name));
        assert_eq!(
            mode("kiekje-window-2026-10-23-11-20-00.png"),
            CaptureMode::Window
        );
        assert_eq!(mode("kiekje-fullscreen-2026.jpg"), CaptureMode::Fullscreen);
        assert_eq!(mode("kiekje-region-2026.png"), CaptureMode::Region);
        assert_eq!(mode("holiday.png"), CaptureMode::Region);
        assert_eq!(mode("kiekje-recording-2026.webm"), CaptureMode::Fullscreen);
    }

    #[test]
    fn adds_unlisted_images_with_their_size_and_clears_the_miss() {
        let folder = scratch("adds");
        let library = folder.join("library.db");
        let last = folder.join("last-miss.toml");
        let shots = folder.join("shots");
        fs::create_dir_all(&shots).unwrap();
        write_png(&shots.join("kiekje-window-a.png"), 3, 2);
        write_png(&shots.join("listed.png"), 1, 1);
        fs::write(shots.join("broken.png"), b"not a png").unwrap();
        fs::write(shots.join("notes.txt"), b"text").unwrap();
        fs::write(&last, "stale").unwrap();
        Library::open(&library)
            .unwrap()
            .insert(&NewCapture {
                path: shots.join("listed.png"),
                mode: CaptureMode::Region,
                width: 1,
                height: 1,
                bytes: 1,
                created_us: 1,
                unsaved: false,
                annotated: false,
            })
            .unwrap();
        let imported = import_into(&library, &last, &[shots.clone(), folder.join("gone")]).unwrap();
        assert_eq!(
            imported,
            Imported {
                added: 1,
                unreadable: 1
            }
        );
        let all = Library::open(&library).unwrap().all().unwrap();
        let added = all
            .iter()
            .find(|capture| capture.path == shots.join("kiekje-window-a.png"))
            .unwrap();
        assert_eq!((added.width, added.height), (3, 2));
        assert_eq!(added.mode, CaptureMode::Window);
        assert!(!last.exists());
        let again = import_into(&library, &last, &[shots]).unwrap();
        assert_eq!(again.added, 0);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn imports_nothing_into_a_library_from_a_newer_build() {
        let folder = scratch("newer");
        let library = folder.join("library.db");
        let last = folder.join("last-miss.toml");
        write_png(&folder.join("a.png"), 1, 1);
        drop(Library::open(&library).unwrap());
        Connection::open(&library)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        fs::write(&last, "kept").unwrap();
        let refused = import_into(&library, &last, std::slice::from_ref(&folder));
        assert!(matches!(refused, Err(ImportError::Newer(99))));
        assert!(last.exists());
        let count: i64 = Connection::open(&library)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM captures", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0);
        fs::remove_dir_all(folder).unwrap();
    }
}
