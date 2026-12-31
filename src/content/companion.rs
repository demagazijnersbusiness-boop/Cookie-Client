//! The Crystal Client in-game mod: which jar to install and the profile files it reads.

use std::fs;
use std::path::{Path, PathBuf};

use super::{Instance, Loader};
use crate::auth::Profile;

/// The only file name the launcher ever installs or removes for its own mod.
pub const JAR: &str = "cookie-client-mod.jar";

pub fn supported(instance: &Instance) -> bool {
    instance.loader == Loader::Fabric
        && (instance.game_version == "26.4" || instance.game_version.starts_with("26.4."))
}

/// The mod as it was when this launcher was built; empty if it was not built then.
const BUILT_IN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mod.jar"));

/// Writes the built-in mod into `dir` and returns where it is.
pub fn built_in(dir: &Path) -> Option<PathBuf> {
    unpack(BUILT_IN, dir)
}

fn unpack(bytes: &[u8], dir: &Path) -> Option<PathBuf> {
    if bytes.is_empty() {
        return None;
    }
    let path = dir.join(JAR);
    fs::create_dir_all(dir).ok()?;
    fs::write(&path, bytes).ok()?;
    Some(path)
}

/// Looks for the jar the user built: next to the launcher, or in the project folder.
pub fn find_jar(exe: &Path) -> Option<PathBuf> {
    let beside = exe.parent()?;
    let mut places = vec![beside.join(JAR)];
    // A `cargo build` result lives in <project>/target/release.
    if let Some(project) = beside.parent().and_then(Path::parent) {
        places.push(project.join(JAR));
        let libs = project.join("mod").join("build").join("libs");
        let built = fs::read_dir(libs).into_iter().flatten().flatten();
        let mut jars: Vec<PathBuf> = built
            .map(|e| e.path())
            .filter(|p| {
                let name = p.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with("cookie-client-mod-")
                    && name.ends_with(".jar")
                    && !name.ends_with("-sources.jar")
            })
            .collect();
        jars.sort_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok());
        jars.reverse();
        places.extend(jars);
    }
    places.into_iter().find(|p| p.is_file())
}

/// True when an enabled Fabric API jar is present. Without it our mod would
/// stop the game on Fabric's missing-dependency screen.
pub fn has_fabric_api(game_dir: &Path) -> bool {
    fs::read_dir(game_dir.join("mods"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            name.starts_with("fabric-api") && name.ends_with(".jar")
        })
}

/// Puts the mod into an installation, or takes it out when it does not fit.
/// A mod the user disabled stays disabled.
pub fn sync(game_dir: &Path, jar: Option<&Path>, usable: bool) -> Result<(), String> {
    let target = game_dir.join("mods").join(JAR);
    let disabled = game_dir.join("mods").join(format!("{JAR}.disabled"));
    let fail = |e: std::io::Error| format!("Could not update the Crystal mod: {e}");
    if !usable {
        if target.is_file() {
            fs::remove_file(&target).map_err(fail)?;
        }
        return Ok(());
    }
    let Some(jar) = jar else {
        return Ok(()); // Keep whatever is installed.
    };
    if disabled.exists() {
        return Ok(());
    }
    fs::create_dir_all(game_dir.join("mods")).map_err(fail)?;
    fs::copy(jar, target).map_err(fail)?;
    Ok(())
}

/// Tells the mod which Crystal server to use. The token only works there.
pub fn write_service(game_dir: &Path, url: &str, token: Option<&str>) {
    let dir = game_dir.join("config").join("cookieclient");
    let file = dir.join("service.json");
    let written = match token {
        Some(token) => fs::create_dir_all(&dir).and_then(|()| {
            let info = serde_json::json!({ "url": url, "token": token });
            fs::write(&file, info.to_string())
        }),
        None => fs::remove_file(&file),
    };
    if let Err(error) = written
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("service.json: {error}");
    }
}

fn png(data: Option<Vec<u8>>) -> Option<Vec<u8>> {
    data.filter(|d| d.len() <= 1 << 20 && d.starts_with(b"\x89PNG\r\n\x1a\n"))
}

/// Writes name, skin and cape for the in-game profile panel. No tokens.
/// `download` fetches a picture, so tests need no network.
pub fn write_profile(
    game_dir: &Path,
    profile: &Profile,
    download: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<(), String> {
    let dir = game_dir.join("config").join("cookieclient");
    let fail = |e: std::io::Error| format!("Could not save the profile for the Crystal mod: {e}");
    fs::create_dir_all(&dir).map_err(fail)?;

    let previous: Option<serde_json::Value> = fs::read(dir.join("account.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    let same_player = previous.is_some_and(|v| v["name"] == profile.name.as_str());

    let cape = profile.capes.iter().find(|c| c.active).map(|c| &c.url);
    for (file, url) in [("skin.png", profile.skin_url.as_ref()), ("cape.png", cape)] {
        let path = dir.join(file);
        match url.and_then(|u| png(download(u))) {
            Some(data) => fs::write(&path, data).map_err(fail)?,
            // A failed download keeps the cached picture, but never another player's.
            None if url.is_some() && same_player => {}
            None => {
                if path.exists() {
                    fs::remove_file(&path).map_err(fail)?;
                }
            }
        }
    }
    let info = serde_json::json!({ "name": profile.name, "slim": profile.slim });
    fs::write(dir.join("account.json"), info.to_string()).map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Cape;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cookie-mod-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn instance(version: &str, loader: Loader) -> Instance {
        Instance {
            game_version: version.into(),
            loader,
            ..Instance::default()
        }
    }

    #[test]
    fn only_fabric_on_26_4() {
        assert!(supported(&instance("26.4", Loader::Fabric)));
        assert!(supported(&instance("26.4.1", Loader::Fabric)));
        assert!(!supported(&instance("26.40", Loader::Fabric)));
        assert!(!supported(&instance("26.3", Loader::Fabric)));
        assert!(!supported(&instance("26.4", Loader::Vanilla)));
    }

    #[test]
    fn installs_respects_disabled_and_removes() {
        let dir = temp("sync");
        let jar = dir.join("built.jar");
        fs::write(&jar, b"jar").unwrap();
        let target = dir.join("mods").join(JAR);
        sync(&dir, Some(&jar), true).unwrap();
        assert!(target.is_file());
        assert!(!has_fabric_api(&dir));
        fs::write(dir.join("mods/fabric-api-1.jar"), b"x").unwrap();
        assert!(has_fabric_api(&dir));
        sync(&dir, Some(&jar), false).unwrap();
        assert!(!target.exists());
        assert!(dir.join("mods/fabric-api-1.jar").is_file());
        fs::write(dir.join("mods").join(format!("{JAR}.disabled")), b"off").unwrap();
        sync(&dir, Some(&jar), true).unwrap();
        assert!(!target.exists());
    }

    #[test]
    fn unpacks_the_built_in_mod() {
        let dir = temp("unpack").join("config");
        assert_eq!(unpack(b"", &dir), None);
        let path = unpack(b"jar", &dir).unwrap();
        assert_eq!(fs::read(path).unwrap(), b"jar");
        // Release builds set this: a download without the mod must not be published.
        if std::env::var_os("REQUIRE_MOD").is_some() {
            assert!(BUILT_IN.starts_with(b"PK"), "the mod was not built in");
        }
    }

    #[test]
    fn finds_the_built_jar() {
        let dir = temp("find");
        let exe = dir.join("target/release/cookie.exe");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        assert_eq!(find_jar(&exe), None);
        let libs = dir.join("mod/build/libs");
        fs::create_dir_all(&libs).unwrap();
        fs::write(libs.join("cookie-client-mod-2.1.0-sources.jar"), b"s").unwrap();
        assert_eq!(find_jar(&exe), None);
        fs::write(libs.join("cookie-client-mod-2.1.0.jar"), b"j").unwrap();
        assert_eq!(
            find_jar(&exe),
            Some(libs.join("cookie-client-mod-2.1.0.jar"))
        );
    }

    #[test]
    fn profile_files_never_show_another_player() {
        let dir = temp("profile");
        let config = dir.join("config/cookieclient");
        let picture = |_: &str| Some(b"\x89PNG\r\n\x1a\nrest".to_vec());
        let offline = |_: &str| None;
        let mut profile = Profile {
            name: "Marlon".into(),
            skin_url: Some("https://textures.minecraft.net/texture/a".into()),
            slim: true,
            capes: vec![Cape {
                id: "1".into(),
                name: "c".into(),
                url: "https://textures.minecraft.net/texture/c".into(),
                active: true,
            }],
            ..Profile::default()
        };
        write_profile(&dir, &profile, &picture).unwrap();
        assert!(config.join("skin.png").is_file() && config.join("cape.png").is_file());
        write_profile(&dir, &profile, &offline).unwrap();
        assert!(
            config.join("skin.png").is_file(),
            "cached skin is kept offline"
        );
        profile.name = "Other".into();
        write_profile(&dir, &profile, &offline).unwrap();
        assert!(!config.join("skin.png").exists() && !config.join("cape.png").exists());
        let info = fs::read_to_string(config.join("account.json")).unwrap();
        assert!(info.contains("Other") && !info.contains("token"));
    }
}
