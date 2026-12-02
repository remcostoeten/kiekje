use std::collections::HashSet;
use std::rc::Rc;

use gtk::glib;

use super::Session;
use super::notice::notify;
use crate::library;
use crate::notify::Notice;
use crate::storage::last_miss::MissReason;

#[derive(Default)]
pub(super) struct Announced(HashSet<MissReason>);

fn notice(announced: &mut Announced, enabled: bool, reason: MissReason) -> Option<Notice> {
    (enabled && announced.0.insert(reason)).then_some(Notice::GalleryMissed { reason })
}

pub(super) fn report_misses(session: &Rc<Session>) {
    let session = Rc::downgrade(session);
    let misses = library::watch_misses();
    glib::spawn_future_local(async move {
        while let Ok(reason) = misses.recv().await {
            let Some(session) = session.upgrade() else {
                return;
            };
            let enabled = session.notifications.get().enabled;
            let notice = notice(&mut session.missed.borrow_mut(), enabled, reason);
            if let Some(notice) = notice {
                notify(&session, notice);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn announces_each_reason_once() {
        let mut announced = Announced::default();
        assert_eq!(
            notice(&mut announced, true, MissReason::Newer),
            Some(Notice::GalleryMissed {
                reason: MissReason::Newer
            })
        );
        assert_eq!(notice(&mut announced, true, MissReason::Newer), None);
        assert!(notice(&mut announced, true, MissReason::WriteFailed).is_some());
        assert!(notice(&mut announced, true, MissReason::Unavailable).is_some());
        assert_eq!(notice(&mut announced, true, MissReason::WriteFailed), None);
    }

    #[test]
    fn tells_later_when_notifications_were_off_at_first() {
        let mut announced = Announced::default();
        assert_eq!(notice(&mut announced, false, MissReason::Newer), None);
        assert!(notice(&mut announced, true, MissReason::Newer).is_some());
    }
}
