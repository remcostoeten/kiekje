use std::sync::OnceLock;
use std::time::Duration;

use ureq::SendBody;

use super::UploadError;
use super::body::Body;

const USER_AGENT: &str = concat!("kiekje/", env!("CARGO_PKG_VERSION"));
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const REPLY_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_REPLY_BYTES: u64 = 64 * 1024;

static AGENT: OnceLock<ureq::Agent> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

fn agent() -> &'static ureq::Agent {
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_recv_response(Some(REPLY_TIMEOUT))
            .user_agent(USER_AGENT)
            .build()
            .into()
    })
}

/// Sends a request on the shared agent and returns the reply text, up to 64 KB.
///
/// The agent lives for the whole daemon, so connections and TLS sessions carry over between
/// uploads. A reply status of 400 or more is an error.
///
/// # Examples
///
/// ```ignore
/// let reply = http::send(Method::Post, url, &[], Some(&mut body))?;
/// ```
pub fn send(
    method: Method,
    url: &str,
    headers: &[(String, String)],
    body: Option<&mut Body>,
) -> Result<String, UploadError> {
    let agent = agent();
    let mut request = match method {
        Method::Get => agent.get(url).force_send_body(),
        Method::Delete => agent.delete(url).force_send_body(),
        Method::Post => agent.post(url),
        Method::Put => agent.put(url),
        Method::Patch => agent.patch(url),
    };
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let mut response = match body {
        Some(body) => request
            .header("Content-Type", &body.content_type)
            .header("Content-Length", body.len.to_string())
            .send(SendBody::from_reader(body))?,
        None => request.send_empty()?,
    };
    Ok(response
        .body_mut()
        .with_config()
        .limit(MAX_REPLY_BYTES)
        .read_to_string()?)
}
