use std::collections::HashMap;
use std::io::Read;
use std::os::fd::AsFd;
use std::sync::{Mutex, mpsc};
use std::thread;
use std::time::Duration;

use zbus::blocking::{Connection, Proxy, proxy::Builder};
use zbus::proxy::CacheProperties;
use zbus::zvariant::{Fd, OwnedValue, Value};

use crate::backends::{Capabilities, CaptureBackend};
use crate::capture::{CaptureError, Frame, MonitorInfo, PixelFormat, check_layout};
use crate::output::Image;

const DESTINATION: &str = "org.kde.KWin";
const PATH: &str = "/org/kde/KWin/ScreenShot2";
const INTERFACE: &str = "org.kde.KWin.ScreenShot2";
const TIMEOUT: Duration = Duration::from_secs(10);
const PIPE_BYTES: usize = 1 << 20;

static CONNECTION: Mutex<Option<Connection>> = Mutex::new(None);
static FRAME_BYTES: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);

fn connection() -> Result<Connection, CaptureError> {
    let mut cached = CONNECTION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(connection) = cached.as_ref() {
        return Ok(connection.clone());
    }
    let connection = zbus::blocking::connection::Builder::session()?
        .method_timeout(TIMEOUT)
        .build()?;
    *cached = Some(connection.clone());
    Ok(connection)
}

fn forget_connection() {
    *CONNECTION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

fn expected_bytes(connector: &str) -> usize {
    FRAME_BYTES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .and_then(|sizes| sizes.get(connector).copied())
        .unwrap_or(0)
}

fn remember_bytes(connector: &str, bytes: usize) {
    FRAME_BYTES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(connector.to_owned(), bytes);
}

pub struct Kwin;

impl CaptureBackend for Kwin {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            cursor: true,
            native_resolution: true,
            sandbox_compatible: false,
        }
    }

    fn capture(
        &self,
        monitors: &[MonitorInfo],
        include_cursor: bool,
    ) -> Result<Vec<Frame>, CaptureError> {
        capture_monitors(monitors, include_cursor)
    }
}

fn capture_monitors(
    monitors: &[MonitorInfo],
    include_cursor: bool,
) -> Result<Vec<Frame>, CaptureError> {
    let connection = connection()?;
    let handles: Vec<_> = monitors
        .iter()
        .cloned()
        .map(|monitor| {
            let connection = connection.clone();
            thread::spawn(move || capture_screen(&connection, monitor, include_cursor))
        })
        .collect();

    let frames: Result<Vec<Frame>, CaptureError> = handles
        .into_iter()
        .map(|handle| {
            handle.join().unwrap_or_else(|_| {
                Err(CaptureError::Unavailable("capture thread panicked".into()))
            })
        })
        .collect();
    if matches!(&frames, Err(CaptureError::Dbus(_) | CaptureError::Io(_))) {
        forget_connection();
    }
    frames
}

fn capture_screen(
    connection: &Connection,
    monitor: MonitorInfo,
    include_cursor: bool,
) -> Result<Frame, CaptureError> {
    let options = HashMap::from([
        ("native-resolution", Value::from(true)),
        ("include-cursor", Value::from(include_cursor)),
    ]);
    let pixels = request(
        connection,
        "CaptureScreen",
        &monitor.connector,
        options,
        expected_bytes(&monitor.connector),
    )?;
    remember_bytes(&monitor.connector, pixels.data.len());

    Ok(Frame {
        monitor,
        width: pixels.width,
        height: pixels.height,
        stride: pixels.stride,
        format: pixels.format,
        data: pixels.data,
    })
}

/// Captures one window by its KWin id, with its title bar and without its shadow, at the
/// window's native resolution.
///
/// KWin renders the window on its own, so windows stacked above it do not show. The id is the
/// window's `internalId`, as `kiekje windows` and `kdotool` print it.
///
/// # Examples
///
/// ```ignore
/// let image = kwin::capture_window("{b4ac2ec8-4500-4f0c-b277-edd28c7aa93c}")?;
/// ```
pub fn capture_window(id: &str) -> Result<Image, CaptureError> {
    let options = HashMap::from([
        ("native-resolution", Value::from(true)),
        ("include-cursor", Value::from(false)),
        ("include-decoration", Value::from(true)),
        ("include-shadow", Value::from(false)),
    ]);
    let connection = connection()?;
    let pixels = request(&connection, "CaptureWindow", id, options, 0);
    if matches!(&pixels, Err(CaptureError::Dbus(_) | CaptureError::Io(_))) {
        forget_connection();
    }
    let pixels = pixels?;
    Ok(Image {
        width: pixels.width,
        height: pixels.height,
        stride: pixels.stride,
        format: pixels.format,
        data: pixels.data,
    })
}

struct Pixels {
    width: u32,
    height: u32,
    stride: usize,
    format: PixelFormat,
    data: Vec<u8>,
}

fn request(
    connection: &Connection,
    method: &str,
    target: &str,
    options: HashMap<&str, Value>,
    expected: usize,
) -> Result<Pixels, CaptureError> {
    let proxy: Proxy = Builder::new(connection)
        .destination(DESTINATION)?
        .path(PATH)?
        .interface(INTERFACE)?
        .cache_properties(CacheProperties::No)
        .build()?;

    let (mut reader, writer) = std::io::pipe()?;
    // A bigger pipe means fewer read calls for a frame of tens of megabytes; the default still works if this fails.
    let _ = rustix::pipe::fcntl_setpipe_size(&writer, PIPE_BYTES);
    let (sender, pixels) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut data = Vec::with_capacity(expected);
        // The receiver is gone only when the capture already timed out.
        let _ = sender.send(reader.read_to_end(&mut data).map(|_| data));
    });

    let reply = proxy.call::<_, _, HashMap<String, OwnedValue>>(
        method,
        &(target, options, Fd::from(writer.as_fd())),
    );
    drop(writer);

    let results = reply.map_err(map_dbus_error)?;
    let data = pixels.recv_timeout(TIMEOUT).map_err(|error| match error {
        mpsc::RecvTimeoutError::Timeout => CaptureError::Timeout,
        mpsc::RecvTimeoutError::Disconnected => {
            CaptureError::Unavailable("pipe reader stopped".into())
        }
    })??;

    let width = read_u32(&results, "width")?;
    let height = read_u32(&results, "height")?;
    let stride = read_u32(&results, "stride")? as usize;
    let format_code = read_u32(&results, "format")?;
    let format = PixelFormat::from_qimage(format_code)
        .ok_or(CaptureError::UnsupportedFormat(format_code))?;

    check_layout(width, height, stride, data.len())?;
    Ok(Pixels {
        width,
        height,
        stride,
        format,
        data,
    })
}

fn read_u32(results: &HashMap<String, OwnedValue>, key: &str) -> Result<u32, CaptureError> {
    results
        .get(key)
        .and_then(|value| value.downcast_ref::<u32>().ok())
        .ok_or_else(|| CaptureError::Decode(format!("KWin reply is missing `{key}`")))
}

fn map_dbus_error(error: zbus::Error) -> CaptureError {
    match &error {
        zbus::Error::MethodError(name, _, _) if name.as_str().ends_with("NoAuthorized") => {
            CaptureError::Unauthorized
        }
        zbus::Error::MethodError(name, _, _) if name.as_str().ends_with("ServiceUnknown") => {
            CaptureError::Absent("KWin is not running".into())
        }
        zbus::Error::MethodError(name, _, _)
            if ["UnknownMethod", "UnknownInterface", "UnknownObject"]
                .iter()
                .any(|missing| name.as_str().ends_with(missing)) =>
        {
            CaptureError::Unavailable("this KWin has no ScreenShot2".into())
        }
        zbus::Error::MethodError(name, _, _) if name.as_str().ends_with("InvalidScreen") => {
            CaptureError::Unavailable("KWin does not know this monitor".into())
        }
        zbus::Error::MethodError(name, _, _) if name.as_str().ends_with("InvalidWindow") => {
            CaptureError::UnknownWindow
        }
        _ => CaptureError::Dbus(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{BackendKind, SkipKind, Skipped};

    fn kind(name: &str) -> Option<SkipKind> {
        let message = zbus::Message::method_call(PATH, "CaptureScreen")
            .unwrap()
            .build(&())
            .unwrap();
        let error = zbus::Error::MethodError(
            zbus::names::OwnedErrorName::try_from(name).unwrap(),
            None,
            message,
        );
        Skipped::new(BackendKind::Kwin, &map_dbus_error(error)).map(|skipped| skipped.kind)
    }

    #[test]
    fn tells_a_kwin_that_refuses_from_one_that_is_not_there() {
        assert_eq!(
            kind("org.kde.KWin.ScreenShot2.Error.NoAuthorized"),
            Some(SkipKind::Unauthorized)
        );
        assert_eq!(
            kind("org.kde.KWin.ScreenShot2.Error.InvalidScreen"),
            Some(SkipKind::Unavailable)
        );
        assert_eq!(
            kind("org.freedesktop.DBus.Error.ServiceUnknown"),
            Some(SkipKind::Absent)
        );
        for lost in ["UnknownMethod", "UnknownInterface", "UnknownObject"] {
            assert_eq!(
                kind(&format!("org.freedesktop.DBus.Error.{lost}")),
                Some(SkipKind::Unavailable)
            );
        }
    }
}
