use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk::{gio, glib};

use super::Session;
use super::notice::notify;
use super::text::put_on_clipboard;
use crate::config;
use crate::notify::Notice;
use crate::upload::Provider;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Finished {
    Capture,
    Recording,
}

pub(super) fn upload_finished(session: &Rc<Session>, path: PathBuf, finished: Finished) {
    let weak = Rc::downgrade(session);
    glib::spawn_future_local(async move {
        let Ok(settings) = gio::spawn_blocking(|| config::load().upload).await else {
            error!("the config worker stopped");
            return;
        };
        let wanted = match finished {
            Finished::Capture => settings.uploads_captures(),
            Finished::Recording => settings.uploads_recordings(),
        };
        if !wanted {
            return;
        }
        let name = file_name(&path);
        let expiry = settings.expiry;
        info!("uploading {name} with {}", settings.provider);
        let sent = gio::spawn_blocking(move || {
            Provider::resolve(&settings.provider, &config::uploaders_dir())?.send(
                &path,
                expiry,
                &mut |_, _| {},
            )
        })
        .await;
        let Some(session) = weak.upgrade() else {
            return;
        };
        let notice = match sent {
            Ok(Ok(uploaded)) => {
                let link = uploaded.link;
                let copied = match put_on_clipboard(&session, &link) {
                    Ok(()) => true,
                    Err(reason) => {
                        error!("could not copy the link to {name}: {reason}");
                        false
                    }
                };
                info!("uploaded {name}");
                Notice::Uploaded {
                    name,
                    link,
                    expiry: uploaded.expires.map(|_| expiry),
                    copied,
                }
            }
            Ok(Err(error)) => {
                error!("{name} was not uploaded: {error}");
                Notice::UploadFailed {
                    name,
                    reason: error.to_string(),
                }
            }
            Err(_) => {
                error!("the upload worker stopped");
                Notice::UploadFailed {
                    name,
                    reason: "the upload worker stopped".to_owned(),
                }
            }
        };
        notify(&session, notice);
    });
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}
