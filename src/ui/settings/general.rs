use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk::prelude::*;
use gtk::{gio, glib};

use super::capture::{self, Capture};
use super::{Model, Pages};
use crate::capture::Availability;
use crate::capture::CaptureMode;
use crate::config::{self, Config, Corner, Folder, Theme};
use crate::dock;
use crate::storage::{
    self, ImageFormat, Naming, Quality, Template, autostart, template::DEFAULT_TEMPLATE,
};
use crate::ui::set_theme;
use crate::ui::widgets::{group, note, problem, row, switch};
use crate::upload::{self, Expiry, custom::TokenPlace};

pub(super) type Change = Box<dyn FnOnce(&mut Config) + Send>;
pub(super) type Changes = async_channel::Sender<(Page, Change)>;

const PREVIEW_WIDTH: u32 = 1920;
const PREVIEW_HEIGHT: u32 = 1080;
const ENTRY_WIDTH: i32 = 280;
const MAX_KEEP_DAYS: u32 = 365;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page {
    Capture,
    Saving,
    General,
}

pub(super) struct General {
    quiet: Cell<bool>,
    save_to_disk: gtk::Switch,
    keep_days: gtk::SpinButton,
    folder: gtk::Label,
    default_folder: gtk::Button,
    filename: gtk::Entry,
    default_filename: gtk::Button,
    preview: gtk::Label,
    saved_filename: RefCell<String>,
    format: gtk::DropDown,
    quality: gtk::SpinButton,
    quality_row: gtk::ListBoxRow,
    enabled: gtk::Switch,
    sound: gtk::Switch,
    capture: Rc<Capture>,
    autostart: gtk::Switch,
    light_theme: gtk::Switch,
    dock: gtk::Switch,
    dock_corner: gtk::DropDown,
    dock_corner_row: gtk::ListBoxRow,
    updates: gtk::Switch,
    upload: gtk::Switch,
    provider: gtk::DropDown,
    providers: gtk::StringList,
    provider_names: RefCell<Vec<String>>,
    provider_row: gtk::ListBoxRow,
    expiry: gtk::DropDown,
    expiry_row: gtk::ListBoxRow,
    token: gtk::PasswordEntry,
    token_row: gtk::ListBoxRow,
    sharing_note: gtk::Label,
    upload_captures: gtk::Switch,
    upload_captures_row: gtk::ListBoxRow,
    upload_recordings: gtk::Switch,
    upload_recordings_row: gtk::ListBoxRow,
    saving_problem: gtk::Label,
    general_problem: gtk::Label,
}

pub(super) fn append(pages: &Pages, model: &Model) -> Weak<General> {
    let storage = &model.storage;
    let saving_settings = model.saving;
    let notifications = model.notifications;
    let preferences = model.general;
    let (changes, receiver) = async_channel::unbounded::<(Page, Change)>();
    let capture = capture::append(&pages.capture, model, &changes);

    let saving = group(&pages.saving, "Location");
    let save_to_disk = switch(saving_settings.enabled);
    saving.add(row(
        "Save captures to the folder",
        Some("Off: captures are copied and listed in the gallery as Unsaved until you keep them."),
        Some(&save_to_disk),
    ));
    let folder = gtk::Label::builder()
        .label(storage::tilde(&storage.captures_dir()))
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::Middle)
        .css_classes(["value"])
        .build();
    let choose = gtk::Button::with_label("Choose");
    let default_folder = ghost("Default", storage.folder.is_some());
    let folder_controls = controls(&[
        folder.upcast_ref(),
        choose.upcast_ref(),
        default_folder.upcast_ref(),
    ]);
    saving.add(row(
        "Folder",
        Some("Captures are saved here and listed in the gallery."),
        Some(&folder_controls),
    ));

    let filename = gtk::Entry::builder()
        .text(storage.filename.to_string())
        .width_request(ENTRY_WIDTH)
        .build();
    filename.update_property(&[gtk::accessible::Property::Label("File name template")]);
    let default_filename = ghost("Default", storage.filename.to_string() != DEFAULT_TEMPLATE);
    let filename_controls = controls(&[filename.upcast_ref(), default_filename.upcast_ref()]);
    saving.add(row("File name", None, Some(&filename_controls)));
    let preview = note("");
    saving.footer(&preview);
    saving.footer(&note(
        "Tokens: {mode} {date} {time} {year} {month} {day} {hour} {minute} {second} {width} {height}",
    ));

    let unsaved = group(&pages.saving, "Unsaved captures");
    let keep_days = gtk::SpinButton::with_range(0.0, f64::from(MAX_KEEP_DAYS), 1.0);
    keep_days.set_value(f64::from(saving_settings.keep_unsaved_days));
    keep_days.update_property(&[gtk::accessible::Property::Label(
        "Days to keep unsaved captures",
    )]);
    unsaved.add(row(
        "Days to keep unsaved captures",
        Some("Older ones are deleted when Kiekje starts. 0 deletes them at the next start."),
        Some(&keep_days),
    ));
    unsaved.footer(&note(
        "Unsaved captures live in ~/.cache/kiekje/unsaved. Keep in the gallery moves one to the folder.",
    ));

    let kind = group(&pages.saving, "Format");
    let labels: Vec<&str> = ImageFormat::ALL
        .iter()
        .map(|format| format.label())
        .collect();
    let format = gtk::DropDown::from_strings(&labels);
    format.set_selected(format_index(storage.format));
    format.update_property(&[gtk::accessible::Property::Label("Image format")]);
    kind.add(row(
        "Image format",
        Some("PNG keeps every pixel. JPEG files are smaller but blur sharp text a little."),
        Some(&format),
    ));
    let quality =
        gtk::SpinButton::with_range(f64::from(Quality::MIN), f64::from(Quality::MAX), 1.0);
    quality.set_value(f64::from(storage.quality.get()));
    quality.update_property(&[gtk::accessible::Property::Label("JPEG quality")]);
    let quality_row = kind.add(row(
        "JPEG quality",
        Some("Higher keeps more detail and makes larger files."),
        Some(&quality),
    ));
    quality_row.set_sensitive(storage.format == ImageFormat::Jpeg);
    kind.footer(&note(
        "Copying always puts a PNG on the clipboard. Save as follows the extension you type.",
    ));
    let saving_problem = problem();
    kind.footer(&saving_problem);

    let appearance = group(&pages.general, "Appearance");
    let light_theme = switch(preferences.theme == Theme::Light);
    appearance.add(row(
        "Light theme",
        Some("Switches every Kiekje window between the dark and the light look."),
        Some(&light_theme),
    ));

    let edge = group(&pages.general, "Edge dock");
    let dock_support = dock::availability();
    let dock = switch(model.dock.enabled && dock_support.is_available());
    let dock_row = edge.add(row(
        "Show the edge dock",
        Some("Push the pointer into a screen corner to slide out the capture and record buttons."),
        Some(&dock),
    ));
    let corners: Vec<&str> = Corner::ALL.iter().map(|corner| corner.label()).collect();
    let dock_corner = gtk::DropDown::from_strings(&corners);
    dock_corner.set_selected(corner_index(model.dock.corner));
    dock_corner.update_property(&[gtk::accessible::Property::Label("Dock corner")]);
    let dock_corner_row = edge.add(row(
        "Corner",
        Some("The dock sits flush in this corner of each screen, except on edges shared with another screen."),
        Some(&dock_corner),
    ));
    dock_corner_row.set_sensitive(model.dock.enabled && dock_support.is_available());
    if let Availability::Unavailable(reason) = dock_support {
        dock_row.set_sensitive(false);
        edge.footer(&note(reason));
    }

    let alerts = group(&pages.general, "Notifications");
    let enabled = switch(notifications.enabled);
    alerts.add(row(
        "Notify after each capture",
        Some("Shows the result with actions to open or copy it."),
        Some(&enabled),
    ));
    let sound = switch(notifications.sound);
    alerts.add(row(
        "Play a capture sound",
        Some("Uses the sound theme's shutter sound, or Kiekje's own."),
        Some(&sound),
    ));

    let startup = group(&pages.general, "Startup");
    let autostart = switch(false);
    autostart.set_sensitive(false);
    startup.add(row(
        "Start Kiekje at login",
        Some("Keeps the tray and shortcuts ready after you sign in."),
        Some(&autostart),
    ));
    let general_problem = problem();
    startup.footer(&general_problem);

    let releases = group(&pages.general, "Updates");
    let updates = switch(preferences.check_for_updates);
    releases.add(row(
        "Check for updates",
        Some("Asks api.github.com for a newer release at startup and once a day."),
        Some(&updates),
    ));

    let sharing = group(&pages.general, "Sharing");
    let upload = switch(model.upload.enabled);
    sharing.add(row(
        "Upload and copy links",
        Some("Upload and copy link in the gallery, Ctrl+U, sends the file to the provider below. Anyone with the link can open it."),
        Some(&upload),
    ));
    let mut provider_names = vec![upload::LITTERBOX.to_owned()];
    provider_names.extend(model.uploaders.iter().cloned());
    if !provider_names.contains(&model.upload.provider) {
        provider_names.push(model.upload.provider.clone());
    }
    let labels: Vec<String> = provider_names
        .iter()
        .map(|name| provider_label(name))
        .collect();
    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let providers = gtk::StringList::new(&label_refs);
    let provider = gtk::DropDown::builder().model(&providers).build();
    provider.set_selected(name_index(&provider_names, &model.upload.provider));
    provider.update_property(&[gtk::accessible::Property::Label("Upload provider")]);
    let import = gtk::Button::with_label("Import .sxcu");
    let provider_controls = controls(&[provider.upcast_ref(), import.upcast_ref()]);
    let provider_row = sharing.add(row(
        "Upload to",
        Some("Litterbox keeps files for up to 3 days. Import a ShareX .sxcu file to add your own host."),
        Some(&provider_controls),
    ));
    let expiries: Vec<&str> = Expiry::ALL.iter().map(|expiry| expiry.label()).collect();
    let expiry = gtk::DropDown::from_strings(&expiries);
    expiry.set_selected(expiry_index(model.upload.expiry));
    expiry.update_property(&[gtk::accessible::Property::Label("Link expiry")]);
    let expiry_row = sharing.add(row(
        "Link expires after",
        Some("Litterbox deletes the file then."),
        Some(&expiry),
    ));
    let token = gtk::PasswordEntry::builder()
        .show_peek_icon(true)
        .placeholder_text("Paste a new token")
        .width_request(ENTRY_WIDTH)
        .build();
    token.update_property(&[gtk::accessible::Property::Label("Upload token")]);
    let save_token = gtk::Button::with_label("Save");
    let token_controls = controls(&[token.upcast_ref(), save_token.upcast_ref()]);
    let token_row = sharing.add(row(
        "Token",
        Some("Kept in your keyring and sent where the uploader file says {secret}."),
        Some(&token_controls),
    ));
    let upload_captures = switch(model.upload.after_capture);
    let upload_captures_row = sharing.add(row(
        "Upload each capture",
        Some("Uploads a capture as soon as it is saved and copies the link in place of the image."),
        Some(&upload_captures),
    ));
    let upload_recordings = switch(model.upload.after_recording);
    let upload_recordings_row = sharing.add(row(
        "Upload each recording",
        Some("Uploads a finished recording or GIF and copies the link."),
        Some(&upload_recordings),
    ));
    let sharing_note = note("");
    sharing_note.set_visible(false);
    sharing.footer(&sharing_note);
    sharing.footer(&note(&format!(
        "Uploaders live in {}.",
        storage::tilde(&config::uploaders_dir())
    )));

    let general = Rc::new(General {
        quiet: Cell::new(false),
        save_to_disk,
        keep_days,
        folder,
        default_folder,
        filename,
        default_filename,
        preview,
        saved_filename: RefCell::new(storage.filename.to_string()),
        format,
        quality,
        quality_row,
        enabled,
        sound,
        capture,
        autostart,
        light_theme,
        dock,
        dock_corner,
        dock_corner_row,
        updates,
        upload,
        provider,
        providers,
        provider_names: RefCell::new(provider_names),
        provider_row,
        expiry,
        expiry_row,
        token,
        token_row,
        sharing_note,
        upload_captures,
        upload_captures_row,
        upload_recordings,
        upload_recordings_row,
        saving_problem,
        general_problem,
    });
    general.show_preview();
    general.show_sharing(model.upload.enabled, &model.upload.provider);
    connect(&general, &choose, &changes);
    connect_sharing(&general, &import, &save_token, &changes);
    connect_autostart(&general);
    let handle = Rc::downgrade(&general);

    glib::spawn_future_local(async move {
        while let Ok((page, change)) = receiver.recv().await {
            let saved = gio::spawn_blocking(move || config::update(&config::path(), change)).await;
            match saved {
                Ok(Ok(config)) => general.saved(&config),
                Ok(Err(error)) => general.complain(page, &format!("Not saved: {error}")),
                Err(_) => general.complain(page, "The settings worker stopped; nothing was saved."),
            }
        }
    });
    handle
}

fn connect(general: &Rc<General>, choose: &gtk::Button, changes: &Changes) {
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    choose.connect_clicked(move |button| pick_folder(button, weak.clone(), sender.clone()));

    let sender = changes.clone();
    general.default_folder.connect_clicked(move |_| {
        send(
            &sender,
            Page::Saving,
            Box::new(|config| config.storage.folder = None),
        );
    });

    let weak = Rc::downgrade(general);
    general.filename.connect_changed(move |_| {
        if let Some(general) = weak.upgrade() {
            general.show_preview();
        }
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.filename.connect_activate(move |_| {
        if let Some(general) = weak.upgrade() {
            general.save_filename(&sender);
        }
    });
    let focus = gtk::EventControllerFocus::new();
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    focus.connect_leave(move |_| {
        if let Some(general) = weak.upgrade() {
            general.save_filename(&sender);
        }
    });
    general.filename.add_controller(focus);
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.default_filename.connect_clicked(move |_| {
        if let Some(general) = weak.upgrade() {
            general.filename.set_text(DEFAULT_TEMPLATE);
            general.save_filename(&sender);
        }
    });

    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.save_to_disk.connect_active_notify(move |check| {
        let on = check.is_active();
        if weak.upgrade().is_none_or(|general| general.quiet.get()) {
            return;
        }
        send(
            &sender,
            Page::Saving,
            Box::new(move |config| config.saving.enabled = on),
        );
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.keep_days.connect_value_changed(move |spin| {
        let Ok(days) = u32::try_from(spin.value_as_int()) else {
            return;
        };
        if weak.upgrade().is_none_or(|general| general.quiet.get()) {
            return;
        }
        send(
            &sender,
            Page::Saving,
            Box::new(move |config| config.saving.keep_unsaved_days = days),
        );
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.enabled.connect_active_notify(move |check| {
        let on = check.is_active();
        if weak.upgrade().is_none_or(|general| general.quiet.get()) {
            return;
        }
        send(
            &sender,
            Page::General,
            Box::new(move |config| config.notifications.enabled = on),
        );
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.sound.connect_active_notify(move |check| {
        let on = check.is_active();
        if weak.upgrade().is_none_or(|general| general.quiet.get()) {
            return;
        }
        send(
            &sender,
            Page::General,
            Box::new(move |config| config.notifications.sound = on),
        );
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.light_theme.connect_active_notify(move |check| {
        let theme = if check.is_active() {
            Theme::Light
        } else {
            Theme::Dark
        };
        if weak.upgrade().is_none_or(|general| general.quiet.get()) {
            return;
        }
        send(
            &sender,
            Page::General,
            Box::new(move |config| config.general.theme = theme),
        );
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.dock.connect_active_notify(move |check| {
        let on = check.is_active();
        let Some(general) = weak.upgrade() else {
            return;
        };
        general.dock_corner_row.set_sensitive(on);
        if general.quiet.get() {
            return;
        }
        send(
            &sender,
            Page::General,
            Box::new(move |config| config.dock.enabled = on),
        );
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general
        .dock_corner
        .connect_selected_notify(move |dropdown| {
            let picked = usize::try_from(dropdown.selected())
                .ok()
                .and_then(|index| Corner::ALL.get(index).copied());
            let Some(corner) = picked else {
                return;
            };
            if weak.upgrade().is_none_or(|general| general.quiet.get()) {
                return;
            }
            send(
                &sender,
                Page::General,
                Box::new(move |config| config.dock.corner = corner),
            );
        });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.updates.connect_active_notify(move |check| {
        let on = check.is_active();
        if weak.upgrade().is_none_or(|general| general.quiet.get()) {
            return;
        }
        send(
            &sender,
            Page::General,
            Box::new(move |config| config.general.check_for_updates = on),
        );
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.upload.connect_active_notify(move |check| {
        let on = check.is_active();
        let Some(general) = weak.upgrade() else {
            return;
        };
        let chosen = general.chosen_provider();
        general.show_sharing(on, &chosen);
        if general.quiet.get() {
            return;
        }
        send(
            &sender,
            Page::General,
            Box::new(move |config| config.upload.enabled = on),
        );
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.expiry.connect_selected_notify(move |dropdown| {
        let picked = usize::try_from(dropdown.selected())
            .ok()
            .and_then(|index| Expiry::ALL.get(index).copied());
        let Some(expiry) = picked else {
            return;
        };
        if weak.upgrade().is_none_or(|general| general.quiet.get()) {
            return;
        }
        send(
            &sender,
            Page::General,
            Box::new(move |config| config.upload.expiry = expiry),
        );
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.upload_captures.connect_active_notify(move |check| {
        let on = check.is_active();
        if weak.upgrade().is_none_or(|general| general.quiet.get()) {
            return;
        }
        send(
            &sender,
            Page::General,
            Box::new(move |config| config.upload.after_capture = on),
        );
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general
        .upload_recordings
        .connect_active_notify(move |check| {
            let on = check.is_active();
            if weak.upgrade().is_none_or(|general| general.quiet.get()) {
                return;
            }
            send(
                &sender,
                Page::General,
                Box::new(move |config| config.upload.after_recording = on),
            );
        });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.format.connect_selected_notify(move |dropdown| {
        let picked = usize::try_from(dropdown.selected())
            .ok()
            .and_then(|index| ImageFormat::ALL.get(index).copied());
        let Some(format) = picked else {
            return;
        };
        let Some(general) = weak.upgrade() else {
            return;
        };
        general
            .quality_row
            .set_sensitive(format == ImageFormat::Jpeg);
        general.show_preview();
        if general.quiet.get() {
            return;
        }
        send(
            &sender,
            Page::Saving,
            Box::new(move |config| config.storage.format = format),
        );
    });
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.quality.connect_value_changed(move |spin| {
        let Ok(quality) = u8::try_from(spin.value_as_int())
            .map_err(|_| ())
            .and_then(|value| Quality::try_from(value).map_err(|_| ()))
        else {
            return;
        };
        if weak.upgrade().is_none_or(|general| general.quiet.get()) {
            return;
        }
        send(
            &sender,
            Page::Saving,
            Box::new(move |config| config.storage.quality = quality),
        );
    });
}

fn connect_autostart(general: &Rc<General>) {
    let (requests, receiver) = async_channel::unbounded::<bool>();
    let weak = Rc::downgrade(general);
    general.autostart.connect_active_notify(move |check| {
        if weak.upgrade().is_none_or(|general| general.quiet.get()) {
            return;
        }
        if requests.try_send(check.is_active()).is_err() {
            error!("the autostart worker stopped, the change was not applied");
        }
    });

    let weak = Rc::downgrade(general);
    glib::spawn_future_local(async move {
        let found = gio::spawn_blocking(|| autostart::is_enabled(&autostart::path())).await;
        let Some(general) = weak.upgrade() else {
            return;
        };
        match found {
            Ok(Ok(enabled)) => general.show_autostart(enabled),
            Ok(Err(error)) => {
                general.complain(Page::General, &format!("Start at login: {error}"));
            }
            Err(_) => general.complain(
                Page::General,
                "The settings worker stopped; start at login is unknown.",
            ),
        }
        general.autostart.set_sensitive(true);
        drop(general);

        while let Ok(enabled) = receiver.recv().await {
            let applied = gio::spawn_blocking(move || autostart::set(enabled)).await;
            let Some(general) = weak.upgrade() else {
                return;
            };
            match applied {
                Ok(Ok(())) => general.complain(Page::General, ""),
                Ok(Err(error)) => {
                    general.complain(
                        Page::General,
                        &format!("Start at login not changed: {error}"),
                    );
                    general.show_autostart(!enabled);
                }
                Err(_) => {
                    general.complain(
                        Page::General,
                        "The settings worker stopped; start at login was not changed.",
                    );
                    general.show_autostart(!enabled);
                }
            }
        }
    });
}

fn pick_folder(button: &gtk::Button, general: Weak<General>, changes: Changes) {
    let window = button.root().and_downcast::<gtk::Window>();
    let dialog = gtk::FileDialog::builder()
        .title("Choose where captures are saved")
        .modal(true)
        .build();
    dialog.select_folder(window.as_ref(), None::<&gio::Cancellable>, move |chosen| {
        let path = match chosen {
            Ok(file) => file.path(),
            Err(error) if error.matches(gtk::DialogError::Dismissed) => return,
            Err(error) => {
                if let Some(general) = general.upgrade() {
                    general.complain(Page::Saving, &format!("The folder picker failed: {error}"));
                }
                return;
            }
        };
        let Some(path) = path else {
            if let Some(general) = general.upgrade() {
                general.complain(
                    Page::Saving,
                    "That folder is not on this computer, so captures can't go there.",
                );
            }
            return;
        };
        match Folder::from_path(path) {
            Ok(folder) => send(
                &changes,
                Page::Saving,
                Box::new(move |config| config.storage.folder = Some(folder)),
            ),
            Err(error) => {
                if let Some(general) = general.upgrade() {
                    general.complain(Page::Saving, &error.to_string());
                }
            }
        }
    });
}

pub(super) fn send(changes: &Changes, page: Page, change: Change) {
    if changes.try_send((page, change)).is_err() {
        error!("the settings worker stopped, a change was not saved");
    }
}

impl General {
    fn show_preview(&self) {
        match Template::parse(&self.filename.text()) {
            Ok(template) => {
                let name = template.render(&Naming {
                    mode: CaptureMode::Region,
                    stamp: storage::now(),
                    width: PREVIEW_WIDTH,
                    height: PREVIEW_HEIGHT,
                });
                let format = usize::try_from(self.format.selected())
                    .ok()
                    .and_then(|index| ImageFormat::ALL.get(index).copied())
                    .unwrap_or_default();
                self.preview.set_label(&format!(
                    "A region capture now: {name}.{}",
                    format.extension()
                ));
                self.preview.remove_css_class("problem");
                self.preview.add_css_class("note");
            }
            Err(error) => {
                self.preview.set_label(&error.to_string());
                self.preview.remove_css_class("note");
                self.preview.add_css_class("problem");
            }
        }
    }

    fn save_filename(&self, changes: &Changes) {
        let text = self.filename.text().to_string();
        if text == *self.saved_filename.borrow() {
            return;
        }
        let Ok(template) = Template::parse(&text) else {
            return;
        };
        self.saved_filename.replace(text);
        send(
            changes,
            Page::Saving,
            Box::new(move |config| config.storage.filename = template),
        );
    }

    fn saved(&self, config: &Config) {
        set_theme(config.general.theme);
        dock::configure(config.dock);
        for page in [Page::Capture, Page::Saving, Page::General] {
            self.complain(page, "");
        }
        self.folder
            .set_label(&storage::tilde(&config.storage.captures_dir()));
        show_ghost(&self.default_folder, config.storage.folder.is_some());
        let filename = config.storage.filename.to_string();
        show_ghost(&self.default_filename, filename != DEFAULT_TEMPLATE);
        self.saved_filename.replace(filename);
    }

    pub(super) fn reset(&self, config: &Config) {
        self.quiet.set(true);
        self.saved(config);
        self.filename.set_text(&config.storage.filename.to_string());
        self.format
            .set_selected(format_index(config.storage.format));
        self.quality
            .set_value(f64::from(config.storage.quality.get()));
        self.save_to_disk.set_active(config.saving.enabled);
        self.keep_days
            .set_value(f64::from(config.saving.keep_unsaved_days));
        self.enabled.set_active(config.notifications.enabled);
        self.sound.set_active(config.notifications.sound);
        self.capture.reset(config);
        self.light_theme
            .set_active(config.general.theme == Theme::Light);
        let dock_on = config.dock.enabled && dock::availability().is_available();
        self.dock.set_active(dock_on);
        self.dock_corner_row.set_sensitive(dock_on);
        self.dock_corner
            .set_selected(corner_index(config.dock.corner));
        self.updates.set_active(config.general.check_for_updates);
        self.upload.set_active(config.upload.enabled);
        self.provider.set_selected(name_index(
            &self.provider_names.borrow(),
            &config.upload.provider,
        ));
        self.show_sharing(config.upload.enabled, &config.upload.provider);
        self.expiry.set_selected(expiry_index(config.upload.expiry));
        self.upload_captures.set_active(config.upload.after_capture);
        self.upload_recordings
            .set_active(config.upload.after_recording);
        self.quiet.set(false);
    }

    fn chosen_provider(&self) -> String {
        usize::try_from(self.provider.selected())
            .ok()
            .and_then(|index| self.provider_names.borrow().get(index).cloned())
            .unwrap_or_else(|| upload::LITTERBOX.to_owned())
    }

    fn show_sharing(&self, enabled: bool, provider: &str) {
        let litterbox = provider == upload::LITTERBOX;
        self.provider_row.set_sensitive(enabled);
        self.expiry_row.set_sensitive(enabled && litterbox);
        self.expiry_row.set_visible(litterbox);
        self.token_row.set_sensitive(enabled);
        self.token_row.set_visible(!litterbox);
        self.upload_captures_row.set_sensitive(enabled);
        self.upload_recordings_row.set_sensitive(enabled);
    }

    fn tell(&self, message: &str) {
        self.sharing_note.set_label(message);
        self.sharing_note.set_visible(!message.is_empty());
    }

    fn add_provider(&self, name: &str) -> u32 {
        let mut names = self.provider_names.borrow_mut();
        if let Some(index) = names.iter().position(|known| known == name) {
            return u32::try_from(index).unwrap_or(0);
        }
        names.push(name.to_owned());
        self.providers.append(&provider_label(name));
        u32::try_from(names.len() - 1).unwrap_or(0)
    }

    fn show_autostart(&self, enabled: bool) {
        self.quiet.set(true);
        self.autostart.set_active(enabled);
        self.quiet.set(false);
    }

    fn complain(&self, page: Page, message: &str) {
        let label = match page {
            Page::Capture => {
                self.capture.complain(message);
                return;
            }
            Page::Saving => &self.saving_problem,
            Page::General => &self.general_problem,
        };
        label.set_label(message);
        label.set_visible(!message.is_empty());
    }
}

fn controls(widgets: &[&gtk::Widget]) -> gtk::Box {
    let controls = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .build();
    for widget in widgets {
        controls.append(*widget);
    }
    controls
}

fn corner_index(corner: Corner) -> u32 {
    Corner::ALL
        .iter()
        .position(|candidate| *candidate == corner)
        .and_then(|index| u32::try_from(index).ok())
        .unwrap_or(0)
}

fn provider_label(name: &str) -> String {
    if name == upload::LITTERBOX {
        "Litterbox".to_owned()
    } else {
        name.to_owned()
    }
}

fn name_index(names: &[String], name: &str) -> u32 {
    names
        .iter()
        .position(|candidate| candidate == name)
        .and_then(|index| u32::try_from(index).ok())
        .unwrap_or(0)
}

fn connect_sharing(
    general: &Rc<General>,
    import: &gtk::Button,
    save_token: &gtk::Button,
    changes: &Changes,
) {
    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    general.provider.connect_selected_notify(move |_| {
        let Some(general) = weak.upgrade() else {
            return;
        };
        let chosen = general.chosen_provider();
        general.show_sharing(general.upload.is_active(), &chosen);
        general.tell("");
        if general.quiet.get() {
            return;
        }
        send(
            &sender,
            Page::General,
            Box::new(move |config| config.upload.provider = chosen),
        );
    });

    let weak = Rc::downgrade(general);
    let sender = changes.clone();
    import.connect_clicked(move |button| pick_uploader(button, weak.clone(), sender.clone()));

    let weak = Rc::downgrade(general);
    let save = move || {
        let Some(general) = weak.upgrade() else {
            return;
        };
        let token = general.token.text().to_string();
        if token.trim().is_empty() {
            general.complain(Page::General, "Paste a token first.");
            return;
        }
        let name = general.chosen_provider();
        general.token.set_text("");
        general.tell("Saving the token in your keyring");
        glib::spawn_future_local(async move {
            let stored = gio::spawn_blocking({
                let name = name.clone();
                move || {
                    let host = upload::Uploader::load(&config::uploaders_dir(), &name)
                        .map_err(|error| error.to_string())?
                        .host();
                    upload::secret::store(&name, &host, token.trim())
                        .map_err(|error| error.to_string())
                }
            })
            .await;
            match stored {
                Ok(Ok(())) => {
                    general.complain(Page::General, "");
                    general.tell(&format!("Saved the token for {name} in your keyring."));
                }
                Ok(Err(error)) => {
                    general.tell("");
                    general.complain(Page::General, &format!("Token not saved: {error}"));
                }
                Err(_) => general.complain(Page::General, "The keyring worker stopped."),
            }
        });
    };
    let on_click = save.clone();
    save_token.connect_clicked(move |_| on_click());
    general.token.connect_activate(move |_| save());
}

fn pick_uploader(button: &gtk::Button, general: Weak<General>, changes: Changes) {
    let window = button.root().and_downcast::<gtk::Window>();
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("ShareX uploaders"));
    filter.add_suffix(upload::custom::EXTENSION);
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder()
        .title("Import a ShareX uploader")
        .modal(true)
        .filters(&filters)
        .build();
    dialog.open(window.as_ref(), None::<&gio::Cancellable>, move |chosen| {
        let Some(general) = general.upgrade() else {
            return;
        };
        let path = match chosen {
            Ok(file) => file.path(),
            Err(error) if error.matches(gtk::DialogError::Dismissed) => return,
            Err(error) => {
                general.complain(Page::General, &format!("The file picker failed: {error}"));
                return;
            }
        };
        let Some(path) = path else {
            general.complain(Page::General, "That file is not on this computer.");
            return;
        };
        glib::spawn_future_local(async move {
            let imported = gio::spawn_blocking(move || {
                let text = std::fs::read_to_string(&path)
                    .map_err(|error| format!("could not read {}: {error}", path.display()))?;
                let stem = path
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let name = upload::custom::name_from(&stem);
                upload::custom::import(
                    &text,
                    &name,
                    &config::uploaders_dir(),
                    upload::secret::store,
                )
                .map_err(|error| error.to_string())
            })
            .await;
            let imported = match imported {
                Ok(Ok(imported)) => imported,
                Ok(Err(error)) => {
                    general.complain(Page::General, &format!("Not imported: {error}"));
                    return;
                }
                Err(_) => {
                    general.complain(Page::General, "The import worker stopped.");
                    return;
                }
            };
            general.complain(Page::General, "");
            let index = general.add_provider(&imported.name);
            general.provider.set_selected(index);
            let message = match &imported.token {
                TokenPlace::None => format!("Added {}.", imported.name),
                TokenPlace::Keyring(header) => format!(
                    "Added {}; its {header} token is now in your keyring.",
                    imported.name
                ),
                TokenPlace::File(header) => format!(
                    "Added {}; its {header} token stays in the file, readable by you only. Paste it under Token to move it to your keyring.",
                    imported.name
                ),
            };
            let message = if imported.ignored.is_empty() {
                message
            } else {
                format!("{message} Ignored {}.", imported.ignored.join(", "))
            };
            general.tell(&message);
            let name = imported.name;
            send(
                &changes,
                Page::General,
                Box::new(move |config| config.upload.provider = name),
            );
        });
    });
}

fn expiry_index(expiry: Expiry) -> u32 {
    Expiry::ALL
        .iter()
        .position(|candidate| *candidate == expiry)
        .and_then(|index| u32::try_from(index).ok())
        .unwrap_or(0)
}

fn format_index(format: ImageFormat) -> u32 {
    ImageFormat::ALL
        .iter()
        .position(|candidate| *candidate == format)
        .and_then(|index| u32::try_from(index).ok())
        .unwrap_or(0)
}

fn ghost(label: &str, shown: bool) -> gtk::Button {
    let button = gtk::Button::builder()
        .label(label)
        .css_classes(["ghost", "optional"])
        .build();
    show_ghost(&button, shown);
    button
}

fn show_ghost(button: &gtk::Button, shown: bool) {
    button.set_sensitive(shown);
    button.set_can_target(shown);
}
