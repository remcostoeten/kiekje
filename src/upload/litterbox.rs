use std::path::Path;
use std::time::SystemTime;

use super::body::{self, FilePart, Progress};
use super::http::{self, Method};
use super::{Expiry, UploadError, Uploaded};

pub(super) const HOST: &str = "litterbox.catbox.moe";
pub(super) const MAX_BYTES: u64 = 1024 * 1024 * 1024;
const ENDPOINT: &str = "https://litterbox.catbox.moe/resources/internals/api.php";
const LINK_PREFIX: &str = "https://litter.catbox.moe/";

pub(super) fn send(
    path: &Path,
    expiry: Expiry,
    progress: Progress,
) -> Result<Uploaded, UploadError> {
    let mut form = body::multipart(
        &[("reqtype", "fileupload"), ("time", expiry.field())],
        FilePart {
            field: "fileToUpload",
            path,
        },
        progress,
    )?;
    let reply = http::send(Method::Post, ENDPOINT, &[], &mut form)?;
    Ok(Uploaded {
        link: link(&reply)?,
        expires: SystemTime::now().checked_add(expiry.duration()),
        deletion: None,
    })
}

fn link(reply: &str) -> Result<String, UploadError> {
    let reply = reply.trim();
    let valid = reply
        .strip_prefix(LINK_PREFIX)
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_graphic()));
    if valid {
        Ok(reply.to_owned())
    } else {
        Err(UploadError::NoLink)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_a_litterbox_link() {
        assert_eq!(
            link("https://litter.catbox.moe/abc123.png\n").unwrap(),
            "https://litter.catbox.moe/abc123.png"
        );
        assert!(matches!(
            link("Something went wrong"),
            Err(UploadError::NoLink)
        ));
        assert!(matches!(
            link("https://litter.catbox.moe/"),
            Err(UploadError::NoLink)
        ));
        assert!(matches!(
            link("https://evil.example/x.png"),
            Err(UploadError::NoLink)
        ));
    }
}
