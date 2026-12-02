use std::ffi::CStr;
use std::time::Duration;

use super::RecordError;
use super::gst::{Pipeline, Valve};

pub const VIDEO_VALVE: &str = "pausevideo";
pub const AUDIO_VALVE: &str = "pauseaudio";
const VIDEO_VALVE_NAME: &CStr = c"pausevideo";
const AUDIO_VALVE_NAME: &CStr = c"pauseaudio";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Span {
    paused_at: Option<Duration>,
    skipped: Duration,
}

impl Span {
    fn pause(&mut self, now: Duration) -> bool {
        if self.paused_at.is_some() {
            return false;
        }
        self.paused_at = Some(now);
        true
    }

    fn resume(&mut self, now: Duration) -> Option<Duration> {
        let paused_at = self.paused_at.take()?;
        self.skipped += now.saturating_sub(paused_at);
        Some(self.skipped)
    }
}

/// Pauses a running recording by closing the valves in front of its encoders and, on resume,
/// moving later buffers back by the time spent paused.
///
/// Video and audio move by the same amount, so they stay in sync and the paused span is absent
/// from the file.
pub struct Pauser {
    valves: Vec<Valve>,
    span: Span,
}

impl Pauser {
    /// Finds the video valve, and the audio valve when the recording has sound.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let pauser = Pauser::new(&pipeline, true)?;
    /// ```
    pub fn new(pipeline: &Pipeline, audio: bool) -> Result<Self, RecordError> {
        let mut valves = vec![pipeline.valve(VIDEO_VALVE_NAME)?];
        if audio {
            valves.push(pipeline.valve(AUDIO_VALVE_NAME)?);
        }
        Ok(Self {
            valves,
            span: Span::default(),
        })
    }

    /// Stops writing frames and sound; returns `false` when the recording was already paused.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// if pauser.pause(&pipeline)? { println!("paused"); }
    /// ```
    pub fn pause(&mut self, pipeline: &Pipeline) -> Result<bool, RecordError> {
        if self.span.paused_at.is_some() {
            return Ok(false);
        }
        self.set_open(false);
        let Some(now) = pipeline.running_time() else {
            self.set_open(true);
            return Err(RecordError::Pipeline(
                "the recording has no clock to pause against".into(),
            ));
        };
        Ok(self.span.pause(now))
    }

    /// Writes frames and sound again, straight after the last ones before the pause; returns
    /// `false` when the recording was not paused.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// if pauser.resume(&pipeline) { println!("recording again"); }
    /// ```
    pub fn resume(&mut self, pipeline: &Pipeline) -> bool {
        let now = pipeline
            .running_time()
            .or(self.span.paused_at)
            .unwrap_or_default();
        let Some(skipped) = self.span.resume(now) else {
            return false;
        };
        for valve in &self.valves {
            valve.shift(skipped);
        }
        self.set_open(true);
        true
    }

    /// Readies a paused recording to finish: the valves stay closed where they let the end of
    /// the stream through, and open otherwise so the file can be closed.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// pauser.before_finish(&pipeline);
    /// pipeline.finish(wait)?;
    /// ```
    pub fn before_finish(&mut self, pipeline: &Pipeline) {
        if self.span.paused_at.is_some() && !self.valves.iter().all(Valve::passes_end) {
            self.resume(pipeline);
        }
    }

    fn set_open(&self, open: bool) {
        for valve in &self.valves {
            valve.set_open(open);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(value: u64) -> Duration {
        Duration::from_secs(value)
    }

    #[test]
    fn moves_later_buffers_back_by_the_paused_time() {
        let mut span = Span::default();
        assert!(span.pause(seconds(10)));
        assert_eq!(span.resume(seconds(14)), Some(seconds(4)));
    }

    #[test]
    fn adds_every_pause_to_the_shift() {
        let mut span = Span::default();
        span.pause(seconds(10));
        span.resume(seconds(14));
        span.pause(seconds(20));
        assert_eq!(span.resume(seconds(23)), Some(seconds(7)));
    }

    #[test]
    fn ignores_a_second_pause_and_a_resume_without_a_pause() {
        let mut span = Span::default();
        assert_eq!(span.resume(seconds(5)), None);
        assert!(span.pause(seconds(10)));
        assert!(!span.pause(seconds(12)));
        assert_eq!(span.resume(seconds(15)), Some(seconds(5)));
        assert_eq!(span.resume(seconds(16)), None);
    }

    #[test]
    fn never_moves_buffers_forward_when_the_clock_reads_earlier() {
        let mut span = Span::default();
        span.pause(seconds(10));
        assert_eq!(span.resume(seconds(9)), Some(Duration::ZERO));
    }

    #[test]
    fn names_the_valves_the_same_in_both_forms() {
        assert_eq!(VIDEO_VALVE_NAME.to_str(), Ok(VIDEO_VALVE));
        assert_eq!(AUDIO_VALVE_NAME.to_str(), Ok(AUDIO_VALVE));
    }
}
