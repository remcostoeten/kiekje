use std::cell::OnceCell;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, gio, glib};

use crate::library::Capture;
use crate::storage::ImageFormat;

const ICON_EDGE: f32 = 160.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub file: Option<PathBuf>,
    pub image: Option<ImageFormat>,
}

/// Decides what dragging a gallery capture hands to another app.
///
/// A missing capture can't be dragged. Everything else offers its file, in the cache for an
/// unsaved capture, and a PNG or JPEG also offers the image itself.
///
/// # Examples
///
/// ```ignore
/// let Some(offer) = drag::capture_offer(&capture) else { return None };
/// ```
pub fn capture_offer(capture: &Capture) -> Option<Offer> {
    if capture.missing {
        return None;
    }
    Some(Offer {
        file: Some(capture.path.clone()),
        image: ImageFormat::from_path(&capture.path),
    })
}

/// Decides what dragging a pin hands to another app: always the image as PNG, and its file too
/// while that is still on disk.
///
/// # Examples
///
/// ```ignore
/// let offer = drag::pin_offer(Some(Path::new("/p/shot.png")), true);
/// ```
pub fn pin_offer(file: Option<&Path>, on_disk: bool) -> Offer {
    Offer {
        file: file.filter(|_| on_disk).map(Path::to_path_buf),
        image: Some(ImageFormat::Png),
    }
}

/// Builds the content of a drag from `offer`, reading or encoding nothing until a target asks.
///
/// The image comes from `texture`, encoded on a worker, or else from the bytes of the file.
///
/// # Examples
///
/// ```ignore
/// let content = drag::content(&offer, None);
/// ```
pub fn content(offer: &Offer, texture: Option<&gdk::Texture>) -> Option<gdk::ContentProvider> {
    let mut providers = Vec::new();
    if let Some(path) = &offer.file {
        let files = gdk::FileList::from_array(&[gio::File::for_path(path)]);
        providers.push(gdk::ContentProvider::for_value(&files.to_value()));
    }
    let pixels = match (texture, &offer.file) {
        (Some(texture), _) => Some(Pixels::Texture(texture.clone())),
        (None, Some(path)) => Some(Pixels::File(path.clone())),
        (None, None) => None,
    };
    if let (Some(format), Some(pixels)) = (offer.image, pixels) {
        providers.push(ImageContent::new(mime(format), pixels).upcast());
    }
    (!providers.is_empty()).then(|| gdk::ContentProvider::new_union(&providers))
}

/// Shows `texture` under the pointer during a drag, scaled down to a small preview.
///
/// # Examples
///
/// ```ignore
/// source.connect_drag_begin(move |source, _| drag::set_icon(source, &texture));
/// ```
pub fn set_icon(source: &gtk::DragSource, texture: &gdk::Texture) {
    let (width, height) = icon_size(texture.width(), texture.height());
    let snapshot = gtk::Snapshot::new();
    snapshot.append_scaled_texture(
        texture,
        gtk::gsk::ScalingFilter::Trilinear,
        &gtk::graphene::Rect::new(0.0, 0.0, width, height),
    );
    let paintable = snapshot.to_paintable(Some(&gtk::graphene::Size::new(width, height)));
    source.set_icon(
        paintable.as_ref(),
        (width / 2.0) as i32,
        (height / 2.0) as i32,
    );
}

fn icon_size(width: i32, height: i32) -> (f32, f32) {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    let scale = (ICON_EDGE / width.max(height)).min(1.0);
    (
        (width * scale).round().max(1.0),
        (height * scale).round().max(1.0),
    )
}

fn mime(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
    }
}

#[derive(Clone)]
enum Pixels {
    File(PathBuf),
    Texture(gdk::Texture),
}

impl Pixels {
    async fn write(
        self,
        stream: gio::OutputStream,
        priority: glib::Priority,
    ) -> Result<(), glib::Error> {
        match self {
            Self::File(path) => {
                let input = gio::File::for_path(path).read_future(priority).await?;
                stream
                    .splice_future(&input, gio::OutputStreamSpliceFlags::CLOSE_SOURCE, priority)
                    .await?;
            }
            Self::Texture(texture) => {
                let png = gio::spawn_blocking(move || texture.save_to_png_bytes())
                    .await
                    .map_err(|_| {
                        glib::Error::new(gio::IOErrorEnum::Failed, "the encoding worker stopped")
                    })?;
                let (_, _, unfinished) = stream
                    .write_all_future(png, priority)
                    .await
                    .map_err(|(_, error)| error)?;
                if let Some(error) = unfinished {
                    return Err(error);
                }
            }
        }
        Ok(())
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct ImageContent {
        pub(super) image: OnceCell<(&'static str, Pixels)>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ImageContent {
        const NAME: &'static str = "KiekjeImageContent";
        type Type = super::ImageContent;
        type ParentType = gdk::ContentProvider;
    }

    impl ObjectImpl for ImageContent {}

    impl ContentProviderImpl for ImageContent {
        fn formats(&self) -> gdk::ContentFormats {
            match self.image.get() {
                Some((mime, _)) => gdk::ContentFormats::new(&[*mime]),
                None => gdk::ContentFormats::new(&[]),
            }
        }

        fn write_mime_type_future(
            &self,
            mime_type: &str,
            stream: &gio::OutputStream,
            io_priority: glib::Priority,
        ) -> Pin<Box<dyn Future<Output = Result<(), glib::Error>> + 'static>> {
            match self.image.get() {
                Some((mime, pixels)) if *mime == mime_type => {
                    Box::pin(pixels.clone().write(stream.clone(), io_priority))
                }
                _ => self.parent_write_mime_type_future(mime_type, stream, io_priority),
            }
        }
    }
}

glib::wrapper! {
    pub struct ImageContent(ObjectSubclass<imp::ImageContent>)
        @extends gdk::ContentProvider;
}

impl ImageContent {
    fn new(mime: &'static str, pixels: Pixels) -> Self {
        let content: Self = glib::Object::new();
        // A new object has an empty cell, so this cannot fail.
        let _ = content.imp().image.set((mime, pixels));
        content
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::CaptureMode;

    fn capture(path: &str) -> Capture {
        Capture {
            id: 1,
            path: path.into(),
            mode: CaptureMode::Region,
            width: 10,
            height: 10,
            bytes: 1,
            created_us: 0,
            missing: false,
            unsaved: false,
            annotated: false,
        }
    }

    fn offered(path: &str) -> Option<(PathBuf, Option<ImageFormat>)> {
        capture_offer(&capture(path)).and_then(|offer| Some((offer.file?, offer.image)))
    }

    #[test]
    fn drags_a_still_as_its_file_and_its_image() {
        assert_eq!(
            offered("/p/shot.png"),
            Some(("/p/shot.png".into(), Some(ImageFormat::Png)))
        );
        assert_eq!(
            offered("/p/shot.JPG"),
            Some(("/p/shot.JPG".into(), Some(ImageFormat::Jpeg)))
        );
    }

    #[test]
    fn drags_recordings_gifs_and_other_types_as_files_only() {
        for path in ["/v/clip.webm", "/v/clip.mp4", "/v/clip.gif", "/p/shot.webp"] {
            assert_eq!(offered(path), Some((path.into(), None)));
        }
    }

    #[test]
    fn never_drags_a_missing_capture() {
        for path in ["/p/shot.png", "/v/clip.webm", "/v/clip.gif"] {
            let missing = Capture {
                missing: true,
                ..capture(path)
            };
            assert_eq!(capture_offer(&missing), None);
        }
    }

    #[test]
    fn drags_the_cache_file_of_an_unsaved_capture() {
        let path = "/home/me/.cache/kiekje/unsaved/shot.png";
        let unsaved = Capture {
            unsaved: true,
            ..capture(path)
        };
        let offer = capture_offer(&unsaved);
        assert_eq!(offer.and_then(|offer| offer.file), Some(path.into()));
    }

    #[test]
    fn drags_a_pin_as_its_image_with_the_file_while_it_exists() {
        let file = Path::new("/p/shot.jpg");
        let image = Some(ImageFormat::Png);
        assert_eq!(
            pin_offer(Some(file), true),
            Offer {
                file: Some(file.into()),
                image
            }
        );
        assert_eq!(pin_offer(Some(file), false), Offer { file: None, image });
        assert_eq!(pin_offer(None, false), Offer { file: None, image });
    }

    #[test]
    fn shrinks_the_drag_icon_and_never_enlarges_it() {
        assert_eq!(icon_size(320, 180), (160.0, 90.0));
        assert_eq!(icon_size(100, 400), (40.0, 160.0));
        assert_eq!(icon_size(32, 16), (32.0, 16.0));
        assert_eq!(icon_size(4000, 1), (160.0, 1.0));
    }
}
