use std::collections::HashSet;
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use super::Session;
use super::notice::notify;
use crate::capture::{BackendChoice, BackendKind, SkipKind, Skipped, unexpected};
use crate::notify::Notice;
use crate::storage::last_fallback;

#[derive(Default)]
pub(super) struct Announced(HashSet<(BackendKind, SkipKind)>);

impl Announced {
    fn claim(&mut self, failed: Vec<Skipped>) -> Vec<Skipped> {
        failed
            .into_iter()
            .filter(|failed| self.0.insert((failed.backend, failed.kind)))
            .collect()
    }
}

pub(super) struct Route {
    pub choice: BackendChoice,
    pub used: BackendKind,
    pub skipped: Vec<Skipped>,
}

pub(super) fn log(route: &Route) {
    if route.skipped.is_empty() {
        return;
    }
    let reasons = route
        .skipped
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ");
    if unexpected(route.choice, &route.skipped).is_empty() {
        info!("skipped earlier backends: {reasons}");
    } else {
        warn!("skipped earlier backends: {reasons}");
    }
}

pub(super) fn announce(session: &Rc<Session>, route: &Route) {
    let enabled = session.notifications.get().enabled;
    let notices = notices(&mut session.announced.borrow_mut(), enabled, route);
    for notice in notices {
        notify(session, notice);
    }
}

fn notices(announced: &mut Announced, enabled: bool, route: &Route) -> Vec<Notice> {
    if !enabled {
        return Vec::new();
    }
    announced
        .claim(unexpected(route.choice, &route.skipped))
        .into_iter()
        .map(|failed| Notice::CaptureFellBack {
            failed,
            used: route.used,
        })
        .collect()
}

static SETTLED_US: Mutex<i64> = Mutex::new(i64::MIN);

fn newer(settled_us: &mut i64, captured_us: i64) -> bool {
    let newer = captured_us > *settled_us;
    *settled_us = captured_us.max(*settled_us);
    newer
}

pub(super) fn record(route: &Route, captured_us: i64) {
    let mut settled_us = SETTLED_US.lock().unwrap_or_else(PoisonError::into_inner);
    if !newer(&mut settled_us, captured_us) {
        return;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok())
        .unwrap_or_default();
    if let Err(error) = last_fallback::settle(
        &last_fallback::path(),
        route.choice,
        route.used,
        &route.skipped,
        now,
    ) {
        warn!("{error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::CaptureError;

    fn failure(backend: BackendKind, error: &CaptureError) -> Skipped {
        Skipped::new(backend, error).unwrap()
    }

    #[test]
    fn announces_a_backend_and_failure_kind_once() {
        let mut announced = Announced::default();
        let refused = failure(BackendKind::Kwin, &CaptureError::Unauthorized);
        assert_eq!(
            announced.claim(vec![refused.clone()]),
            std::slice::from_ref(&refused)
        );
        assert!(announced.claim(vec![refused]).is_empty());
    }

    #[test]
    fn announces_the_same_kind_once_when_only_the_wording_differs() {
        let mut announced = Announced::default();
        let first = failure(BackendKind::Kwin, &CaptureError::UnsupportedFormat(16));
        let second = failure(BackendKind::Kwin, &CaptureError::UnsupportedFormat(30));
        assert_eq!(announced.claim(vec![first]).len(), 1);
        assert!(announced.claim(vec![second]).is_empty());
    }

    fn refused_route() -> Route {
        Route {
            choice: BackendChoice::Auto,
            used: BackendKind::Portal,
            skipped: vec![failure(BackendKind::Kwin, &CaptureError::Unauthorized)],
        }
    }

    #[test]
    fn sends_a_notice_for_a_fresh_fallback_and_none_for_a_repeat() {
        let mut announced = Announced::default();
        let route = refused_route();
        assert_eq!(
            notices(&mut announced, true, &route),
            [Notice::CaptureFellBack {
                failed: failure(BackendKind::Kwin, &CaptureError::Unauthorized),
                used: BackendKind::Portal,
            }]
        );
        assert!(notices(&mut announced, true, &route).is_empty());
    }

    #[test]
    fn tells_later_when_notifications_were_off_at_first() {
        let mut announced = Announced::default();
        let route = refused_route();
        assert!(notices(&mut announced, false, &route).is_empty());
        assert_eq!(notices(&mut announced, true, &route).len(), 1);
    }

    #[test]
    fn ignores_a_capture_older_than_the_settled_one() {
        let mut settled_us = i64::MIN;
        assert!(newer(&mut settled_us, 10));
        assert!(!newer(&mut settled_us, 5));
        assert!(newer(&mut settled_us, 11));
    }

    #[test]
    fn announces_another_kind_or_another_backend_separately() {
        let mut announced = Announced::default();
        let wayland = CaptureError::Wayland("broken pipe".into());
        let format = CaptureError::UnsupportedFormat(16);
        for failed in [
            failure(BackendKind::ExtImageCopy, &wayland),
            failure(BackendKind::ExtImageCopy, &format),
            failure(BackendKind::WlrScreencopy, &wayland),
        ] {
            assert_eq!(announced.claim(vec![failed]).len(), 1);
        }
    }
}
