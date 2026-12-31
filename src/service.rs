//! Client for the Crystal server (see server/server.py): cookies, Crystal+, the
//! event pass, codes, friends and badges.

use std::sync::OnceLock;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::Session;
use crate::net;

pub const DEFAULT_URL: &str = match option_env!("COOKIE_SERVER") {
    Some(url) => url,
    None => "http://127.0.0.1:8787",
};

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Reward {
    pub cookies: Option<i64>,
    pub plus_days: Option<i64>,
    pub accent: Option<String>,
}

impl Reward {
    pub fn label(&self) -> Option<String> {
        if let Some(n) = self.cookies {
            Some(format!("{n} crystals"))
        } else if let Some(n) = self.plus_days {
            Some(format!("{n} days Crystal+"))
        } else {
            self.accent.as_ref().map(|a| format!("{a} colour"))
        }
    }
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Tier {
    pub tier: u32,
    pub free: Reward,
    pub plus: Reward,
    pub free_claimed: bool,
    pub plus_claimed: bool,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Pass {
    pub open: bool,
    pub starts: i64,
    pub xp: u32,
    pub xp_per_tier: u32,
    pub tier: u32,
    pub tiers: Vec<Tier>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Me {
    pub name: String,
    /// "owner", "mod" or empty.
    pub role: String,
    pub cookies: i64,
    pub plus: bool,
    pub plus_until: i64,
    pub plus_price: i64,
    pub minutes: u64,
    pub today: u32,
    pub daily_cap: u32,
    pub next_cookie_minutes: u32,
    pub accents: Vec<String>,
    pub pass: Pass,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Announcement {
    pub id: i64,
    pub text: String,
    pub by: String,
    pub role: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Gift {
    pub id: i64,
    pub by: String,
    pub crystals: i64,
    pub plus_days: i64,
}

impl Gift {
    pub fn text(&self) -> String {
        let mut got = Vec::new();
        if self.crystals > 0 {
            got.push(format!("{} crystals", self.crystals));
        }
        if self.plus_days > 0 {
            got.push(format!("{} days of Crystal+", self.plus_days));
        }
        format!("{} gave you {}!", self.by, got.join(" and "))
    }
}

/// What `/v1/news` and the announcement calls answer.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct News {
    pub announcement: Option<Announcement>,
    pub gifts: Vec<Gift>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Friend {
    pub uuid: String,
    pub name: String,
    pub state: String,
    pub online: bool,
    pub server: String,
    pub plus: bool,
}

/// HTTPS everywhere; plain HTTP only for a server on this PC.
pub fn check_url(base: &str) -> Result<&str, String> {
    let base = base.trim().trim_end_matches('/');
    let local = ["http://127.0.0.1", "http://localhost"].iter().any(|p| {
        base.strip_prefix(p)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
    });
    if base.starts_with("https://") || local {
        Ok(base)
    } else {
        Err("The Crystal server address must start with https://".into())
    }
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .max_redirects(0)
            .http_status_as_error(false)
            .build()
            .into()
    })
}

/// `body: None` is a GET.
pub fn call(base: &str, path: &str, token: &str, body: Option<&Value>) -> Result<Value, String> {
    let url = format!("{}{path}", check_url(base)?);
    let auth = format!("Bearer {token}");
    let reply = match body {
        Some(body) => agent()
            .post(&url)
            .header("Authorization", &auth)
            .header("Content-Type", "application/json")
            .send(body.to_string()),
        None => agent().get(&url).header("Authorization", &auth).call(),
    };
    let mut reply = reply.map_err(|_| "The Crystal server cannot be reached".to_owned())?;
    let status = reply.status().as_u16();
    let text = reply.body_mut().read_to_string().unwrap_or_default();
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if status == 200 {
        Ok(value)
    } else {
        Err(value["error"]
            .as_str()
            .map_or_else(|| format!("Crystal server error {status}"), str::to_owned))
    }
}

/// Proves the account through Mojang's "join server" check, so the Cookie
/// server never receives the Minecraft token.
pub fn connect(base: &str, session: &Session) -> Result<(String, Me), String> {
    check_url(base)?;
    let challenge = call(base, "/v1/challenge", "", Some(&json!({})))?;
    let server_id = challenge["serverId"]
        .as_str()
        .filter(|s| (20..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Bad reply from the Crystal server")?
        .to_owned();
    let (status, _) = net::post_json(
        "https://sessionserver.mojang.com/session/minecraft/join",
        &json!({
            "accessToken": session.access_token,
            "selectedProfile": session.profile.uuid.replace('-', ""),
            "serverId": server_id,
        }),
    )?;
    if status != 204 && status != 200 {
        return Err(format!("Mojang session check failed (error {status})"));
    }
    let reply = call(
        base,
        "/v1/auth",
        "",
        Some(&json!({ "name": session.profile.name, "serverId": server_id })),
    )?;
    let token = reply["token"]
        .as_str()
        .ok_or("Bad reply from the Crystal server")?;
    let me = serde_json::from_value(reply["me"].clone()).map_err(|e| e.to_string())?;
    Ok((token.to_owned(), me))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_or_this_pc() {
        assert!(check_url("https://cookies.example.org/").is_ok());
        assert!(check_url("http://127.0.0.1:8787").is_ok());
        assert!(check_url("http://localhost").is_ok());
        for bad in ["http://example.org", "http://localhost.evil.com", "ftp://x"] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
    }
}
