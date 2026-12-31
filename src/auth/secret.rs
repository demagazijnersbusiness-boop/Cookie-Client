//! Refresh tokens live in the OS credential store (Windows Credential Manager).
//! Windows limits one entry's size, so long tokens are split into parts.

use keyring::{Entry, Error};

const SERVICE: &str = "CookieClient";
const PART: usize = 1000;

fn entry(uuid: &str, part: usize) -> Result<Entry, String> {
    Entry::new(SERVICE, &format!("{uuid}-{part}"))
        .map_err(|e| format!("Secure storage is not available: {e}"))
}

pub fn save_token(uuid: &str, token: &str) -> Result<(), String> {
    forget_token(uuid)?;
    for (index, chunk) in token.as_bytes().chunks(PART).enumerate() {
        let text = std::str::from_utf8(chunk).map_err(|_| "onverwacht token".to_owned())?;
        entry(uuid, index)?
            .set_password(text)
            .map_err(|e| format!("Cannot store the token securely: {e}"))?;
    }
    Ok(())
}

pub fn load_token(uuid: &str) -> Result<String, String> {
    let mut token = String::new();
    for index in 0.. {
        match entry(uuid, index)?.get_password() {
            Ok(part) => token.push_str(&part),
            Err(Error::NoEntry) => break,
            Err(e) => return Err(format!("Cannot read the saved sign-in: {e}")),
        }
    }
    if token.is_empty() {
        return Err("Your sign-in expired. Sign in again under Accounts.".into());
    }
    Ok(token)
}

pub fn forget_token(uuid: &str) -> Result<(), String> {
    for index in 0.. {
        match entry(uuid, index)?.delete_credential() {
            Ok(()) => {}
            Err(Error::NoEntry) => break,
            Err(e) => return Err(format!("Cannot remove the token: {e}")),
        }
    }
    Ok(())
}
