mod body;
pub mod command;
pub mod custom;
mod http;
mod litterbox;
pub mod secret;
#[cfg(test)]
mod test_server;

use std::fs;
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use body::Progress;
pub use custom::{Uploader, UploaderError};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum Expiry {
    #[serde(rename = "1h")]
    Hour,
    #[serde(rename = "12h")]
    HalfDay,
    #[default]
    #[serde(rename = "24h")]
    Day,
    #[serde(rename = "72h")]
    ThreeDays,
}

impl Expiry {
    pub const ALL: [Self; 4] = [Self::Hour, Self::HalfDay, Self::Day, Self::ThreeDays];

    fn field(self) -> &'static str {
        match self {
            Self::Hour => "1h",
            Self::HalfDay => "12h",
            Self::Day => "24h",
            Self::ThreeDays => "72h",
        }
    }

    fn duration(self) -> Duration {
        let hours = match self {
            Self::Hour => 1,
            Self::HalfDay => 12,
            Self::Day => 24,
            Self::ThreeDays => 72,
        };
        Duration::from_secs(hours * 60 * 60)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hour => "1 hour",
            Self::HalfDay => "12 hours",
            Self::Day => "24 hours",
            Self::ThreeDays => "3 days",
        }
    }
}

pub const LITTERBOX: &str = "litterbox";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Provider {
    Litterbox,
    Custom(Uploader),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub expiries: &'static [Expiry],
    pub max_bytes: Option<u64>,
    pub deletes: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Uploaded {
    pub link: String,
    pub expires: Option<SystemTime>,
    pub deletion: Option<String>,
}

#[derive(Debug, Error)]
pub enum UploadError {
    #[error("could not read the file: {0}")]
    Read(#[from] io::Error),
    #[error("the file is {size} bytes; {host} takes at most {limit} bytes")]
    TooLarge { size: u64, limit: u64, host: String },
    #[error("the upload failed: {0}")]
    Request(#[from] ureq::Error),
    #[error("the host did not return a link")]
    NoLink,
    #[error("the {0} uploader: {1}")]
    Uploader(String, UploaderError),
    #[error("the {0} uploader needs a token; set one in Settings, General, Sharing")]
    NoSecret(String),
    #[error("could not read the token for {0}: {1}")]
    Secret(String, Box<secret::SecretError>),
}

impl Provider {
    /// Finds the provider called `name`: `litterbox`, or a `.sxcu` uploader in `dir`.
    ///
    /// Reads from disk, so call it off the GTK main thread.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let provider = Provider::resolve(&config.upload.provider, &config::uploaders_dir())?;
    /// ```
    pub fn resolve(name: &str, dir: &Path) -> Result<Self, UploadError> {
        if name == LITTERBOX {
            return Ok(Self::Litterbox);
        }
        Uploader::load(dir, name)
            .map(Self::Custom)
            .map_err(|error| UploadError::Uploader(name.to_owned(), error))
    }

    /// Returns the name the config uses for this provider.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// config.upload.provider = provider.name().to_owned();
    /// ```
    pub fn name(&self) -> &str {
        match self {
            Self::Litterbox => LITTERBOX,
            Self::Custom(uploader) => &uploader.name,
        }
    }

    /// Returns the host name shown to the user, such as `litterbox.catbox.moe`.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// gallery.working(&format!("Uploading to {}", provider.host()));
    /// ```
    pub fn host(&self) -> String {
        match self {
            Self::Litterbox => litterbox::HOST.to_owned(),
            Self::Custom(uploader) => uploader.host(),
        }
    }

    /// Returns what this provider supports.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// expiry_row.set_sensitive(!provider.capabilities().expiries.is_empty());
    /// ```
    pub fn capabilities(&self) -> Capabilities {
        match self {
            Self::Litterbox => Capabilities {
                expiries: &Expiry::ALL,
                max_bytes: Some(litterbox::MAX_BYTES),
                deletes: false,
            },
            Self::Custom(uploader) => Capabilities {
                expiries: &[],
                max_bytes: None,
                deletes: uploader.deletes(),
            },
        }
    }

    /// Uploads a file and returns its public link.
    ///
    /// The file streams from disk under a neutral name, so its own name stays private, and
    /// `progress` hears the bytes sent so far and the total. `expiry` applies when the provider
    /// deletes uploads by itself. Blocks on the disk and the network, so call
    /// it off the GTK main thread.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let sent = gio::spawn_blocking(move || provider.send(&path, Expiry::Day, &mut |_, _| {})).await;
    /// ```
    pub fn send(
        &self,
        path: &Path,
        expiry: Expiry,
        progress: Progress,
    ) -> Result<Uploaded, UploadError> {
        let size = fs::metadata(path)?.len();
        if let Some(limit) = self.capabilities().max_bytes
            && size > limit
        {
            return Err(UploadError::TooLarge {
                size,
                limit,
                host: self.host(),
            });
        }
        match self {
            Self::Litterbox => litterbox::send(path, expiry, progress),
            Self::Custom(uploader) => {
                let secret = if uploader.needs_secret() {
                    match secret::read(&uploader.name) {
                        Ok(secret) => Some(secret),
                        Err(secret::SecretError::Missing) => {
                            return Err(UploadError::NoSecret(uploader.name.clone()));
                        }
                        Err(error) => {
                            return Err(UploadError::Secret(
                                uploader.name.clone(),
                                Box::new(error),
                            ));
                        }
                    }
                } else {
                    None
                };
                uploader.send(path, secret.as_deref(), progress)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_expiry_as_hours() {
        #[derive(Deserialize, Serialize)]
        struct Wrap {
            expiry: Expiry,
        }
        let parsed: Wrap = toml::from_str("expiry = \"72h\"").unwrap();
        assert_eq!(parsed.expiry, Expiry::ThreeDays);
        assert_eq!(
            toml::to_string(&Wrap {
                expiry: Expiry::Hour
            })
            .unwrap(),
            "expiry = \"1h\"\n"
        );
        assert!(toml::from_str::<Wrap>("expiry = \"1w\"").is_err());
    }
}
