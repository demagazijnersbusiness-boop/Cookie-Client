//! Microsoft sign-in (OAuth 2.0 + PKCE in the system browser), then
//! Xbox Live, XSTS and Minecraft Services. Public client: no secret,
//! and the password is only ever typed on Microsoft's own page.

mod callback;
mod secret;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::net;

pub use secret::{forget_token, load_token, save_token};

pub const CLIENT_ID: &str = "c204ef22-9744-463e-8fcb-39566346564d";
const AUTHORITY: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const SCOPE: &str = "XboxLive.signin offline_access";
const MINECRAFT: &str = "https://api.minecraftservices.com";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Cape {
    pub id: String,
    pub name: String,
    pub url: String,
    pub active: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Profile {
    pub uuid: String,
    pub name: String,
    pub skin_url: Option<String>,
    pub slim: bool,
    pub capes: Vec<Cape>,
}

/// A signed-in session. Tokens stay in memory; only the refresh token is stored.
pub struct Session {
    pub profile: Profile,
    pub access_token: String,
}

/// Opens the browser and waits (max. 5 minutes) for Microsoft to call back.
pub fn login(status: &dyn Fn(&str)) -> Result<Session, String> {
    let verifier = callback::random_token()?;
    let state = callback::random_token()?;
    let server = callback::Server::bind()?;
    let redirect = server.redirect_uri();
    let url = authorize_url(&redirect, &state, &callback::challenge(&verifier));
    status("Sign in using your browser...");
    open::that_detached(&url).map_err(|e| format!("Cannot open the browser: {e}"))?;
    let code = server.wait_for_code(&state)?;
    status("Checking your Microsoft account...");
    let tokens = token_request(&[
        ("client_id", CLIENT_ID),
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", &redirect),
        ("code_verifier", &verifier),
    ])?;
    finish(tokens, status)
}

/// Signs in silently with a stored refresh token.
pub fn refresh(uuid: &str, status: &dyn Fn(&str)) -> Result<Session, String> {
    let token = load_token(uuid)?;
    let tokens = token_request(&[
        ("client_id", CLIENT_ID),
        ("grant_type", "refresh_token"),
        ("refresh_token", &token),
        ("scope", SCOPE),
    ])?;
    finish(tokens, status)
}

fn authorize_url(redirect: &str, state: &str, challenge: &str) -> String {
    let encode = callback::percent_encode;
    format!(
        "{AUTHORITY}/authorize?client_id={CLIENT_ID}&response_type=code&redirect_uri={}\
         &response_mode=query&scope={}&state={state}&code_challenge={challenge}\
         &code_challenge_method=S256&prompt=select_account",
        encode(redirect),
        encode(SCOPE),
    )
}

struct MicrosoftTokens {
    access: String,
    refresh: String,
}

fn token_request(form: &[(&str, &str)]) -> Result<MicrosoftTokens, String> {
    let (status, body) = net::post_form(&format!("{AUTHORITY}/token"), form)?;
    match (
        body["access_token"].as_str(),
        body["refresh_token"].as_str(),
    ) {
        (Some(access), Some(refresh)) if status == 200 => Ok(MicrosoftTokens {
            access: access.into(),
            refresh: refresh.into(),
        }),
        _ => Err(format!(
            "Microsoft refused the sign-in: {}. Please sign in again.",
            body["error_description"]
                .as_str()
                .and_then(|d| d.lines().next())
                .unwrap_or("unknown error")
        )),
    }
}

fn text(value: &Value, pointer: &str) -> Result<String, String> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "Unexpected reply from the sign-in server".into())
}

fn finish(tokens: MicrosoftTokens, status: &dyn Fn(&str)) -> Result<Session, String> {
    status("Xbox Live...");
    let (code, xbl) = net::post_json(
        "https://user.auth.xboxlive.com/user/authenticate",
        &json!({
            "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com",
                           "RpsTicket": format!("d={}", tokens.access)},
            "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT"
        }),
    )?;
    if code != 200 {
        return Err(format!("Xbox Live sign-in failed (error {code})"));
    }
    let (code, xsts) = net::post_json(
        "https://xsts.auth.xboxlive.com/xsts/authorize",
        &json!({
            "Properties": {"SandboxId": "RETAIL", "UserTokens": [text(&xbl, "/Token")?]},
            "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT"
        }),
    )?;
    if code != 200 {
        return Err(xsts_error(xsts["XErr"].as_u64()));
    }
    let hash = text(&xsts, "/DisplayClaims/xui/0/uhs")?;
    let identity = format!("XBL3.0 x={hash};{}", text(&xsts, "/Token")?);

    status("Minecraft Services...");
    let (code, minecraft) = net::post_json(
        &format!("{MINECRAFT}/authentication/login_with_xbox"),
        &json!({ "identityToken": identity }),
    )?;
    if code == 403 {
        return Err("Mojang refused this app (error 403). Check the app ID approval.".into());
    }
    if code != 200 {
        return Err(format!("Minecraft sign-in failed (error {code})"));
    }
    let access_token = text(&minecraft, "/access_token")?;

    status("Checking ownership and profile...");
    let (code, owned) = net::get_auth(&format!("{MINECRAFT}/entitlements/mcstore"), &access_token)?;
    if code != 200 {
        return Err(format!(
            "Cannot check whether you own Java Edition (error {code})"
        ));
    }
    let (code, raw) = net::get_auth(&format!("{MINECRAFT}/minecraft/profile"), &access_token)?;
    if code == 404 {
        let has_items = owned["items"].as_array().is_some_and(|i| !i.is_empty());
        return Err(if has_items {
            "You have no Java profile name yet. Pick one on minecraft.net first.".into()
        } else {
            "This account does not own Minecraft: Java Edition.".into()
        });
    }
    if code != 200 {
        return Err(format!("Cannot load your profile (error {code})"));
    }
    let profile = parse_profile(&raw)?;
    save_token(&profile.uuid, &tokens.refresh)?;
    Ok(Session {
        profile,
        access_token,
    })
}

fn xsts_error(code: Option<u64>) -> String {
    match code {
        Some(2_148_916_233) => {
            "This Microsoft account has no Xbox profile yet. Create one on xbox.com.".into()
        }
        Some(2_148_916_238) => {
            "This is a child account. A parent has to add it to a Microsoft family.".into()
        }
        Some(2_148_916_235) => "Xbox Live is not available in your country.".into(),
        other => format!("Xbox authorisation refused ({})", other.unwrap_or(0)),
    }
}

/// Checks a skin file: a PNG of 64×64 or 64×32 pixels.
pub fn check_skin(png: &[u8]) -> Result<image::RgbaImage, String> {
    let bad = || "A skin must be a .png of 64x64 (or 64x32) pixels.".to_owned();
    if png.len() > 1 << 20 {
        return Err(bad());
    }
    let picture =
        image::load_from_memory_with_format(png, image::ImageFormat::Png).map_err(|_| bad())?;
    if picture.width() != 64 || !matches!(picture.height(), 32 | 64) {
        return Err(bad());
    }
    Ok(picture.into_rgba8())
}

/// Sets the account's official Minecraft skin.
pub fn upload_skin(access_token: &str, png: &[u8], slim: bool) -> Result<Profile, String> {
    check_skin(png)?;
    const EDGE: &str = "----CookieClientSkin7f3a9c";
    let variant = if slim { "slim" } else { "classic" };
    let mut body = format!(
        "--{EDGE}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{variant}\r\n\
         --{EDGE}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\n\
         Content-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(png);
    body.extend_from_slice(format!("\r\n--{EDGE}--\r\n").as_bytes());
    let url = format!("{MINECRAFT}/minecraft/profile/skins");
    let kind = format!("multipart/form-data; boundary={EDGE}");
    let (code, raw) = net::post_bytes(&url, access_token, &kind, &body)?;
    if code != 200 {
        return Err(format!("Skin upload failed (error {code})"));
    }
    parse_profile(&raw)
}

pub fn reset_skin(access_token: &str) -> Result<Profile, String> {
    let url = format!("{MINECRAFT}/minecraft/profile/skins/active");
    let (code, raw) = net::delete_auth(&url, access_token)?;
    if code != 200 {
        return Err(format!("Could not reset the skin (error {code})"));
    }
    parse_profile(&raw)
}

/// Equips a cape the account already owns (visible to everyone).
pub fn set_cape(access_token: &str, cape_id: &str) -> Result<Profile, String> {
    let url = format!("{MINECRAFT}/minecraft/profile/capes/active");
    let (code, raw) = net::put_json(&url, access_token, &json!({ "capeId": cape_id }))?;
    if code != 200 {
        return Err(format!("Could not set the cape (error {code})"));
    }
    parse_profile(&raw)
}

pub fn parse_profile(raw: &Value) -> Result<Profile, String> {
    let list = |key: &str| raw[key].as_array().cloned().unwrap_or_default();
    let https = |v: &Value| v.as_str().map(|u| u.replacen("http://", "https://", 1));
    let skin = list("skins").into_iter().find(|s| s["state"] == "ACTIVE");
    Ok(Profile {
        uuid: text(raw, "/id")?,
        name: text(raw, "/name")?,
        skin_url: skin.as_ref().and_then(|s| https(&s["url"])),
        slim: skin.is_some_and(|s| s["variant"] == "SLIM"),
        capes: list("capes")
            .iter()
            .filter_map(|c| {
                Some(Cape {
                    id: c["id"].as_str()?.into(),
                    name: c["alias"].as_str().unwrap_or("Cape").into(),
                    url: https(&c["url"])?,
                    active: c["state"] == "ACTIVE",
                })
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authorize_url_uses_pkce_and_no_secret() {
        let url = authorize_url("http://localhost:5000", "abc", "xyz");
        assert!(url.starts_with("https://login.microsoftonline.com/consumers/"));
        assert!(url.contains("redirect_uri=http%3A%2F%2Flocalhost%3A5000"));
        assert!(url.contains("code_challenge_method=S256") && !url.contains("client_secret"));
    }

    #[test]
    fn profile_is_parsed() {
        let raw = json!({"id": "u1", "name": "Koek", "skins": [{"state": "ACTIVE", "variant": "SLIM",
            "url": "http://textures.minecraft.net/x"}], "capes": []});
        let profile = parse_profile(&raw).unwrap();
        assert!(profile.slim);
        assert_eq!(
            profile.skin_url.unwrap(),
            "https://textures.minecraft.net/x"
        );
        assert!(parse_profile(&json!({})).is_err());
    }
}
