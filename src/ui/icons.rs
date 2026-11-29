use std::cell::RefCell;
use std::collections::BTreeSet;

use gtk::prelude::*;
use gtk::{gdk, gio};

use super::RESOURCE_PREFIX;

const SIZES: [i32; 6] = [12, 13, 14, 16, 18, 24];

thread_local! {
    static PINNED: RefCell<Pinned> = RefCell::new(Pinned::default());
}

#[derive(Default)]
struct Pinned {
    scales: BTreeSet<i32>,
    icons: Vec<gtk::IconPaintable>,
}

/// Holds a reference to every bundled icon at the sizes and scales the UI draws it.
///
/// GTK removes an icon from its cache only when the icon is finalized. When a preload thread
/// drops the last reference while the main thread looks the same icon up, the lookup revives a
/// dying object and the process crashes. Icons held here never reach a refcount of zero. New
/// monitor scales are pinned as monitors appear.
///
/// # Examples
///
/// ```ignore
/// ui::icons::pin(&display);
/// ```
pub fn pin(display: &gdk::Display) {
    pin_scales(display);
    let watched = display.clone();
    display
        .monitors()
        .connect_items_changed(move |_, _, _, _| pin_scales(&watched));
}

fn pin_scales(display: &gdk::Display) {
    let monitors = display.monitors();
    let scales: BTreeSet<i32> = std::iter::once(1)
        .chain(
            (0..monitors.n_items())
                .filter_map(|index| monitors.item(index).and_downcast::<gdk::Monitor>())
                .map(|monitor| monitor.scale_factor().max(1)),
        )
        .collect();
    let fresh: Vec<i32> = PINNED.with(|pinned| {
        let mut pinned = pinned.borrow_mut();
        let fresh = scales.difference(&pinned.scales).copied().collect();
        pinned.scales.extend(scales.iter().copied());
        fresh
    });
    if fresh.is_empty() {
        return;
    }
    let names = bundled_names();
    let theme = gtk::IconTheme::for_display(display);
    let direction = gtk::Widget::default_direction();
    let mut icons = Vec::with_capacity(names.len() * fresh.len() * SIZES.len() * 2);
    for name in &names {
        let icon = gio::ThemedIcon::new(name);
        for &scale in &fresh {
            for size in SIZES {
                for flags in [gtk::IconLookupFlags::empty(), gtk::IconLookupFlags::PRELOAD] {
                    icons.push(theme.lookup_by_gicon(&icon, size, scale, direction, flags));
                }
            }
        }
    }
    debug!("pinned {} icon lookups for scales {fresh:?}", icons.len());
    PINNED.with(|pinned| pinned.borrow_mut().icons.extend(icons));
}

fn bundled_names() -> Vec<String> {
    let folder = format!("{RESOURCE_PREFIX}/icons/scalable/actions/");
    match gio::resources_enumerate_children(&folder, gio::ResourceLookupFlags::NONE) {
        Ok(files) => files
            .iter()
            .filter_map(|file| file.strip_suffix(".svg").map(str::to_owned))
            .collect(),
        Err(error) => {
            warn!("could not list the bundled icons: {error}");
            Vec::new()
        }
    }
}
