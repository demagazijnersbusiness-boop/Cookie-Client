//! HTTPS helpers: JSON requests and checksum-verified, parallel downloads.

use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::Value;
use sha1::Sha1;
use sha2::{Digest, Sha512};

const MAX_DOWNLOAD: u64 = 600 * 1024 * 1024;

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_global(Some(Duration::from_secs(600)))
            .https_only(true)
            .http_status_as_error(false)
            .user_agent(concat!("CookieClient/", env!("CARGO_PKG_VERSION")))
            .build()
            .into()
    })
}

/// Only scheme and host: query strings can hold private data.
fn short(url: &str) -> &str {
    url.split('?').next().unwrap_or(url)
}

pub fn bytes(url: &str) -> Result<Vec<u8>, String> {
    let mut response = agent()
        .get(url)
        .call()
        .map_err(|e| format!("No connection to {}: {e}", short(url)))?;
    if !response.status().is_success() {
        return Err(format!(
            "{} returned error {}",
            short(url),
            response.status().as_u16()
        ));
    }
    response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD)
        .read_to_vec()
        .map_err(|e| format!("Download interrupted ({}): {e}", short(url)))
}

pub fn json(url: &str) -> Result<Value, String> {
    serde_json::from_slice(&bytes(url)?)
        .map_err(|e| format!("Unreadable reply from {}: {e}", short(url)))
}

/// GET with a bearer token; returns the status so callers can explain errors.
pub fn get_auth(url: &str, token: &str) -> Result<(u16, Value), String> {
    let response = agent()
        .get(url)
        .header("Authorization", &format!("Bearer {token}"))
        .call();
    read_reply(url, response)
}

pub fn post_json(url: &str, body: &Value) -> Result<(u16, Value), String> {
    let response = agent()
        .post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .send(body.to_string());
    read_reply(url, response)
}

pub fn put_json(url: &str, token: &str, body: &Value) -> Result<(u16, Value), String> {
    let response = agent()
        .put(url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .send(body.to_string());
    read_reply(url, response)
}

/// Raw upload with a bearer token (used for skins).
pub fn post_bytes(url: &str, token: &str, kind: &str, body: &[u8]) -> Result<(u16, Value), String> {
    let response = agent()
        .post(url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", kind)
        .send(body);
    read_reply(url, response)
}

pub fn delete_auth(url: &str, token: &str) -> Result<(u16, Value), String> {
    let response = agent()
        .delete(url)
        .header("Authorization", &format!("Bearer {token}"))
        .call();
    read_reply(url, response)
}

pub fn post_form(url: &str, form: &[(&str, &str)]) -> Result<(u16, Value), String> {
    let response = agent().post(url).send_form(form.iter().copied());
    read_reply(url, response)
}

fn read_reply(
    url: &str,
    response: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<(u16, Value), String> {
    let mut response = response.map_err(|e| format!("No connection to {}: {e}", short(url)))?;
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().unwrap_or_default();
    Ok((status, serde_json::from_str(&text).unwrap_or(Value::Null)))
}

/// Joins a path from a downloaded file list, refusing anything that escapes `base`.
pub fn safe_join(base: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = Path::new(relative);
    let normal = path.components().all(|c| matches!(c, Component::Normal(_)));
    if relative.is_empty() || !normal || relative.contains(['\\', ':']) {
        return Err(format!("Unsafe file path refused: {relative}"));
    }
    Ok(base.join(path))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Hash {
    Sha1(String),
    Sha512(String),
    None,
}

impl Hash {
    pub fn sha1(value: Option<&str>) -> Self {
        value
            .filter(|v| !v.is_empty())
            .map_or(Hash::None, |v| Hash::Sha1(v.to_owned()))
    }

    fn matches(&self, data: &[u8]) -> bool {
        let hex = |d: &[u8]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        match self {
            Hash::Sha1(expected) => hex(&Sha1::digest(data)).eq_ignore_ascii_case(expected),
            Hash::Sha512(expected) => hex(&Sha512::digest(data)).eq_ignore_ascii_case(expected),
            Hash::None => true,
        }
    }

    fn file_matches(&self, path: &Path) -> bool {
        let mut data = Vec::new();
        let read = fs::File::open(path).and_then(|mut f| f.read_to_end(&mut data));
        read.is_ok() && !data.is_empty() && self.matches(&data)
    }
}

#[derive(Clone, Debug)]
pub struct Download {
    pub url: String,
    pub path: PathBuf,
    pub hash: Hash,
}

/// Skips files that are already correct; never leaves a half-written file.
pub fn fetch(item: &Download) -> Result<(), String> {
    if item.hash.file_matches(&item.path) {
        return Ok(());
    }
    let data = bytes(&item.url)?;
    if !item.hash.matches(&data) {
        return Err(format!("Checksum mismatch: {}", short(&item.url)));
    }
    let fail = |e| format!("Cannot write {}: {e}", item.path.display());
    if let Some(parent) = item.path.parent() {
        fs::create_dir_all(parent).map_err(fail)?;
    }
    let part = item.path.with_extension("cookie-part");
    fs::write(&part, data).map_err(fail)?;
    fs::rename(&part, &item.path).map_err(fail)
}

/// Downloads with eight workers and reports how many are done.
pub fn fetch_all(
    items: &[Download],
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<(), String> {
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let failure = std::sync::Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..8.min(items.len()) {
            scope.spawn(|| {
                while failure.lock().is_ok_and(|f| f.is_none()) {
                    let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) else {
                        break;
                    };
                    match fetch(item).or_else(|_| fetch(item)) {
                        Ok(()) => progress(done.fetch_add(1, Ordering::Relaxed) + 1, items.len()),
                        Err(error) => {
                            if let Ok(mut slot) = failure.lock() {
                                slot.get_or_insert(error);
                            }
                        }
                    }
                }
            });
        }
    });
    failure.into_inner().ok().flatten().map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_cannot_escape() {
        let base = Path::new("base");
        assert!(safe_join(base, "a/b.jar").is_ok());
        for bad in ["../x", "a/../../x", "/etc/passwd", "C:\\x", "a\\..\\x", ""] {
            assert!(safe_join(base, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn checksums() {
        assert!(Hash::Sha1("a9993e364706816aba3e25717850c26c9cd0d89d".into()).matches(b"abc"));
        assert!(!Hash::Sha1("00".into()).matches(b"abc"));
    }
}
