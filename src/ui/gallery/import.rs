use std::rc::Rc;

use gtk::{gio, glib};

use super::Gallery;
use crate::library::import::{self, ImportError};

pub(super) const ACTION: &str = "import";

impl Gallery {
    pub(super) fn import(self: &Rc<Self>, action: &gio::SimpleAction) {
        action.set_enabled(false);
        self.working("Looking for files the gallery does not list");
        let gallery = self.clone();
        let action = action.clone();
        glib::spawn_future_local(async move {
            let imported = gio::spawn_blocking(import::run).await;
            action.set_enabled(true);
            match imported {
                Ok(Ok(imported)) => {
                    info!("import: {}", imported.summary());
                    gallery.say(&imported.summary(), false);
                    if imported.added > 0 {
                        gallery.reload();
                    }
                }
                Ok(Err(error)) => {
                    warn!("import failed: {error}");
                    gallery.say(&failure(&error), true);
                }
                Err(_) => {
                    error!("the import worker stopped");
                    gallery.say("The import stopped. Try again.", true);
                }
            }
        });
    }
}

fn failure(error: &ImportError) -> String {
    match error {
        ImportError::Newer(_) => "Nothing imported. A newer Kiekje wrote the library, so this build can't add to it. Install that build or a newer one first.".to_owned(),
        ImportError::Library(error) => format!("Nothing imported: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::LibraryError;

    #[test]
    fn says_why_nothing_was_imported() {
        assert!(failure(&ImportError::Newer(9)).contains("A newer Kiekje wrote the library"));
        assert_eq!(
            failure(&ImportError::Library(LibraryError::Path("/shots/x".into()))),
            "Nothing imported: /shots/x is not valid UTF-8, so it can't be stored"
        );
    }
}
