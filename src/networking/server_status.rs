//! Server list ping: handshake, status request, latency ping.

use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::protocol::*;

const TIMEOUT: Duration = Duration::from_secs(5);
const DEFAULT_PORT: u16 = 25565;

#[derive(Debug)]
pub struct ServerStatus {
    pub version: String,
    pub online: i64,
    pub max: i64,
    pub motd: String,
    pub latency: Duration,
    pub icon: Option<egui::ColorImage>,
}

/// Accepts `host`, `host:port`, `[ipv6]:port` and bare IPv6.
pub fn parse_address(address: &str) -> io::Result<(String, u16)> {
    let bad = || invalid("Invalid server address");
    if address.is_empty() || address.len() > 255 || address.contains(char::is_whitespace) {
        return Err(bad());
    }
    let (host, port) = if let Some(rest) = address.strip_prefix('[') {
        let (host, tail) = rest.split_once(']').ok_or_else(bad)?;
        match tail {
            "" => (host, None),
            _ => (host, Some(tail.strip_prefix(':').ok_or_else(bad)?)),
        }
    } else {
        match address.split_once(':') {
            Some((host, port)) if !port.contains(':') => (host, Some(port)),
            _ => (address, None),
        }
    };
    let port = match port {
        Some(text) => text.parse().ok().filter(|p| *p != 0).ok_or_else(bad)?,
        None => DEFAULT_PORT,
    };
    if host.is_empty() {
        return Err(bad());
    }
    Ok((host.to_owned(), port))
}

pub fn ping(address: &str) -> io::Result<ServerStatus> {
    let (host, port) = parse_address(address)?;
    let mut stream = connect(&host, port)?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.set_nodelay(true)?;
    query(&mut stream, &host, port)
}

fn connect(host: &str, port: u16) -> io::Result<TcpStream> {
    let mut last = invalid("Server not found");
    for target in (host, port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&target, TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(error) => last = error,
        }
    }
    Err(last)
}

fn query(stream: &mut (impl Read + Write), host: &str, port: u16) -> io::Result<ServerStatus> {
    let mut handshake = Vec::new();
    write_var_int(&mut handshake, -1); // -1: "just asking", works for any version
    write_string(&mut handshake, host);
    handshake.extend_from_slice(&port.to_be_bytes());
    write_var_int(&mut handshake, 1); // next state: status
    write_packet(stream, 0x00, &handshake)?;
    write_packet(stream, 0x00, &[])?;

    let started = Instant::now();
    let (id, body) = read_packet(stream)?;
    if id != 0x00 {
        return Err(invalid("unexpected reply from the server"));
    }
    let mut status = parse_status(&read_string(&mut body.as_slice())?)?;
    status.latency = started.elapsed();

    // Some servers close instead of answering the ping; keep the first estimate then.
    let token = 0x00C0_0C1E_u64.to_be_bytes();
    let pinged = Instant::now();
    if write_packet(stream, 0x01, &token).is_ok()
        && let Ok((0x01, reply)) = read_packet(stream)
        && reply == token
    {
        status.latency = pinged.elapsed();
    }
    Ok(status)
}

fn parse_status(json: &str) -> io::Result<ServerStatus> {
    let value: Value = serde_json::from_str(json).map_err(|_| invalid("ongeldige status"))?;
    let mut motd = String::new();
    flatten_text(&value["description"], &mut motd, 0);
    Ok(ServerStatus {
        version: value["version"]["name"]
            .as_str()
            .unwrap_or("onbekend")
            .to_owned(),
        online: value["players"]["online"].as_i64().unwrap_or(0),
        max: value["players"]["max"].as_i64().unwrap_or(0),
        motd: strip_codes(&motd),
        latency: Duration::ZERO,
        icon: value["favicon"].as_str().and_then(decode_icon),
    })
}

/// MOTD is either a string or a tree of text components.
fn flatten_text(value: &Value, out: &mut String, depth: u8) {
    if depth > 16 || out.len() > 512 {
        return;
    }
    match value {
        Value::String(text) => out.push_str(text),
        Value::Array(parts) => parts.iter().for_each(|p| flatten_text(p, out, depth + 1)),
        Value::Object(map) => {
            for key in ["text", "extra"] {
                if let Some(part) = map.get(key) {
                    flatten_text(part, out, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// Removes `§x` colour codes.
fn strip_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// Server icons are 64x64 PNGs in a base64 data URL.
fn decode_icon(url: &str) -> Option<egui::ColorImage> {
    let data = url.strip_prefix("data:image/png;base64,")?;
    if data.len() > 64 * 1024 {
        return None;
    }
    let bytes = decode_base64(data)?;
    // Check the size in the PNG header before decoding any pixels.
    let size = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if size(16)? != 64 || size(20)? != 64 {
        return None;
    }
    let image = image::load_from_memory(&bytes).ok()?.into_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [64, 64],
        image.as_raw(),
    ))
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut buffer, mut bits) = (0u32, 0);
    for c in text.bytes() {
        let digit = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' => continue,
            _ => return None,
        };
        buffer = (buffer << 6) | u32::from(digit);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn addresses() {
        assert_eq!(parse_address("mc.example.org").unwrap().1, 25565);
        assert_eq!(parse_address("localhost:1234").unwrap().1, 1234);
        assert_eq!(parse_address("[::1]:80").unwrap(), ("::1".into(), 80));
        assert_eq!(parse_address("::1").unwrap(), ("::1".into(), 25565));
        for bad in ["", " ", ":5", "host:0", "host:99999", "[::1"] {
            assert!(parse_address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn base64_and_colour_codes() {
        assert_eq!(decode_base64("Y29va2ll").unwrap(), b"cookie");
        assert_eq!(strip_codes("§aHallo §lwereld"), "Hallo wereld");
    }

    /// Talks to a tiny local server over real TCP.
    #[test]
    fn ping_over_tcp() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            read_packet(&mut socket).unwrap();
            read_packet(&mut socket).unwrap();
            let json = r#"{"version":{"name":"Test"},"players":{"online":3,"max":20},
                "description":{"text":"Koek","extra":[{"text":"je"}]}}"#;
            let mut body = Vec::new();
            write_string(&mut body, json);
            write_packet(&mut socket, 0, &body).unwrap();
            let (id, token) = read_packet(&mut socket).unwrap();
            write_packet(&mut socket, id, &token).unwrap();
        });
        let status = ping(&format!("127.0.0.1:{port}")).unwrap();
        server.join().unwrap();
        assert_eq!((status.online, status.max), (3, 20));
        assert_eq!(
            (status.version.as_str(), status.motd.as_str()),
            ("Test", "Koekje")
        );
    }
}
