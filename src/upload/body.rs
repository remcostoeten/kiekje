use std::fs::File;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Cursor, Read};
use std::path::Path;

pub type Progress<'a> = &'a mut dyn FnMut(u64, u64);

/// A request body read straight from disk, with its length known before it is sent.
pub struct Body<'a> {
    parts: io::Chain<io::Chain<Cursor<Vec<u8>>, io::Take<File>>, Cursor<Vec<u8>>>,
    sent: u64,
    pub len: u64,
    pub content_type: String,
    progress: Progress<'a>,
}

impl Read for Body<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.parts.read(buffer)?;
        self.sent += read as u64;
        (self.progress)(self.sent, self.len);
        Ok(read)
    }
}

/// The file part of a multipart form: the form field, the neutral file name and the file itself.
pub struct FilePart<'a> {
    pub field: &'a str,
    pub path: &'a Path,
}

/// Builds a `multipart/form-data` body that streams the file instead of loading it.
///
/// The file goes up as `capture.<extension>` so its own name stays private.
///
/// # Examples
///
/// ```ignore
/// let body = body::multipart(&[("reqtype", "fileupload")], FilePart { field: "file", path }, &mut |_, _| {})?;
/// ```
pub fn multipart<'a>(
    fields: &[(&str, &str)],
    file: FilePart<'_>,
    progress: Progress<'a>,
) -> io::Result<Body<'a>> {
    let boundary = boundary();
    let extension = extension(file.path);
    let mut head = Vec::with_capacity(512);
    for (name, value) in fields {
        head.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    head.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"capture.{extension}\"\r\nContent-Type: {}\r\n\r\n",
            file.field,
            mime(&extension)
        )
        .as_bytes(),
    );
    let tail = format!("\r\n--{boundary}--\r\n").into_bytes();
    assemble(
        head,
        file.path,
        tail,
        format!("multipart/form-data; boundary={boundary}"),
        progress,
    )
}

/// Builds a body that is the file alone, typed by its extension.
///
/// # Examples
///
/// ```ignore
/// let body = body::raw(&path, &mut |sent, total| println!("{sent}/{total}"))?;
/// ```
pub fn raw<'a>(path: &Path, progress: Progress<'a>) -> io::Result<Body<'a>> {
    let content_type = mime(&extension(path)).to_owned();
    assemble(Vec::new(), path, Vec::new(), content_type, progress)
}

fn assemble<'a>(
    head: Vec<u8>,
    path: &Path,
    tail: Vec<u8>,
    content_type: String,
    progress: Progress<'a>,
) -> io::Result<Body<'a>> {
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    let len = head.len() as u64 + size + tail.len() as u64;
    Ok(Body {
        parts: Cursor::new(head)
            .chain(file.take(size))
            .chain(Cursor::new(tail)),
        sent: 0,
        len,
        content_type,
        progress,
    })
}

/// Returns the lowercase extension of `path` when it is plain ASCII, or `png`.
///
/// # Examples
///
/// ```ignore
/// assert_eq!(body::extension(Path::new("/a/Shot.JPG")), "jpg");
/// ```
pub fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|extension| extension.to_str())
        .filter(|extension| extension.chars().all(|c| c.is_ascii_alphanumeric()))
        .map_or_else(|| "png".to_owned(), str::to_ascii_lowercase)
}

fn mime(extension: &str) -> &'static str {
    match extension {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "webm" => "video/webm",
        "mp4" => "video/mp4",
        _ => "application/octet-stream",
    }
}

fn boundary() -> String {
    let high = RandomState::new().hash_one(0_u8);
    let low = RandomState::new().hash_one(1_u8);
    format!("kiekje{high:016x}{low:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kiekje-body-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn streams_a_multipart_form_with_a_private_name_and_the_right_length() {
        let path = file("My secret.PNG", b"PIXELS");
        let mut seen = Vec::new();
        let mut progress = |sent, total| seen.push((sent, total));
        let mut body = multipart(
            &[("reqtype", "fileupload"), ("time", "12h")],
            FilePart {
                field: "fileToUpload",
                path: &path,
            },
            &mut progress,
        )
        .unwrap();
        let boundary = body
            .content_type
            .strip_prefix("multipart/form-data; boundary=")
            .unwrap()
            .to_owned();
        let len = body.len;
        let mut text = String::new();
        body.read_to_string(&mut text).unwrap();
        drop(body);
        assert_eq!(
            text,
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"reqtype\"\r\n\r\nfileupload\r\n\
                 --{boundary}\r\nContent-Disposition: form-data; name=\"time\"\r\n\r\n12h\r\n\
                 --{boundary}\r\nContent-Disposition: form-data; name=\"fileToUpload\"; filename=\"capture.png\"\r\n\
                 Content-Type: image/png\r\n\r\nPIXELS\r\n--{boundary}--\r\n"
            )
        );
        assert_eq!(text.len() as u64, len);
        assert_eq!(seen.last(), Some(&(len, len)));
    }

    #[test]
    fn streams_a_raw_body_typed_by_extension() {
        let path = file("clip.webm", b"VIDEO");
        let mut body = raw(&path, &mut |_, _| {}).unwrap();
        assert_eq!(body.content_type, "video/webm");
        assert_eq!(body.len, 5);
        let mut bytes = Vec::new();
        body.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"VIDEO");
    }

    #[test]
    fn picks_a_new_boundary_each_time() {
        assert_ne!(boundary(), boundary());
        assert_eq!(boundary().len(), "kiekje".len() + 32);
    }

    #[test]
    fn keeps_only_safe_lowercase_extensions() {
        assert_eq!(extension(Path::new("/a/Shot.JPG")), "jpg");
        assert_eq!(extension(Path::new("/a/clip.webm")), "webm");
        assert_eq!(extension(Path::new("/a/odd.p\"g")), "png");
        assert_eq!(extension(Path::new("/a/none")), "png");
        assert_eq!(mime("mp4"), "video/mp4");
        assert_eq!(mime("tiff"), "application/octet-stream");
    }
}
