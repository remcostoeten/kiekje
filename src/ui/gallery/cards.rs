use std::path::Path;
use std::rc::{Rc, Weak};

use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use super::{Gallery, actions};
use crate::library::Capture;
use crate::storage::{self, ImageFormat};
use crate::ui::drag;

const CARD_WIDTH: i32 = 220;
const CARD_HEIGHT: i32 = 140;
const ROW_WIDTH: i32 = 72;
const ROW_HEIGHT: i32 = 48;

#[derive(Clone, Copy)]
enum Shape {
    Card,
    Row,
}

pub(super) fn grid(gallery: &Rc<Gallery>) -> gtk::GridView {
    let grid = gtk::GridView::builder()
        .model(&gallery.selection)
        .factory(&factory(gallery, Shape::Card))
        .max_columns(8)
        .min_columns(1)
        .single_click_activate(false)
        .build();
    grid.connect_activate(|grid, position| open_at(grid.model(), position));
    grid
}

pub(super) fn list(gallery: &Rc<Gallery>) -> gtk::ListView {
    let list = gtk::ListView::builder()
        .model(&gallery.selection)
        .factory(&factory(gallery, Shape::Row))
        .single_click_activate(false)
        .build();
    list.connect_activate(|list, position| open_at(list.model(), position));
    list
}

fn factory(gallery: &Rc<Gallery>, shape: Shape) -> gtk::SignalListItemFactory {
    let factory = gtk::SignalListItemFactory::new();
    let menus = Rc::downgrade(gallery);
    factory.connect_setup(move |_, object| {
        let Some(item) = object.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let widget = item_widget(shape);
        let click = gtk::GestureClick::builder()
            .button(gdk::BUTTON_SECONDARY)
            .build();
        let target = item.downgrade();
        let opening = menus.clone();
        click.connect_pressed(move |click, _, x, y| {
            let (Some(item), Some(gallery), Some(widget)) =
                (target.upgrade(), opening.upgrade(), click.widget())
            else {
                return;
            };
            gallery.selection.set_selected(item.position());
            let menus = gallery.menus.borrow();
            let menu = menus
                .iter()
                .find(|menu| menu.parent().is_some_and(|view| widget.is_ancestor(&view)));
            if let Some(menu) = menu {
                actions::show_at(menu, &widget, x, y);
            }
        });
        widget.add_controller(click);
        widget.add_controller(drag_source(item, &menus));
        item.set_child(Some(&widget));
    });
    let binding = Rc::downgrade(gallery);
    factory.connect_bind(move |_, object| {
        let (Some(item), Some(gallery)) =
            (object.downcast_ref::<gtk::ListItem>(), binding.upgrade())
        else {
            return;
        };
        let (
            Some(path),
            Some(Parts {
                picture,
                name,
                meta,
                badge,
            }),
        ) = (bound_path(item), parts(item))
        else {
            return;
        };
        let details = gallery.details.borrow();
        let capture = details.get(path.as_str());
        name.set_label(
            &capture
                .and_then(|capture| capture.path.file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        name.set_tooltip_text(Some(&name.label()));
        meta.set_label(
            &capture
                .map(|capture| meta_text(capture))
                .unwrap_or_default(),
        );
        match capture.and_then(|capture| badge_text(capture)) {
            Some((label, tooltip)) => {
                badge.set_label(label);
                badge.set_tooltip_text(Some(tooltip));
                badge.set_visible(true);
            }
            None => badge.set_visible(false),
        }
        let accessible_name = match capture.and_then(|capture| badge_text(capture)) {
            Some((badge, _)) => format!("{}, {badge}", name.label()),
            None => name.label().to_string(),
        };
        item.set_accessible_label(&accessible_name);
        drop(details);
        gallery.thumbnail(item, &picture, path);
    });
    factory
}

fn drag_source(item: &gtk::ListItem, gallery: &Weak<Gallery>) -> gtk::DragSource {
    let source = gtk::DragSource::builder()
        .actions(gdk::DragAction::COPY)
        .build();
    let (target, captures) = (item.downgrade(), gallery.clone());
    source.connect_prepare(move |_, _, _| {
        let path = bound_path(&target.upgrade()?)?;
        let gallery = captures.upgrade()?;
        let offer = drag::capture_offer(gallery.details.borrow().get(path.as_str())?)?;
        drag::content(&offer, None)
    });
    let (target, thumbnails) = (item.downgrade(), gallery.clone());
    source.connect_drag_begin(move |source, _| {
        let texture = target
            .upgrade()
            .and_then(|item| bound_path(&item))
            .zip(thumbnails.upgrade())
            .and_then(|(path, gallery)| gallery.textures.borrow_mut().get(&path));
        match texture {
            Some(texture) => drag::set_icon(source, &texture),
            None => source.set_icon(gdk::Paintable::NONE, 0, 0),
        }
    });
    source
}

fn open_at(model: Option<gtk::SelectionModel>, position: u32) {
    let Some(path) = model
        .and_then(|model| model.item(position))
        .and_downcast::<gtk::StringObject>()
        .map(|object| object.string())
    else {
        return;
    };
    let uri = gio::File::for_path(path.as_str()).uri();
    glib::spawn_future_local(async move {
        if let Err(error) =
            gio::AppInfo::launch_default_for_uri_future(&uri, gio::AppLaunchContext::NONE).await
        {
            error!("could not open {uri}: {error}");
        }
    });
}

fn item_widget(shape: Shape) -> gtk::Box {
    let (orientation, width, height, class) = match shape {
        Shape::Card => (gtk::Orientation::Vertical, CARD_WIDTH, CARD_HEIGHT, "card"),
        Shape::Row => (gtk::Orientation::Horizontal, ROW_WIDTH, ROW_HEIGHT, "row"),
    };
    let widget = gtk::Box::builder()
        .orientation(orientation)
        .spacing(8)
        .css_classes([class])
        .build();
    let fit = match shape {
        Shape::Card => gtk::ContentFit::Contain,
        Shape::Row => gtk::ContentFit::Cover,
    };
    widget.append(
        &gtk::Picture::builder()
            .content_fit(fit)
            .width_request(width)
            .height_request(height)
            .css_classes(["skeleton"])
            .build(),
    );
    let text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .valign(gtk::Align::Center)
        .build();
    text.append(
        &gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .max_width_chars(1)
            .hexpand(true)
            .build(),
    );
    text.append(
        &gtk::Label::builder()
            .xalign(0.0)
            .css_classes(["shortcut"])
            .build(),
    );
    text.append(
        &gtk::Label::builder()
            .halign(gtk::Align::Start)
            .visible(false)
            .css_classes(["badge"])
            .build(),
    );
    widget.append(&text);
    widget
}

struct Parts {
    picture: gtk::Picture,
    name: gtk::Label,
    meta: gtk::Label,
    badge: gtk::Label,
}

fn parts(item: &gtk::ListItem) -> Option<Parts> {
    let picture = item.child()?.first_child()?;
    let name = picture.next_sibling()?.first_child()?;
    let meta = name.next_sibling()?;
    let badge = meta.next_sibling()?;
    Some(Parts {
        picture: picture.downcast().ok()?,
        name: name.downcast().ok()?,
        meta: meta.downcast().ok()?,
        badge: badge.downcast().ok()?,
    })
}

pub(super) fn bound_path(item: &gtk::ListItem) -> Option<String> {
    item.item()
        .and_downcast::<gtk::StringObject>()
        .map(|object| object.string().into())
}

pub(super) fn show_texture(picture: &gtk::Picture, texture: &gdk::Texture) {
    picture.remove_css_class("skeleton");
    picture.set_paintable(Some(texture));
}

pub(super) fn loading_state() -> gtk::Box {
    let grid = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .max_children_per_line(8)
        .can_focus(false)
        .valign(gtk::Align::Start)
        .build();
    for _ in 0..8 {
        grid.append(
            &gtk::Box::builder()
                .width_request(CARD_WIDTH)
                .height_request(CARD_HEIGHT)
                .css_classes(["skeleton"])
                .build(),
        );
    }
    let state = gtk::Box::new(gtk::Orientation::Vertical, 0);
    state.append(&grid);
    state
}

pub(super) fn empty_state(text: &str) -> gtk::Box {
    let state = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .valign(gtk::Align::Start)
        .build();
    state.append(
        &gtk::Label::builder()
            .label(text)
            .wrap(true)
            .css_classes(["empty-recent"])
            .build(),
    );
    state
}

fn meta_text(capture: &Capture) -> String {
    if capture.missing {
        let folder = capture
            .path
            .parent()
            .map(storage::tilde)
            .unwrap_or_default();
        return format!("Missing from {folder}");
    }
    let date = glib::DateTime::from_unix_local(capture.created_us / 1_000_000)
        .and_then(|date| date.format("%Y-%m-%d %H:%M"))
        .map(String::from)
        .unwrap_or_default();
    let size = size_text(capture.bytes);
    if capture.width == 0 || capture.height == 0 {
        let kind = kind_text(&capture.path).unwrap_or_default();
        return format!("{kind} {size}  {date}");
    }
    match kind_text(&capture.path) {
        Some(kind) => format!(
            "{} × {}  {kind} {size}  {date}",
            capture.width, capture.height
        ),
        None => format!("{} × {}  {size}  {date}", capture.width, capture.height),
    }
}

fn badge_text(capture: &Capture) -> Option<(&'static str, &'static str)> {
    if capture.unsaved && !capture.missing {
        return Some((
            "Unsaved",
            "Kept in the cache and deleted after a few days. Keep moves it to the capture folder.",
        ));
    }
    if capture.is_gif() {
        return Some(("GIF", "A looping GIF exported from a recording."));
    }
    if capture.is_video() {
        return Some((
            "Video",
            "A screen recording. Export as GIF (Ctrl+G) makes a looping GIF of it.",
        ));
    }
    None
}

fn kind_text(path: &Path) -> Option<String> {
    match ImageFormat::from_path(path) {
        Some(format) => Some(format.label().to_owned()),
        None => path
            .extension()
            .map(|extension| extension.to_string_lossy().to_uppercase()),
    }
}

fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if value < 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_sizes_in_decimal_units() {
        assert_eq!(size_text(0), "0 B");
        assert_eq!(size_text(999), "999 B");
        assert_eq!(size_text(1_000), "1.0 KB");
        assert_eq!(size_text(245_300), "245 KB");
        assert_eq!(size_text(3_450_000), "3.5 MB");
        assert_eq!(size_text(12_000_000_000_000), "12000 GB");
    }

    #[test]
    fn badges_unsaved_captures_gifs_and_recordings() {
        let capture = |path: &str, unsaved: bool| Capture {
            id: 1,
            path: path.into(),
            mode: crate::capture::CaptureMode::Fullscreen,
            width: 1,
            height: 1,
            bytes: 1,
            created_us: 0,
            missing: false,
            unsaved,
            annotated: false,
        };
        let label = |path: &str, unsaved: bool| badge_text(&capture(path, unsaved)).map(|b| b.0);
        assert_eq!(label("/p/shot.png", false), None);
        assert_eq!(label("/p/shot.png", true), Some("Unsaved"));
        assert_eq!(label("/v/clip.gif", false), Some("GIF"));
        assert_eq!(label("/v/clip.webm", false), Some("Video"));
    }

    #[test]
    fn names_the_file_type_from_the_extension() {
        assert_eq!(kind_text(Path::new("/a/shot.png")).as_deref(), Some("PNG"));
        assert_eq!(
            kind_text(Path::new("/a/shot.jpeg")).as_deref(),
            Some("JPEG")
        );
        assert_eq!(
            kind_text(Path::new("/a/shot.webp")).as_deref(),
            Some("WEBP")
        );
        assert_eq!(kind_text(Path::new("/a/shot")), None);
    }
}
