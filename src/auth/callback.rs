//! PKCE values and the one-shot localhost web server for the redirect.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

const TIMEOUT: Duration = Duration::from_secs(300);

pub fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| format!("no secure random numbers: {e}"))?;
    Ok(base64url(&bytes))
}

pub fn challenge(verifier: &str) -> String {
    base64url(&Sha256::digest(verifier.as_bytes()))
}

fn base64url(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    let (mut buffer, mut bits) = (0u32, 0);
    for byte in data {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 6 {
            bits -= 6;
            out.push(TABLE[(buffer >> bits & 63) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(TABLE[(buffer << (6 - bits) & 63) as usize] as char);
    }
    out
}

pub fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub struct Server {
    listeners: Vec<TcpListener>,
    port: u16,
}

impl Server {
    /// `localhost` can resolve to IPv4 or IPv6, so listen on both.
    pub fn bind() -> Result<Self, String> {
        let fail = |e| format!("Cannot open a local port: {e}");
        let v4 = TcpListener::bind("127.0.0.1:0").map_err(fail)?;
        let port = v4.local_addr().map_err(fail)?.port();
        let mut listeners = vec![v4];
        listeners.extend(TcpListener::bind(("::1", port)));
        for listener in &listeners {
            listener.set_nonblocking(true).map_err(fail)?;
        }
        Ok(Self { listeners, port })
    }

    pub fn redirect_uri(&self) -> String {
        format!("http://localhost:{}", self.port)
    }

    pub fn wait_for_code(&self, state: &str) -> Result<String, String> {
        let start = Instant::now();
        while start.elapsed() < TIMEOUT {
            for listener in &self.listeners {
                if let Ok((stream, _)) = listener.accept()
                    && let Some(result) = handle(stream, state)
                {
                    return result;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err("Sign-in took too long. Please try again.".into())
    }
}

/// Returns `None` for unrelated requests (favicon, wrong state).
fn handle(mut stream: TcpStream, state: &str) -> Option<Result<String, String>> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let mut buffer = [0u8; 8192];
    let mut length = 0;
    while length < buffer.len() && !buffer[..length].contains(&b'\n') {
        match stream.read(&mut buffer[length..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => length += n,
        }
    }
    let result = parse_request(&String::from_utf8_lossy(&buffer[..length]), state);
    let message = match &result {
        Some(Ok(_)) => "Signed in! Go back to Crystal Client.",
        _ => "Sign-in failed. Go back to Crystal Client.",
    };
    let page = format!(
        "<!doctype html><meta charset=utf-8><title>Crystal Client</title>\
         <body style='background:#15100d;color:#f3e6d4;font:20px sans-serif;text-align:center;padding:15vh'>\
         <h1>Crystal Client</h1><p>{message}</p>"
    );
    // The browser may already be gone; the code was received either way.
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    result
}

fn parse_request(request: &str, state: &str) -> Option<Result<String, String>> {
    let target = request.lines().next()?.split(' ').nth(1)?;
    let (_, query) = target.split_once('?')?;
    let get = |key: &str| {
        query
            .split('&')
            .find_map(|p| p.strip_prefix(key)?.strip_prefix('='))
    };
    if get("state")? != state {
        return None;
    }
    Some(match get("code") {
        Some(code) => Ok(code.to_owned()),
        None => Err("Sign-in was cancelled or refused.".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_matches_rfc7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(random_token().unwrap().len(), 43);
    }

    #[test]
    fn redirect_needs_matching_state() {
        assert_eq!(
            parse_request("GET /?code=abc&state=s1 HTTP/1.1", "s1"),
            Some(Ok("abc".into()))
        );
        assert!(parse_request("GET /?code=abc&state=evil HTTP/1.1", "s1").is_none());
        assert!(parse_request("GET /favicon.ico HTTP/1.1", "s1").is_none());
        assert!(
            parse_request("GET /?error=access_denied&state=s1 HTTP/1.1", "s1")
                .unwrap()
                .is_err()
        );
    }
}
