use std::path::Path;

use gtk::gio;
use gtk::prelude::*;

use crate::config::OpenAfter;

const FILE_MANAGER: &str = "org.freedesktop.FileManager1";
const FILE_MANAGER_PATH: &str = "/org/freedesktop/FileManager1";
const CALL_TIMEOUT_MS: i32 = 2000;
const BRAVE_DESKTOP_IDS: [&str; 4] = [
    "brave-browser.desktop",
    "com.brave.Browser.desktop",
    "brave-browser-stable.desktop",
    "brave.desktop",
];

/// Opens `path` with the desktop's default app for its type.
///
/// Failures are logged, since there is nothing else the caller can do about them.
///
/// # Examples
///
/// ```ignore
/// glib::spawn_future_local(files::open(path));
/// ```
pub async fn open(path: impl AsRef<Path>) {
    launch(&gio::File::for_path(path).uri()).await;
}

/// Opens `path` the way `target` asks: untouched, in Brave, or in the default browser.
///
/// Brave falls back to the default browser, with a warning, when no Brave desktop entry exists.
///
/// # Examples
///
/// ```ignore
/// glib::spawn_future_local(files::open_in(path, config.recording.open_after));
/// ```
pub async fn open_in(path: impl AsRef<Path>, target: OpenAfter) {
    let uri = gio::File::for_path(path).uri();
    let app = match target {
        OpenAfter::Off => return,
        OpenAfter::Brave => brave().or_else(|| {
            warn!("no Brave desktop entry found, using the default browser");
            browser()
        }),
        OpenAfter::Browser => browser(),
    };
    let Some(app) = app else {
        error!("no browser to open {uri} in");
        return;
    };
    if let Err(error) = app
        .launch_uris_future(&[uri.as_str()], gio::AppLaunchContext::NONE)
        .await
    {
        error!("could not open {uri} in {}: {error}", app.name());
    }
}

fn brave() -> Option<gio::AppInfo> {
    gio::AppInfo::all().into_iter().find(|app| {
        app.id()
            .is_some_and(|id| BRAVE_DESKTOP_IDS.contains(&id.as_str()))
    })
}

fn browser() -> Option<gio::AppInfo> {
    gio::AppInfo::default_for_uri_scheme("https")
}

/// Opens a web link in the default browser; failures are logged.
///
/// # Examples
///
/// ```ignore
/// glib::spawn_future_local(files::open_link(release.url));
/// ```
pub async fn open_link(url: String) {
    launch(&url).await;
}

/// Shows `path` selected in the file manager, or opens its folder when no file manager answers.
///
/// Uses `org.freedesktop.FileManager1.ShowItems` on the session bus.
///
/// # Examples
///
/// ```ignore
/// glib::spawn_future_local(files::reveal(path));
/// ```
pub async fn reveal(path: impl AsRef<Path>) {
    let path = path.as_ref();
    let uri = gio::File::for_path(path).uri();
    let shown = match gio::bus_get_future(gio::BusType::Session).await {
        Ok(connection) => connection
            .call_future(
                Some(FILE_MANAGER),
                FILE_MANAGER_PATH,
                FILE_MANAGER,
                "ShowItems",
                Some(&(vec![uri.to_string()], "").to_variant()),
                None,
                gio::DBusCallFlags::NONE,
                CALL_TIMEOUT_MS,
            )
            .await
            .map(|_| ()),
        Err(error) => Err(error),
    };
    if let Err(error) = shown {
        info!(
            "no file manager service ({}), opening the folder",
            error.message()
        );
        if let Some(folder) = path.parent() {
            launch(&gio::File::for_path(folder).uri()).await;
        }
    }
}

async fn launch(uri: &str) {
    if let Err(error) =
        gio::AppInfo::launch_default_for_uri_future(uri, gio::AppLaunchContext::NONE).await
    {
        error!("could not open {uri}: {error}");
    }
}
