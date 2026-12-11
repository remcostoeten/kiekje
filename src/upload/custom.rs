use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use super::body::{self, FilePart, Progress};
use super::http::{self, Method};
use super::{UploadError, Uploaded};

pub const EXTENSION: &str = "sxcu";
const SECRET: &str = "{secret}";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Uploader {
    pub name: String,
    method: Method,
    url: String,
    parameters: BTreeMap<String, String>,
    headers: BTreeMap<String, String>,
    body: BodyKind,
    arguments: BTreeMap<String, String>,
    file_field: String,
    link: String,
    deletion: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BodyKind {
    Multipart,
    Binary,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct File {
    #[serde(default)]
    request_method: Option<String>,
    #[serde(rename = "RequestURL")]
    request_url: String,
    #[serde(default)]
    parameters: BTreeMap<String, Value>,
    #[serde(default)]
    headers: BTreeMap<String, Value>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    arguments: BTreeMap<String, Value>,
    #[serde(default)]
    file_form_name: Option<String>,
    #[serde(rename = "URL", default)]
    url: Option<String>,
    #[serde(rename = "DeletionURL", default)]
    deletion_url: Option<String>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum UploaderError {
    #[error("{0}")]
    Unreadable(String),
    #[error("{0} is not a valid uploader name; use lowercase letters, digits, - and _")]
    Name(String),
    #[error("the request method {0} is not supported")]
    Method(String),
    #[error("the body type {0} is not supported; use MultipartFormData or Binary")]
    Body(String),
    #[error("RequestURL must start with https:// or http://")]
    Url,
    #[error("a multipart upload needs FileFormName")]
    FileField,
    #[error("{0} uses a syntax Kiekje does not read; use {{json:path}} or {{response}}")]
    Syntax(String),
    #[error("could not write {0}: {1}")]
    Write(String, String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub name: String,
    pub path: PathBuf,
    pub token: TokenPlace,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenPlace {
    None,
    Keyring(String),
    File(String),
}

/// Returns whether `name` can name an uploader file: lowercase letters, digits, `-` and `_`.
///
/// # Examples
///
/// ```ignore
/// assert!(custom::valid_name("my-host"));
/// ```
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Returns the path of the uploader called `name` in `dir`.
///
/// # Examples
///
/// ```ignore
/// let path = custom::path(&config::uploaders_dir(), "mine");
/// ```
pub fn path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.{EXTENSION}"))
}

/// Lists the names of the uploader files in `dir`, sorted.
///
/// # Examples
///
/// ```ignore
/// let names = custom::names(&config::uploaders_dir());
/// ```
pub fn names(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == EXTENSION))
        .filter_map(|path| path.file_stem()?.to_str().map(str::to_owned))
        .filter(|name| valid_name(name))
        .collect();
    names.sort();
    names
}

/// Turns a file stem such as `My Host` into an uploader name such as `my-host`.
///
/// # Examples
///
/// ```ignore
/// assert_eq!(custom::name_from("Zipline (home)"), "zipline-home");
/// ```
pub fn name_from(stem: &str) -> String {
    let mut name = String::new();
    for c in stem.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
            name.push(c);
        } else if !name.ends_with('-') {
            name.push('-');
        }
    }
    name.trim_matches('-').chars().take(64).collect()
}

/// Checks a `.sxcu` file, moves a literal token in its headers into the keyring through
/// `store`, and writes it to `dir` as `<name>.sxcu`, replacing an older one.
///
/// When `store` fails the token stays in the file, which is then readable by the owner only.
///
/// # Examples
///
/// ```ignore
/// let imported = custom::import(&text, "mine", &config::uploaders_dir(), secret::store)?;
/// ```
pub fn import<E: std::fmt::Display>(
    text: &str,
    name: &str,
    dir: &Path,
    store: impl FnOnce(&str, &str) -> Result<(), E>,
) -> Result<Imported, UploaderError> {
    if !valid_name(name) || name == super::LITTERBOX {
        return Err(UploaderError::Name(name.to_owned()));
    }
    let text = text.trim_start_matches('\u{feff}');
    Uploader::parse(name, text)?;
    let mut json: Value = serde_json::from_str(text)
        .map_err(|error| UploaderError::Unreadable(format!("not a .sxcu file: {error}")))?;
    let mut token = TokenPlace::None;
    let header = json
        .get("Headers")
        .and_then(Value::as_object)
        .and_then(token_header);
    if let Some((key, value)) = header {
        token = match store(name, &value) {
            Ok(()) => {
                if let Some(headers) = json.get_mut("Headers").and_then(Value::as_object_mut) {
                    headers.insert(key.clone(), Value::String(SECRET.to_owned()));
                }
                TokenPlace::Keyring(key)
            }
            Err(error) => {
                warn!("the token for {name} stays in its file: {error}");
                TokenPlace::File(key)
            }
        };
    }
    let path = path(dir, name);
    let written = serde_json::to_string_pretty(&json)
        .map_err(|error| error.to_string())
        .and_then(|text| {
            crate::storage::write_atomic(&path, text.as_bytes()).map_err(|error| error.to_string())
        });
    written.map_err(|error| UploaderError::Write(path.display().to_string(), error))?;
    if matches!(token, TokenPlace::File(_)) {
        owner_only(&path)
            .map_err(|error| UploaderError::Write(path.display().to_string(), error.to_string()))?;
    }
    Ok(Imported {
        name: name.to_owned(),
        path,
        token,
    })
}

fn token_header(headers: &serde_json::Map<String, Value>) -> Option<(String, String)> {
    let mut found = headers.iter().filter_map(|(key, value)| {
        let value = value.as_str()?;
        let lower = key.to_ascii_lowercase();
        let secretive = lower == "authorization"
            || ["token", "key", "secret", "password"]
                .iter()
                .any(|word| lower.contains(word));
        (secretive && !value.is_empty() && !value.contains(SECRET))
            .then(|| (key.clone(), value.to_owned()))
    });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

#[cfg(unix)]
fn owner_only(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn owner_only(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

impl Uploader {
    /// Reads the uploader called `name` from `dir`.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let uploader = Uploader::load(&config::uploaders_dir(), "mine")?;
    /// ```
    pub fn load(dir: &Path, name: &str) -> Result<Self, UploaderError> {
        if !valid_name(name) {
            return Err(UploaderError::Name(name.to_owned()));
        }
        let path = path(dir, name);
        let text = fs::read_to_string(&path).map_err(|error| {
            UploaderError::Unreadable(format!("could not read {}: {error}", path.display()))
        })?;
        Self::parse(name, &text)
    }

    /// Parses the JSON of a `.sxcu` file.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let uploader = Uploader::parse("mine", &text)?;
    /// ```
    pub fn parse(name: &str, text: &str) -> Result<Self, UploaderError> {
        let text = text.trim_start_matches('\u{feff}');
        let file: File = serde_json::from_str(text)
            .map_err(|error| UploaderError::Unreadable(format!("not a .sxcu file: {error}")))?;
        let method = match file
            .request_method
            .as_deref()
            .unwrap_or("POST")
            .to_ascii_uppercase()
            .as_str()
        {
            "POST" => Method::Post,
            "PUT" => Method::Put,
            "PATCH" => Method::Patch,
            other => return Err(UploaderError::Method(other.to_owned())),
        };
        let body = match file.body.as_deref().unwrap_or("MultipartFormData") {
            "MultipartFormData" => BodyKind::Multipart,
            "Binary" => BodyKind::Binary,
            other => return Err(UploaderError::Body(other.to_owned())),
        };
        if !(file.request_url.starts_with("https://") || file.request_url.starts_with("http://")) {
            return Err(UploaderError::Url);
        }
        let file_field = file.file_form_name.unwrap_or_default();
        if body == BodyKind::Multipart && file_field.is_empty() {
            return Err(UploaderError::FileField);
        }
        let link = file.url.unwrap_or_else(|| "{response}".to_owned());
        check_syntax(&link)?;
        if let Some(deletion) = &file.deletion_url {
            check_syntax(deletion)?;
        }
        Ok(Self {
            name: name.to_owned(),
            method,
            url: file.request_url,
            parameters: strings(file.parameters),
            headers: strings(file.headers),
            body,
            arguments: strings(file.arguments),
            file_field,
            link,
            deletion: file.deletion_url.filter(|url| !url.is_empty()),
        })
    }

    /// Returns the host the uploader sends to, such as `i.example.dev`.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let host = uploader.host();
    /// ```
    pub fn host(&self) -> String {
        let rest = self
            .url
            .split_once("://")
            .map_or(self.url.as_str(), |(_, rest)| rest);
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        rest[..end].to_owned()
    }

    /// Returns whether a header uses `{secret}`, the token kept in the keyring.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// if uploader.needs_secret() { secret::read(&uploader.name)?; }
    /// ```
    pub fn needs_secret(&self) -> bool {
        self.url.contains(SECRET)
            || self
                .headers
                .values()
                .chain(self.parameters.values())
                .chain(self.arguments.values())
                .any(|value| value.contains(SECRET))
    }

    pub(super) fn deletes(&self) -> bool {
        self.deletion.is_some()
    }

    pub(super) fn send(
        &self,
        path: &Path,
        secret: Option<&str>,
        progress: Progress,
    ) -> Result<Uploaded, UploadError> {
        let fill = |value: &str| fill(value, path, secret);
        let mut url = fill(&self.url);
        if !self.parameters.is_empty() {
            let query: Vec<String> = self
                .parameters
                .iter()
                .map(|(name, value)| format!("{}={}", encode(name), encode(&fill(value))))
                .collect();
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&query.join("&"));
        }
        let headers: Vec<(String, String)> = self
            .headers
            .iter()
            .filter(|(name, _)| !name.eq_ignore_ascii_case("content-length"))
            .map(|(name, value)| (name.clone(), fill(value)))
            .collect();
        let mut request = match self.body {
            BodyKind::Multipart => {
                let arguments: Vec<(String, String)> = self
                    .arguments
                    .iter()
                    .map(|(name, value)| (name.clone(), fill(value)))
                    .collect();
                let fields: Vec<(&str, &str)> = arguments
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.as_str()))
                    .collect();
                body::multipart(
                    &fields,
                    FilePart {
                        field: &self.file_field,
                        path,
                    },
                    progress,
                )?
            }
            BodyKind::Binary => body::raw(path, progress)?,
        };
        let headers: Vec<(String, String)> = headers
            .into_iter()
            .filter(|(name, _)| {
                self.body == BodyKind::Binary || !name.eq_ignore_ascii_case("content-type")
            })
            .collect();
        let reply = http::send(self.method, &url, &headers, &mut request)?;
        let link = read(&self.link, &reply).ok_or(UploadError::NoLink)?;
        if !(link.starts_with("https://") || link.starts_with("http://")) {
            return Err(UploadError::NoLink);
        }
        Ok(Uploaded {
            link,
            expires: None,
            deletion: self
                .deletion
                .as_deref()
                .and_then(|template| read(template, &reply)),
        })
    }
}

fn strings(map: BTreeMap<String, Value>) -> BTreeMap<String, String> {
    map.into_iter()
        .map(|(name, value)| {
            let value = match value {
                Value::String(text) => text,
                other => other.to_string(),
            };
            (name, value)
        })
        .collect()
}

fn fill(value: &str, path: &Path, secret: Option<&str>) -> String {
    let name = format!("capture.{}", body::extension(path));
    let value = value.replace("{filename}", &name);
    match secret {
        Some(secret) => value.replace(SECRET, secret),
        None => value,
    }
}

fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn check_syntax(template: &str) -> Result<(), UploaderError> {
    let mut rest = template;
    while let Some(start) = rest.find(['{', '$']) {
        let open = rest.as_bytes()[start];
        let close = if open == b'{' { '}' } else { '$' };
        let after = &rest[start + 1..];
        let Some(end) = after.find(close) else {
            break;
        };
        let token = &after[..end];
        let known = token == "response" || token.starts_with("json:");
        if !known && (open == b'{' || token.contains(':') || token == "response") {
            return Err(UploaderError::Syntax(format!(
                "{open}{token}{close}",
                open = char::from(open)
            )));
        }
        rest = &after[end + 1..];
    }
    Ok(())
}

fn read(template: &str, reply: &str) -> Option<String> {
    let json: Option<Value> = serde_json::from_str(reply).ok();
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find(['{', '$']) {
        let open = rest.as_bytes()[start];
        let close = if open == b'{' { '}' } else { '$' };
        let after = &rest[start + 1..];
        let Some(end) = after.find(close) else {
            break;
        };
        let token = &after[..end];
        let value = if token == "response" {
            Some(reply.trim().to_owned())
        } else if let Some(path) = token.strip_prefix("json:") {
            json.as_ref().and_then(|json| lookup(json, path))
        } else {
            None
        };
        out.push_str(&rest[..start]);
        match value {
            Some(value) => out.push_str(&value),
            None if open == b'$' => {
                out.push('$');
                rest = after;
                continue;
            }
            None => return None,
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    let out = out.trim().to_owned();
    (!out.is_empty() && !out.contains(char::is_whitespace)).then_some(out)
}

fn lookup(json: &Value, path: &str) -> Option<String> {
    let mut pointer = String::new();
    for part in path.split('.') {
        let (key, indices) = part
            .split_once('[')
            .map_or((part, ""), |(key, rest)| (key, rest));
        if !key.is_empty() {
            pointer.push('/');
            pointer.push_str(&key.replace('~', "~0").replace('/', "~1"));
        }
        for index in indices.split('[') {
            let index = index.trim_end_matches(']');
            if !index.is_empty() {
                pointer.push('/');
                pointer.push_str(index);
            }
        }
    }
    match json.pointer(&pointer)? {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::upload::test_server;

    const ZIPLINE: &str = r#"{
      "Version": "15.0.0",
      "Name": "Zipline",
      "DestinationType": "ImageUploader, TextUploader, FileUploader",
      "RequestMethod": "POST",
      "RequestURL": "https://zipline.example.com/api/upload",
      "Headers": { "Authorization": "{secret}", "Format": "random" },
      "Body": "MultipartFormData",
      "FileFormName": "file",
      "URL": "{json:files[0]}"
    }"#;

    #[test]
    fn reads_a_zipline_file() {
        let uploader = Uploader::parse("zipline", ZIPLINE).unwrap();
        assert_eq!(uploader.host(), "zipline.example.com");
        assert_eq!(uploader.method, Method::Post);
        assert_eq!(uploader.body, BodyKind::Multipart);
        assert_eq!(uploader.file_field, "file");
        assert!(uploader.needs_secret());
    }

    #[test]
    fn rejects_what_it_cannot_send() {
        let base = r#""RequestURL": "https://x.dev/", "FileFormName": "f""#;
        assert_eq!(
            Uploader::parse("a", &format!(r#"{{{base}, "RequestMethod": "GET"}}"#)),
            Err(UploaderError::Method("GET".into()))
        );
        assert_eq!(
            Uploader::parse("a", &format!(r#"{{{base}, "Body": "JSON"}}"#)),
            Err(UploaderError::Body("JSON".into()))
        );
        assert_eq!(
            Uploader::parse("a", r#"{"RequestURL": "ftp://x.dev/"}"#),
            Err(UploaderError::Url)
        );
        assert_eq!(
            Uploader::parse("a", r#"{"RequestURL": "https://x.dev/"}"#),
            Err(UploaderError::FileField)
        );
        assert!(matches!(
            Uploader::parse("a", &format!(r#"{{{base}, "URL": "{{regex:(.*)|1}}"}}"#)),
            Err(UploaderError::Syntax(_))
        ));
    }

    #[test]
    fn reads_links_from_json_and_plain_replies() {
        let reply =
            r#"{"files": [{"url": "https://h.dev/a.png"}], "id": 7, "del": "https://h.dev/d/7"}"#;
        assert_eq!(
            read("{json:files[0].url}", reply).as_deref(),
            Some("https://h.dev/a.png")
        );
        assert_eq!(
            read("https://h.dev/{json:id}.png", reply).as_deref(),
            Some("https://h.dev/7.png")
        );
        assert_eq!(
            read("$json:del$", reply).as_deref(),
            Some("https://h.dev/d/7")
        );
        assert_eq!(
            read("{response}", "https://h.dev/b.png\n").as_deref(),
            Some("https://h.dev/b.png")
        );
        assert_eq!(read("{json:missing}", reply), None);
        assert_eq!(read("{response}", "Something went wrong"), None);
    }

    #[test]
    fn imports_a_file_and_moves_its_token_to_the_keyring() {
        let dir = test_server::file("x", b"").with_file_name("uploaders-keyring");
        let text = ZIPLINE.replace("{secret}", "abc123");
        let mut stored = None;
        let imported = import(&text, "zipline", &dir, |name: &str, token: &str| {
            stored = Some((name.to_owned(), token.to_owned()));
            Ok::<(), String>(())
        })
        .unwrap();
        assert_eq!(stored, Some(("zipline".into(), "abc123".into())));
        assert_eq!(imported.token, TokenPlace::Keyring("Authorization".into()));
        let written = fs::read_to_string(&imported.path).unwrap();
        assert!(!written.contains("abc123"));
        assert!(Uploader::load(&dir, "zipline").unwrap().needs_secret());
        assert_eq!(names(&dir), ["zipline"]);
    }

    #[test]
    fn keeps_the_token_in_an_owner_only_file_without_a_keyring() {
        let dir = test_server::file("x", b"").with_file_name("uploaders-file");
        let text = ZIPLINE.replace("{secret}", "abc123");
        let imported =
            import(&text, "zipline", &dir, |_: &str, _: &str| Err("no keyring")).unwrap();
        assert_eq!(imported.token, TokenPlace::File("Authorization".into()));
        assert!(
            fs::read_to_string(&imported.path)
                .unwrap()
                .contains("abc123")
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&imported.path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn refuses_to_import_as_litterbox_or_a_bad_name() {
        let dir = std::env::temp_dir();
        let ok = |_: &str, _: &str| Ok::<(), String>(());
        assert!(matches!(
            import(ZIPLINE, "litterbox", &dir, ok),
            Err(UploaderError::Name(_))
        ));
        assert!(matches!(
            import(ZIPLINE, "a/b", &dir, ok),
            Err(UploaderError::Name(_))
        ));
        assert_eq!(name_from("Zipline (home)"), "zipline-home");
        assert_eq!(name_from("  my_host.sxcu "), "my_host-sxcu");
    }

    #[test]
    fn checks_names() {
        assert!(valid_name("my-host_2"));
        assert!(!valid_name("My host"));
        assert!(!valid_name("../x"));
        assert!(!valid_name(""));
    }

    #[test]
    fn uploads_a_multipart_form_to_a_local_server() {
        let (base, request) = test_server::reply(r#"{"files": ["https://h.dev/up.png"]}"#);
        let text = ZIPLINE.replace("https://zipline.example.com", &base);
        let uploader = Uploader::parse("zipline", &text).unwrap();
        let path = test_server::file("Private name.png", b"PIXELS");
        let mut progress = |_, _| {};
        let uploaded = uploader
            .send(&path, Some("token-1"), &mut progress)
            .unwrap();
        assert_eq!(uploaded.link, "https://h.dev/up.png");
        let request = String::from_utf8(request.recv().unwrap()).unwrap();
        assert!(request.starts_with("POST /api/upload HTTP/1.1\r\n"));
        let lower = request.to_ascii_lowercase();
        assert!(lower.contains("\r\nauthorization: token-1\r\n"));
        assert!(lower.contains("\r\ncontent-type: multipart/form-data; boundary="));
        assert!(request.contains("filename=\"capture.png\""));
        assert!(!request.contains("Private name"));
        assert!(request.contains("\r\n\r\nPIXELS\r\n"));
    }

    #[test]
    fn uploads_a_binary_body_with_query_parameters() {
        let (base, request) = test_server::reply("https://h.dev/v.webm");
        let text = format!(
            r#"{{"RequestMethod": "PUT", "RequestURL": "{base}/put", "Body": "Binary",
                "Parameters": {{"name": "{{filename}}", "key": "a b"}}}}"#
        );
        let uploader = Uploader::parse("raw", &text).unwrap();
        let path = test_server::file("clip.webm", b"VIDEO");
        let mut progress = |_, _| {};
        let uploaded = uploader.send(&path, None, &mut progress).unwrap();
        assert_eq!(uploaded.link, "https://h.dev/v.webm");
        let request = String::from_utf8(request.recv().unwrap()).unwrap();
        assert!(request.starts_with("PUT /put?key=a%20b&name=capture.webm HTTP/1.1\r\n"));
        assert!(
            request
                .to_ascii_lowercase()
                .contains("\r\ncontent-length: 5\r\n")
        );
        assert!(request.ends_with("\r\n\r\nVIDEO"));
    }

    #[test]
    fn refuses_a_reply_without_a_link() {
        let (base, _request) = test_server::reply("Something went wrong");
        let text = format!(r#"{{"RequestURL": "{base}/", "Body": "Binary"}}"#);
        let uploader = Uploader::parse("raw", &text).unwrap();
        let path = test_server::file("a.png", b"X");
        let mut progress = |_, _| {};
        assert!(matches!(
            uploader.send(&path, None, &mut progress),
            Err(UploadError::NoLink)
        ));
    }
}
