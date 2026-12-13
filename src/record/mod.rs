mod animation;
mod gst;
mod pause;
mod portal;
mod tokens;

use std::ffi::CStr;
use std::fmt;
use std::fs;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

pub use animation::{Exported, export as export_gif};
pub use gst::GstError;

use pause::{AUDIO_VALVE, Pauser, VIDEO_VALVE};

use gtk::glib;
use thiserror::Error;

use crate::config::RecordingFormat;
use crate::storage::{self, Stamp};
use crate::{config, sound};

// Compositors send no frames while the screen is still, and the muxer then holds the sound back until it stalls.
const KEEPALIVE_MS: u32 = 200;
const FINISH_WAIT: Duration = Duration::from_secs(10);
const POSTER_WAIT: Duration = Duration::from_secs(10);
const ERROR_POLL: Duration = Duration::from_millis(200);
const POSTER_LANES: usize = 2;
const MAX_RATE: u32 = 30;
const MAX_WIDTH: u32 = 2560;
const AUDIO_BITRATE: u32 = 128_000;
const SYSTEM_SOURCE: &str =
    "pulsesrc device=@DEFAULT_MONITOR@ provide-clock=false do-timestamp=true";
const MICROPHONE_SOURCE: &str = "pulsesrc provide-clock=false do-timestamp=true";
const H264_ENCODERS: [VideoEncoder; 4] = [
    VideoEncoder::VaH264,
    VideoEncoder::VaapiH264,
    VideoEncoder::X264,
    VideoEncoder::OpenH264,
];
const AAC_ENCODERS: [AudioEncoder; 2] = [AudioEncoder::FdkAac, AudioEncoder::LibavAac];

#[derive(Debug, Error)]
pub enum RecordError {
    #[error("the screen picker was closed")]
    Canceled,
    #[error("{0}")]
    Unavailable(String),
    #[error(transparent)]
    Gst(#[from] GstError),
    #[error("the ScreenCast portal failed: {0}")]
    Portal(String),
    #[error("D-Bus: {0}")]
    Dbus(#[from] zbus::Error),
    #[error("the recording pipeline failed: {0}")]
    Pipeline(String),
    #[error("the GIF could not be made: {0}")]
    Gif(String),
    #[error("the recording could not be saved: {0}")]
    Save(#[from] std::io::Error),
    #[error("the recording ended early; kept {path}: {source}")]
    Partial {
        path: PathBuf,
        source: Box<RecordError>,
    },
}

/// A region of one monitor to record, in the monitor's frame pixels.
///
/// `origin` is the monitor's logical position, used to check that the screen picked in the
/// portal is the one the region was selected on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
    pub frame: (u32, u32),
    pub origin: (i32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Edges {
    left: u32,
    right: u32,
    top: u32,
    bottom: u32,
}

impl Area {
    fn edges(self) -> Option<Edges> {
        let left = self.left & !1;
        let top = self.top & !1;
        let right_edge = (self.left + self.width).min(self.frame.0);
        let bottom_edge = (self.top + self.height).min(self.frame.1);
        let width = right_edge.checked_sub(left)? & !1;
        let height = bottom_edge.checked_sub(top)? & !1;
        (width >= 2 && height >= 2).then_some(Edges {
            left,
            right: self.frame.0 - left - width,
            top,
            bottom: self.frame.1 - top - height,
        })
    }
}

/// The GStreamer element that encodes the video of a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoEncoder {
    Vp8,
    VaH264,
    VaapiH264,
    X264,
    OpenH264,
}

impl VideoEncoder {
    fn factory(self) -> &'static CStr {
        match self {
            Self::Vp8 => c"vp8enc",
            Self::VaH264 => c"vah264enc",
            Self::VaapiH264 => c"vaapih264enc",
            Self::X264 => c"x264enc",
            Self::OpenH264 => c"openh264enc",
        }
    }

    pub fn name(self) -> &'static str {
        self.factory().to_str().unwrap_or_default()
    }

    fn stage(self, threads: usize) -> String {
        match self {
            Self::Vp8 => format!(
                "vp8enc deadline=1 cpu-used=8 threads={threads} end-usage=vbr target-bitrate=8000000 \
                 ! webmmux name=mux"
            ),
            Self::VaH264 | Self::VaapiH264 => format!(
                "video/x-raw,format=NV12 ! {} ! h264parse ! mp4mux name=mux fragment-duration=1000",
                self.name()
            ),
            Self::X264 => format!(
                "video/x-raw,format=I420 \
                 ! x264enc speed-preset=veryfast tune=zerolatency bitrate=8000 key-int-max=60 threads={threads} \
                 ! h264parse ! mp4mux name=mux fragment-duration=1000"
            ),
            Self::OpenH264 => "video/x-raw,format=I420 ! openh264enc bitrate=8000000 \
                 ! h264parse ! mp4mux name=mux fragment-duration=1000"
                .to_owned(),
        }
    }
}

/// The GStreamer element that encodes the sound of a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioEncoder {
    Opus,
    FdkAac,
    LibavAac,
}

impl AudioEncoder {
    fn factory(self) -> &'static CStr {
        match self {
            Self::Opus => c"opusenc",
            Self::FdkAac => c"fdkaacenc",
            Self::LibavAac => c"avenc_aac",
        }
    }

    pub fn name(self) -> &'static str {
        self.factory().to_str().unwrap_or_default()
    }

    pub fn codec(self) -> &'static str {
        match self {
            Self::Opus => "Opus",
            Self::FdkAac | Self::LibavAac => "AAC",
        }
    }
}

/// The encoders a recording in one format uses, picked from the installed GStreamer elements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Encoders {
    pub video: VideoEncoder,
    pub audio: AudioEncoder,
}

impl Encoders {
    const WEBM: Self = Self {
        video: VideoEncoder::Vp8,
        audio: AudioEncoder::Opus,
    };
}

impl fmt::Display for Encoders {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self.video {
            VideoEncoder::Vp8 => write!(formatter, "WebM, VP8 and {}", self.audio.codec()),
            video => write!(
                formatter,
                "MP4, H.264 with {} and {} with {}",
                video.name(),
                self.audio.codec(),
                self.audio.name()
            ),
        }
    }
}

#[derive(Debug)]
pub enum Event {
    Countdown { beeps: bool, proceed: Sender<bool> },
    Started,
    Paused,
    Resumed,
    NotPaused(String),
    Saved(PathBuf),
    Partial { path: PathBuf, error: RecordError },
    Failed(RecordError),
}

/// A recording in progress; [`Recording::stop`] finishes the file.
pub struct Recording {
    requests: Sender<Request>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    Save,
    Discard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Request {
    Stop(Stop),
    Pause,
    Resume,
}

impl Recording {
    /// Asks the worker to finish the file; a [`Event::Saved`] or [`Event::Failed`] follows.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// recording.stop();
    /// ```
    pub fn stop(&self) {
        // A gone worker has already sent its last event, so there is nothing left to stop.
        let _ = self.requests.send(Request::Stop(Stop::Save));
    }

    /// Asks the worker to stop and delete what it recorded; a [`Event::Failed`] with
    /// [`RecordError::Canceled`] follows.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// recording.cancel();
    /// ```
    pub fn cancel(&self) {
        // A gone worker has already sent its last event, so there is nothing left to cancel.
        let _ = self.requests.send(Request::Stop(Stop::Discard));
    }

    /// Asks the worker to stop writing until [`Recording::resume`]; an [`Event::Paused`] or
    /// [`Event::NotPaused`] follows.
    ///
    /// The paused time is left out of the file. Before the recording has started this does nothing.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// recording.pause();
    /// ```
    pub fn pause(&self) {
        // A gone worker has already sent its last event, so there is nothing left to pause.
        let _ = self.requests.send(Request::Pause);
    }

    /// Asks a paused worker to write again; an [`Event::Resumed`] follows.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// recording.resume();
    /// ```
    pub fn resume(&self) {
        // A gone worker has already sent its last event, so there is nothing left to resume.
        let _ = self.requests.send(Request::Resume);
    }
}

/// Checks whether this system can record in the chosen format and returns the encoders it would use.
///
/// Needs GStreamer with the PipeWire elements, the encoders and muxer of `recording.format`, and the
/// PulseAudio and Opus elements when `recording` asks for sound. The ScreenCast portal is checked
/// when a recording starts. Loads GStreamer, so call it off the GTK main thread.
///
/// # Examples
///
/// ```ignore
/// if let Err(reason) = record::check(config::load().recording) { println!("recording is off: {reason}"); }
/// ```
pub fn check(recording: config::Recording) -> Result<Encoders, GstError> {
    gst::check()?;
    if recording.system_audio || recording.microphone {
        gst::check_audio()?;
    }
    encoders(recording.format)
}

/// Picks the encoders for `format`: VP8 and Opus for WebM, and for MP4 the first H.264 encoder of
/// `vah264enc`, `vaapih264enc`, `x264enc` and `openh264enc` with AAC when an AAC encoder exists.
///
/// Fails with the package to install when the format's muxer or every H.264 encoder is missing.
/// Loads GStreamer, so call it off the GTK main thread.
///
/// # Examples
///
/// ```ignore
/// let mp4 = record::encoders(RecordingFormat::Mp4).is_ok();
/// ```
pub fn encoders(format: RecordingFormat) -> Result<Encoders, GstError> {
    match format {
        RecordingFormat::WebM => gst::check_webm()?,
        RecordingFormat::Mp4 => gst::check_mp4()?,
    }
    pick(format, gst::has)
}

fn pick(
    format: RecordingFormat,
    has: impl Fn(&CStr) -> Result<bool, GstError>,
) -> Result<Encoders, GstError> {
    if format == RecordingFormat::WebM {
        return Ok(Encoders::WEBM);
    }
    let mut video = None;
    for encoder in H264_ENCODERS {
        if has(encoder.factory())? {
            video = Some(encoder);
            break;
        }
    }
    let video = video.ok_or_else(|| GstError::MissingElement {
        element: VideoEncoder::X264.name().to_owned(),
        package: gst::H264_PACKAGE,
    })?;
    let mut audio = AudioEncoder::Opus;
    for encoder in AAC_ENCODERS {
        if has(encoder.factory())? {
            audio = encoder;
            break;
        }
    }
    Ok(Encoders { video, audio })
}

/// Returns `$XDG_VIDEOS_DIR/Kiekje`, where recordings are saved.
///
/// # Examples
///
/// ```ignore
/// let folder = record::folder();
/// ```
pub fn folder() -> PathBuf {
    glib::user_special_dir(glib::UserDirectory::Videos)
        .unwrap_or_else(|| glib::home_dir().join("Videos"))
        .join("Kiekje")
}

/// Starts a recording on a worker thread and reports its progress over `events`.
///
/// The desktop's screen picker opens first. With an `area` the picker offers monitors only and the
/// recording is cropped to that region. The file is written to the cache and moved into [`folder`]
/// when the recording finishes.
///
/// # Examples
///
/// ```ignore
/// let recording = record::start(sender, None);
/// ```
pub fn start(events: async_channel::Sender<Event>, area: Option<Area>) -> Recording {
    let (requests, received) = mpsc::channel();
    thread::spawn(move || {
        let event = outcome(run(&events, &received, area));
        send(&events, event);
    });
    Recording { requests }
}

fn send(events: &async_channel::Sender<Event>, event: Event) {
    if events.send_blocking(event).is_err() {
        warn!("a recording event was dropped, the app is shutting down");
    }
}

fn outcome(result: Result<PathBuf, RecordError>) -> Event {
    match result {
        Ok(path) => Event::Saved(path),
        Err(RecordError::Partial { path, source }) => Event::Partial {
            path,
            error: *source,
        },
        Err(error) => Event::Failed(error),
    }
}

fn run(
    events: &async_channel::Sender<Event>,
    requests: &Receiver<Request>,
    area: Option<Area>,
) -> Result<PathBuf, RecordError> {
    let audio = config::load().recording;
    let encoders = check(audio)?;
    let edges =
        match area {
            Some(area) => Some(area.edges().ok_or_else(|| {
                RecordError::Unavailable("the region is too small to record".into())
            })?),
            None => None,
        };
    let key = area.map_or_else(
        || "any".to_owned(),
        |area| format!("monitor-{}-{}", area.origin.0, area.origin.1),
    );
    let stream = portal::open(area.is_some(), tokens::load(&key).as_deref())?;
    if let (Some(area), Some(position)) = (area, stream.position)
        && position != area.origin
    {
        tokens::forget(&key);
        return Err(RecordError::Unavailable(
            "the screen you picked is not the one the region is on".into(),
        ));
    }
    if let Some(token) = &stream.restore_token {
        tokens::store(&key, token);
    }
    await_countdown(events, requests)?;
    if stop_requested(requests) {
        return Err(RecordError::Canceled);
    }
    let scratch = glib::user_cache_dir().join("kiekje").join("recording");
    fs::create_dir_all(&scratch)?;
    let file = scratch.join(format!(
        "{}.{}",
        file_stem(&storage::now()),
        audio.format.extension()
    ));
    let description = pipeline(
        stream.fd.as_raw_fd(),
        stream.node,
        &file,
        area.zip(edges),
        audio,
        encoders,
    )?;
    let pipeline = gst::Pipeline::start(&description)?;
    if events.send_blocking(Event::Started).is_err() {
        return Err(RecordError::Canceled);
    }
    let mut pauser = Pauser::new(&pipeline, audio.system_audio || audio.microphone);
    if let Err(error) = &pauser {
        warn!("this recording can't be paused: {error}");
    }
    let mut stop = Stop::Save;
    let finished = loop {
        match pipeline.poll(Duration::ZERO) {
            Some(gst::Poll::Failed(reason)) => break Err(RecordError::Pipeline(reason)),
            Some(gst::Poll::Ended) => break Ok(()),
            None => {}
        }
        match requests.recv_timeout(ERROR_POLL) {
            Ok(Request::Stop(requested)) => {
                stop = requested;
                break finish(&pipeline, &mut pauser);
            }
            Ok(Request::Pause) => {
                if let Some(event) = pause(&pipeline, &mut pauser) {
                    send(events, event);
                }
            }
            Ok(Request::Resume) => {
                if let Ok(pauser) = &mut pauser
                    && pauser.resume(&pipeline)
                {
                    send(events, Event::Resumed);
                }
            }
            Err(RecvTimeoutError::Disconnected) => break finish(&pipeline, &mut pauser),
            Err(RecvTimeoutError::Timeout) => {}
        }
    };
    drop(pauser);
    drop(pipeline);
    drop(stream);
    if stop == Stop::Discard {
        discard(&file);
        return Err(RecordError::Canceled);
    }
    let finished = match finished {
        Err(error) if fs::metadata(&file).map_or(0, |metadata| metadata.len()) == 0 => {
            discard(&file);
            return Err(error);
        }
        Err(error) => {
            warn!("{error}; keeping what was written");
            Err(error)
        }
        Ok(()) => Ok(()),
    };
    let path = match storage::move_into(&file, &folder()) {
        Ok(path) => path,
        Err(error) if finished.is_err() => {
            error!("could not move the partial recording: {error}");
            file
        }
        Err(error) => return Err(error.into()),
    };
    match finished {
        Ok(()) => Ok(path),
        Err(source) => Err(RecordError::Partial {
            path,
            source: Box::new(source),
        }),
    }
}

fn pause(pipeline: &gst::Pipeline, pauser: &mut Result<Pauser, RecordError>) -> Option<Event> {
    match pauser {
        Ok(pauser) => match pauser.pause(pipeline) {
            Ok(true) => Some(Event::Paused),
            Ok(false) => None,
            Err(error) => Some(Event::NotPaused(error.to_string())),
        },
        Err(error) => Some(Event::NotPaused(error.to_string())),
    }
}

fn finish(
    pipeline: &gst::Pipeline,
    pauser: &mut Result<Pauser, RecordError>,
) -> Result<(), RecordError> {
    if let Ok(pauser) = pauser {
        pauser.before_finish(pipeline);
    }
    pipeline.finish(FINISH_WAIT)
}

fn stop_requested(requests: &Receiver<Request>) -> bool {
    requests
        .try_iter()
        .any(|request| matches!(request, Request::Stop(_)))
}

fn await_countdown(
    events: &async_channel::Sender<Event>,
    requests: &Receiver<Request>,
) -> Result<(), RecordError> {
    let beeps = config::load().notifications.sound;
    if beeps {
        sound::check();
    }
    let (proceed, answer) = mpsc::channel();
    events
        .send_blocking(Event::Countdown { beeps, proceed })
        .map_err(|_| RecordError::Canceled)?;
    loop {
        match answer.recv_timeout(ERROR_POLL) {
            Ok(true) => return Ok(()),
            Ok(false) | Err(RecvTimeoutError::Disconnected) => return Err(RecordError::Canceled),
            Err(RecvTimeoutError::Timeout) => {
                if stop_requested(requests) {
                    return Err(RecordError::Canceled);
                }
            }
        }
    }
}

fn discard(file: &Path) {
    if let Err(error) = fs::remove_file(file)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        error!("could not remove {}: {error}", file.display());
    }
}

fn file_stem(stamp: &Stamp) -> String {
    format!(
        "kiekje-recording-{:04}-{:02}-{:02}-{:02}-{:02}-{:02}",
        stamp.year, stamp.month, stamp.day, stamp.hour, stamp.minute, stamp.second
    )
}

fn quoted(file: &Path) -> Result<&str, RecordError> {
    file.to_str()
        .filter(|location| !location.contains(['"', '\\']))
        .ok_or_else(|| {
            RecordError::Unavailable(format!(
                "the path {} can't be passed to GStreamer",
                file.display()
            ))
        })
}

fn crop_stage(region: Option<(Area, Edges)>) -> String {
    region.map_or_else(String::new, |(area, edges)| {
        format!(
            "! videoscale name=frame ! video/x-raw,width={},height={},pixel-aspect-ratio=1/1 \
             ! videocrop left={} right={} top={} bottom={} ",
            area.frame.0, area.frame.1, edges.left, edges.right, edges.top, edges.bottom
        )
    })
}

fn audio_stage(audio: config::Recording, encoder: AudioEncoder) -> String {
    let encoder = format!("{} bitrate={AUDIO_BITRATE} ! queue ! mux.", encoder.name());
    let convert = "! queue ! audioconvert ! audioresample";
    let valve = format!("valve name={AUDIO_VALVE} drop=false");
    match (audio.system_audio, audio.microphone) {
        (false, false) => String::new(),
        (true, false) => format!(" {SYSTEM_SOURCE} ! {valve} {convert} ! {encoder}"),
        (false, true) => format!(" {MICROPHONE_SOURCE} ! {valve} {convert} ! {encoder}"),
        (true, true) => format!(
            " audiomixer name=mix start-time-selection=first latency=50000000 \
             ! {valve} ! audioconvert ! {encoder} \
             {SYSTEM_SOURCE} {convert} ! mix. \
             {MICROPHONE_SOURCE} {convert} ! mix."
        ),
    }
}

fn pipeline(
    fd: i32,
    node: u32,
    file: &Path,
    region: Option<(Area, Edges)>,
    audio: config::Recording,
    encoders: Encoders,
) -> Result<String, RecordError> {
    let location = quoted(file)?;
    let threads = thread::available_parallelism().map_or(2, |count| count.get().min(8));
    let crop = crop_stage(region);
    let video = encoders.video.stage(threads);
    let sound = audio_stage(audio, encoders.audio);
    Ok(format!(
        "pipewiresrc fd={fd} path={node} do-timestamp=true keepalive-time={KEEPALIVE_MS} resend-last=true \
         ! video/x-raw,pixel-aspect-ratio=1/1 \
         ! videorate drop-only=true max-rate={MAX_RATE} \
         ! valve name={VIDEO_VALVE} drop=false \
         {crop}! videoscale name=limit ! video/x-raw,width=[1,{MAX_WIDTH}],pixel-aspect-ratio=1/1 \
         ! videoconvert \
         ! queue leaky=downstream max-size-buffers=4 max-size-time=0 max-size-bytes=0 \
         ! {video} ! filesink location=\"{location}\"{sound}"
    ))
}

fn poster_pipeline(video: &Path, png: &Path, edge: Option<u32>) -> Result<String, RecordError> {
    let (video, png) = (quoted(video)?, quoted(png)?);
    let scale = edge.map_or_else(String::new, |edge| {
        format!("! videoscale ! video/x-raw,width=[1,{edge}],pixel-aspect-ratio=1/1 ")
    });
    Ok(format!(
        "filesrc location=\"{video}\" ! decodebin {scale}! videoconvert \
         ! pngenc snapshot=true compression-level=1 ! filesink location=\"{png}\""
    ))
}

struct Gate {
    open: Mutex<usize>,
    freed: Condvar,
}

struct Permit<'a>(&'a Gate);

impl Gate {
    fn enter(&self) -> Permit<'_> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        while *open >= POSTER_LANES {
            open = self
                .freed
                .wait(open)
                .unwrap_or_else(PoisonError::into_inner);
        }
        *open += 1;
        Permit(self)
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        *self.0.open.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        self.0.freed.notify_one();
    }
}

static POSTERS: Gate = Gate {
    open: Mutex::new(0),
    freed: Condvar::new(),
};

/// Writes the first frame of the recording at `video` to `png`, at full size or fitted to `edge` px wide.
///
/// At most two posters decode at once, the rest wait. Loads GStreamer and decodes, so call it off
/// the GTK main thread.
///
/// # Examples
///
/// ```ignore
/// record::poster(Path::new("/home/me/Videos/Kiekje/clip.webm"), Path::new("/tmp/poster.png"), Some(640))?;
/// ```
pub fn poster(video: &Path, png: &Path, edge: Option<u32>) -> Result<(), RecordError> {
    let description = poster_pipeline(video, png, edge)?;
    let _permit = POSTERS.enter();
    gst::Pipeline::start(&description)?.wait_end(POSTER_WAIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SILENT: config::Recording = config::Recording {
        system_audio: false,
        microphone: false,
        format: RecordingFormat::WebM,
        open_after: config::OpenAfter::Off,
    };

    #[test]
    fn maps_a_preserved_partial_recording_to_its_own_event() {
        let path = PathBuf::from("/videos/partial.webm");
        let event = outcome(Err(RecordError::Partial {
            path: path.clone(),
            source: Box::new(RecordError::Pipeline("stopped early".into())),
        }));
        assert!(
            matches!(event, Event::Partial { path: saved, error: RecordError::Pipeline(_) } if saved == path)
        );
    }

    #[test]
    fn names_a_recording_after_its_start_time() {
        let stamp = Stamp {
            year: 2026,
            month: 10,
            day: 5,
            hour: 9,
            minute: 3,
            second: 7,
        };
        assert_eq!(file_stem(&stamp), "kiekje-recording-2026-10-05-09-03-07");
    }

    #[test]
    fn quotes_the_file_in_the_pipeline() {
        let description = pipeline(
            7,
            42,
            Path::new("/home/a b/rec.webm"),
            None,
            SILENT,
            Encoders::WEBM,
        )
        .unwrap();
        assert!(description.starts_with("pipewiresrc fd=7 path=42 "));
        assert!(description.contains(" keepalive-time=200 resend-last=true "));
        assert!(description.ends_with("filesink location=\"/home/a b/rec.webm\""));
    }

    #[test]
    fn records_no_sound_when_both_sources_are_off() {
        let description =
            pipeline(7, 42, Path::new("/rec.webm"), None, SILENT, Encoders::WEBM).unwrap();
        assert!(!description.contains("pulsesrc"));
        assert!(!description.contains("opusenc"));
    }

    #[test]
    fn muxes_system_audio_from_the_default_output_monitor() {
        let audio = config::Recording {
            system_audio: true,
            microphone: false,
            format: RecordingFormat::WebM,
            open_after: config::OpenAfter::Off,
        };
        let description =
            pipeline(7, 42, Path::new("/rec.webm"), None, audio, Encoders::WEBM).unwrap();
        assert_eq!(description.matches("pulsesrc").count(), 1);
        assert!(description.contains("pulsesrc device=@DEFAULT_MONITOR@"));
        assert!(description.contains("opusenc bitrate=128000 ! queue ! mux."));
        assert!(!description.contains("audiomixer"));
    }

    #[test]
    fn records_the_microphone_from_the_default_input() {
        let audio = config::Recording {
            system_audio: false,
            microphone: true,
            format: RecordingFormat::WebM,
            open_after: config::OpenAfter::Off,
        };
        let description =
            pipeline(7, 42, Path::new("/rec.webm"), None, audio, Encoders::WEBM).unwrap();
        assert!(description.contains(" pulsesrc provide-clock=false"));
        assert!(!description.contains("@DEFAULT_MONITOR@"));
    }

    #[test]
    fn mixes_system_audio_and_the_microphone_into_one_track() {
        let audio = config::Recording {
            system_audio: true,
            microphone: true,
            format: RecordingFormat::WebM,
            open_after: config::OpenAfter::Off,
        };
        let description =
            pipeline(7, 42, Path::new("/rec.webm"), None, audio, Encoders::WEBM).unwrap();
        assert_eq!(description.matches("pulsesrc").count(), 2);
        assert_eq!(description.matches("! mix.").count(), 2);
        assert_eq!(description.matches("opusenc").count(), 1);
        assert!(description.contains("audiomixer name=mix start-time-selection=first"));
    }

    #[test]
    fn caps_the_recording_rate_and_width_before_the_encoder() {
        let description =
            pipeline(7, 42, Path::new("/rec.webm"), None, SILENT, Encoders::WEBM).unwrap();
        let system_memory = description
            .find("! video/x-raw,pixel-aspect-ratio=1/1 ")
            .unwrap();
        let rate = description
            .find("videorate drop-only=true max-rate=30")
            .unwrap();
        let scale = description
            .find("videoscale name=limit ! video/x-raw,width=[1,2560]")
            .unwrap();
        let queue = description.find("queue leaky=downstream").unwrap();
        let encoder = description.find("vp8enc").unwrap();
        assert!(system_memory < rate && rate < scale && scale < queue && queue < encoder);
    }

    #[test]
    fn puts_a_pause_valve_on_the_video_after_the_rate_limit() {
        let description =
            pipeline(7, 42, Path::new("/rec.webm"), None, SILENT, Encoders::WEBM).unwrap();
        let rate = description.find("videorate").unwrap();
        let valve = description
            .find("valve name=pausevideo drop=false")
            .unwrap();
        let encoder = description.find("vp8enc").unwrap();
        assert!(rate < valve && valve < encoder);
        assert!(!description.contains("pauseaudio"));
    }

    #[test]
    fn puts_one_pause_valve_on_the_sound_before_its_encoder() {
        for (system_audio, microphone) in [(true, false), (false, true), (true, true)] {
            let audio = config::Recording {
                system_audio,
                microphone,
                format: RecordingFormat::WebM,
                open_after: config::OpenAfter::Off,
            };
            let description =
                pipeline(7, 42, Path::new("/rec.webm"), None, audio, Encoders::WEBM).unwrap();
            assert_eq!(description.matches("name=pauseaudio").count(), 1);
            let valve = description
                .find("valve name=pauseaudio drop=false")
                .unwrap();
            assert!(valve < description.find("opusenc").unwrap());
        }
    }

    fn record_unmarked_frames(width: u32, height: u32) -> Option<Result<(), RecordError>> {
        if !gst::ready_for_tests() {
            return None;
        }
        let folder = std::env::temp_dir().join(format!(
            "kiekje-record-{width}x{height}-{}",
            std::process::id()
        ));
        fs::create_dir_all(&folder).unwrap();
        let raw = folder.join("frame.raw");
        let bytes = usize::try_from(width * height * 4).unwrap();
        fs::write(&raw, vec![0; bytes]).unwrap();
        let description = pipeline(
            7,
            42,
            &folder.join("clip.webm"),
            None,
            SILENT,
            Encoders::WEBM,
        )
        .unwrap();
        let (_, stages) = description.split_once(" ! ").unwrap();
        let recorded = gst::Pipeline::start(&format!(
            "multifilesrc location=\"{}\" loop=true num-buffers=5 do-timestamp=true \
             caps=\"video/x-raw,format=BGRx,width={width},height={height},framerate=30/1\" \
             ! {stages}",
            raw.display()
        ))
        .and_then(|pipeline| pipeline.wait_end(Duration::from_secs(30)));
        fs::remove_dir_all(folder).unwrap();
        Some(recorded)
    }

    #[test]
    fn records_a_wide_monitor_that_reports_no_pixel_aspect_ratio() {
        for width in [2560, 2562, 3840] {
            if let Some(recorded) = record_unmarked_frames(width, 64) {
                assert!(recorded.is_ok(), "{width} wide: {recorded:?}");
            }
        }
    }

    fn area(left: u32, top: u32, width: u32, height: u32) -> Area {
        Area {
            left,
            top,
            width,
            height,
            frame: (3840, 2160),
            origin: (0, 0),
        }
    }

    #[test]
    fn crops_a_region_to_even_edges() {
        let edges = area(101, 51, 400, 301).edges().unwrap();
        assert_eq!(
            edges,
            Edges {
                left: 100,
                right: 3840 - 100 - 400,
                top: 50,
                bottom: 2160 - 50 - 302,
            }
        );
    }

    #[test]
    fn keeps_a_region_inside_its_frame() {
        let edges = area(3800, 2100, 500, 500).edges().unwrap();
        assert_eq!((edges.right, edges.bottom), (0, 0));
        assert_eq!(area(10, 10, 1, 1).edges(), None);
        assert_eq!(area(4000, 0, 100, 100).edges(), None);
    }

    #[test]
    fn crops_after_scaling_to_the_frame_and_before_the_encoder() {
        let area = area(100, 50, 400, 300);
        let description = pipeline(
            7,
            42,
            Path::new("/rec.webm"),
            area.edges().map(|edges| (area, edges)),
            SILENT,
            Encoders::WEBM,
        )
        .unwrap();
        let rate = description.find("videorate").unwrap();
        let frame = description
            .find("video/x-raw,width=3840,height=2160")
            .unwrap();
        let crop = description
            .find("videocrop left=100 right=3340 top=50 bottom=1810")
            .unwrap();
        let limit = description.find("width=[1,2560]").unwrap();
        assert!(rate < frame && frame < crop && crop < limit);
    }

    #[test]
    fn scales_a_poster_only_when_asked() {
        let video = Path::new("/v/clip.webm");
        let png = Path::new("/c/poster.png");
        assert!(
            !poster_pipeline(video, png, None)
                .unwrap()
                .contains("videoscale")
        );
        assert!(
            poster_pipeline(video, png, Some(640))
                .unwrap()
                .contains("videoscale ! video/x-raw,width=[1,640],pixel-aspect-ratio=1/1")
        );
    }

    #[test]
    fn lets_only_two_posters_decode_at_once() {
        let first = POSTERS.enter();
        let second = POSTERS.enter();
        let (sender, receiver) = mpsc::channel();
        let waiter = thread::spawn(move || {
            let _third = POSTERS.enter();
            sender.send(()).unwrap();
        });
        assert!(receiver.recv_timeout(Duration::from_millis(150)).is_err());
        drop(first);
        receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        waiter.join().unwrap();
        drop(second);
    }

    #[test]
    fn decodes_one_frame_for_a_poster() {
        let description =
            poster_pipeline(Path::new("/v/clip.webm"), Path::new("/c/poster.png"), None).unwrap();
        assert!(description.starts_with("filesrc location=\"/v/clip.webm\" ! decodebin"));
        assert!(description.contains("pngenc snapshot=true"));
        assert!(description.ends_with("filesink location=\"/c/poster.png\""));
    }

    #[test]
    fn refuses_a_file_gstreamer_would_misread() {
        assert!(matches!(
            pipeline(
                7,
                42,
                Path::new("/home/a\"b/rec.webm"),
                None,
                SILENT,
                Encoders::WEBM
            ),
            Err(RecordError::Unavailable(_))
        ));
    }

    fn installed(elements: &'static [&'static str]) -> impl Fn(&CStr) -> Result<bool, GstError> {
        move |element: &CStr| Ok(elements.contains(&element.to_str().unwrap()))
    }

    fn mp4(video: VideoEncoder, audio: AudioEncoder) -> Encoders {
        Encoders { video, audio }
    }

    #[test]
    fn records_webm_with_vp8_and_opus_whatever_else_is_installed() {
        let encoders = pick(
            RecordingFormat::WebM,
            installed(&["vah264enc", "fdkaacenc"]),
        )
        .unwrap();
        assert_eq!(encoders, Encoders::WEBM);
    }

    #[test]
    fn prefers_va_api_then_the_older_va_api_plugin_then_software_for_h264() {
        let all = &["openh264enc", "x264enc", "vaapih264enc", "vah264enc"];
        assert_eq!(
            pick(RecordingFormat::Mp4, installed(all)).unwrap().video,
            VideoEncoder::VaH264
        );
        assert_eq!(
            pick(
                RecordingFormat::Mp4,
                installed(&["openh264enc", "x264enc", "vaapih264enc"])
            )
            .unwrap()
            .video,
            VideoEncoder::VaapiH264
        );
        assert_eq!(
            pick(RecordingFormat::Mp4, installed(&["openh264enc", "x264enc"]))
                .unwrap()
                .video,
            VideoEncoder::X264
        );
        assert_eq!(
            pick(RecordingFormat::Mp4, installed(&["openh264enc"]))
                .unwrap()
                .video,
            VideoEncoder::OpenH264
        );
    }

    #[test]
    fn names_the_package_when_no_h264_encoder_is_installed() {
        let missing = pick(RecordingFormat::Mp4, installed(&["fdkaacenc", "vp8enc"])).unwrap_err();
        assert_eq!(
            missing,
            GstError::MissingElement {
                element: "x264enc".into(),
                package: gst::H264_PACKAGE,
            }
        );
        assert!(missing.to_string().contains("gst-plugins-ugly"));
    }

    #[test]
    fn muxes_aac_into_mp4_when_an_aac_encoder_exists_and_opus_otherwise() {
        assert_eq!(
            pick(
                RecordingFormat::Mp4,
                installed(&["x264enc", "avenc_aac", "fdkaacenc"])
            )
            .unwrap(),
            mp4(VideoEncoder::X264, AudioEncoder::FdkAac)
        );
        assert_eq!(
            pick(RecordingFormat::Mp4, installed(&["x264enc", "avenc_aac"])).unwrap(),
            mp4(VideoEncoder::X264, AudioEncoder::LibavAac)
        );
        assert_eq!(
            pick(RecordingFormat::Mp4, installed(&["x264enc"])).unwrap(),
            mp4(VideoEncoder::X264, AudioEncoder::Opus)
        );
    }

    #[test]
    fn passes_a_lookup_failure_on() {
        let failed = pick(RecordingFormat::Mp4, |_: &CStr| Err(GstError::NotInstalled));
        assert_eq!(failed, Err(GstError::NotInstalled));
    }

    #[test]
    fn writes_webm_with_vp8_and_the_webm_muxer() {
        let description =
            pipeline(7, 42, Path::new("/rec.webm"), None, SILENT, Encoders::WEBM).unwrap();
        assert!(description.contains("! vp8enc deadline=1"));
        assert!(description.contains("! webmmux name=mux ! filesink"));
        assert!(!description.contains("h264parse"));
        assert!(!description.contains("mp4mux"));
    }

    #[test]
    fn writes_fragmented_mp4_through_the_h264_parser() {
        for video in H264_ENCODERS {
            let description = pipeline(
                7,
                42,
                Path::new("/rec.mp4"),
                None,
                SILENT,
                mp4(video, AudioEncoder::Opus),
            )
            .unwrap();
            let queue = description.find("queue leaky=downstream").unwrap();
            let encoder = description.find(&format!("! {} ", video.name())).unwrap();
            let parse = description
                .find("! h264parse ! mp4mux name=mux fragment-duration=1000 ! filesink")
                .unwrap();
            assert!(
                queue < encoder && encoder < parse,
                "{video:?}: {description}"
            );
            assert!(!description.contains("vp8enc"));
            assert!(!description.contains("webmmux"));
            assert!(description.ends_with("filesink location=\"/rec.mp4\""));
        }
    }

    #[test]
    fn feeds_the_h264_encoders_a_format_they_encode_for_every_player() {
        let threads = 4;
        assert!(
            VideoEncoder::X264
                .stage(threads)
                .starts_with("video/x-raw,format=I420 ! x264enc ")
        );
        assert!(
            VideoEncoder::X264
                .stage(threads)
                .contains("tune=zerolatency")
        );
        assert!(VideoEncoder::X264.stage(threads).contains("threads=4"));
        assert!(
            VideoEncoder::OpenH264
                .stage(threads)
                .starts_with("video/x-raw,format=I420 ! openh264enc ")
        );
        assert!(
            VideoEncoder::VaH264
                .stage(threads)
                .starts_with("video/x-raw,format=NV12 ! vah264enc ")
        );
        assert!(
            VideoEncoder::VaapiH264
                .stage(threads)
                .starts_with("video/x-raw,format=NV12 ! vaapih264enc ")
        );
    }

    #[test]
    fn encodes_mp4_sound_with_the_picked_audio_encoder() {
        let audio = config::Recording {
            system_audio: true,
            microphone: true,
            format: RecordingFormat::Mp4,
            open_after: config::OpenAfter::Off,
        };
        for (encoder, other) in [
            (AudioEncoder::FdkAac, "opusenc"),
            (AudioEncoder::LibavAac, "opusenc"),
            (AudioEncoder::Opus, "aac"),
        ] {
            let description = pipeline(
                7,
                42,
                Path::new("/rec.mp4"),
                None,
                audio,
                mp4(VideoEncoder::X264, encoder),
            )
            .unwrap();
            assert_eq!(
                description
                    .matches(" bitrate=128000 ! queue ! mux.")
                    .count(),
                1
            );
            assert!(
                description.contains(&format!("{} bitrate=128000 ! queue ! mux.", encoder.name()))
            );
            assert!(!description.contains(other));
            assert_eq!(description.matches("! mix.").count(), 2);
        }
        let silent = pipeline(
            7,
            42,
            Path::new("/rec.mp4"),
            None,
            SILENT,
            mp4(VideoEncoder::X264, AudioEncoder::FdkAac),
        )
        .unwrap();
        assert!(!silent.contains("fdkaacenc"));
        assert!(!silent.contains("pulsesrc"));
    }

    #[test]
    fn describes_the_encoders_for_doctor() {
        assert_eq!(Encoders::WEBM.to_string(), "WebM, VP8 and Opus");
        assert_eq!(
            mp4(VideoEncoder::VaH264, AudioEncoder::FdkAac).to_string(),
            "MP4, H.264 with vah264enc and AAC with fdkaacenc"
        );
    }
}
