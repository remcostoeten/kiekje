use std::collections::HashSet;
use std::rc::Rc;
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
    if !session.notifications.get().enabled {
        return;
    }
    let failed = unexpected(route.choice, &route.skipped);
    let fresh = session.announced.borrow_mut().claim(failed);
    for failed in fresh {
        notify(
            session,
            Notice::CaptureFellBack {
                failed,
                used: route.used,
            },
        );
    }
}

pub(super) fn record(route: &Route) {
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
