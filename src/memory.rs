use std::cell::Cell;
use std::time::Duration;

use gtk::{gio, glib};

const IDLE_WAIT: Duration = Duration::from_secs(2);

thread_local! {
    static QUEUED: Cell<bool> = const { Cell::new(false) };
}

// glibc raises the mmap threshold after a large free, so later frame buffers land in the heap and stay resident.
#[cfg(target_env = "gnu")]
pub fn pin_mmap_threshold() {
    const THRESHOLD: libc::c_int = 128 * 1024;
    if unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, THRESHOLD) } == 0 {
        error!("could not pin the mmap threshold");
    }
}

#[cfg(not(target_env = "gnu"))]
pub fn pin_mmap_threshold() {}

/// Hands freed heap memory back to the system on a worker thread once `busy` turns false.
///
/// The overlay and the editor free many small blocks that glibc otherwise keeps, which adds up
/// in a daemon that runs all day.
///
/// # Examples
///
/// ```ignore
/// memory::trim_when_idle(move || session.busy.get());
/// ```
pub fn trim_when_idle(busy: impl Fn() -> bool + 'static) {
    if QUEUED.replace(true) {
        return;
    }
    glib::timeout_add_local(IDLE_WAIT, move || {
        if busy() {
            return glib::ControlFlow::Continue;
        }
        QUEUED.set(false);
        drop(gio::spawn_blocking(trim));
        glib::ControlFlow::Break
    });
}

#[cfg(target_env = "gnu")]
fn trim() {
    // SAFETY: `malloc_trim` takes no pointers and locks each arena itself.
    unsafe { libc::malloc_trim(0) };
}

#[cfg(not(target_env = "gnu"))]
fn trim() {}
