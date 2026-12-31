//! Modrinth modpacks (`.mrpack`): a zip with a file list and config overrides.

use std::fs;
use std::io::Read;
use std::path::Path;

use serde_json::Value;

use super::{Instance, Loader};
use crate::net::{self, Download, Hash, safe_join};

/// Downloads may only come from the hosts the mrpack format allows.
const HOSTS: [&str; 4] = [
    "https://cdn.modrinth.com/",
    "https://github.com/",
    "https://raw.githubusercontent.com/",
    "https://gitlab.com/",
];

/// Reads what the pack needs, without installing anything yet.
pub fn inspect(pack: &Path) -> Result<Instance, String> {
    let index = read_index(pack)?;
    let needs = &index["dependencies"];
    let loader = if needs["fabric-loader"].is_string() {
        Loader::Fabric
    } else if needs["quilt-loader"].is_string() {
        Loader::Quilt
    } else if needs["forge"].is_string() || needs["neoforge"].is_string() {
        return Err("This modpack uses Forge/NeoForge, which is not supported yet.".into());
    } else {
        Loader::Vanilla
    };
    Ok(Instance {
        name: index["name"].as_str().unwrap_or("Modpack").into(),
        game_version: needs["minecraft"]
            .as_str()
            .ok_or("Modpack names no Minecraft version")?
            .into(),
        loader,
        ..Default::default()
    })
}

fn read_index(pack: &Path) -> Result<Value, String> {
    let fail = |e: &dyn std::fmt::Display| format!("Not a valid .mrpack file: {e}");
    let mut archive =
        zip::ZipArchive::new(fs::File::open(pack).map_err(|e| fail(&e))?).map_err(|e| fail(&e))?;
    let entry = archive
        .by_name("modrinth.index.json")
        .map_err(|e| fail(&e))?;
    serde_json::from_reader(entry.take(8 << 20)).map_err(|e| fail(&e))
}

pub fn install(
    pack: &Path,
    target: &Path,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<(), String> {
    let index = read_index(pack)?;
    let mut downloads = Vec::new();
    for file in index["files"].as_array().into_iter().flatten() {
        if file["env"]["client"] == "unsupported" {
            continue;
        }
        let path = safe_join(target, file["path"].as_str().ok_or("File without a path")?)?;
        let url = file["downloads"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .find(|u| HOSTS.iter().any(|h| u.starts_with(h)))
            .ok_or("Modpack wants to download from a site that is not allowed")?;
        let sha512 = file["hashes"]["sha512"]
            .as_str()
            .ok_or("File without a checksum")?;
        downloads.push(Download {
            url: url.into(),
            path,
            hash: Hash::Sha512(sha512.into()),
        });
    }
    net::fetch_all(&downloads, progress)?;
    remove_outdated(target, &downloads)?;

    let fail = |e: &dyn std::fmt::Display| format!("Unpacking failed: {e}");
    let mut archive =
        zip::ZipArchive::new(fs::File::open(pack).map_err(|e| fail(&e))?).map_err(|e| fail(&e))?;
    // Client overrides come second so they win.
    for folder in ["overrides/", "client-overrides/"] {
        for number in 0..archive.len() {
            let mut entry = archive.by_index(number).map_err(|e| fail(&e))?;
            let Some(relative) = entry.name().strip_prefix(folder).map(str::to_owned) else {
                continue;
            };
            if relative.is_empty() || entry.is_dir() {
                continue;
            }
            let path = safe_join(target, &relative)?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| fail(&e))?;
            }
            let mut out = fs::File::create(path).map_err(|e| fail(&e))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| fail(&e))?;
        }
    }
    Ok(())
}

/// An update deletes files of the previous pack version, never the user's own.
fn remove_outdated(target: &Path, downloads: &[Download]) -> Result<(), String> {
    let list = target.join("cookie-pack.json");
    let relative = |p: &Path| {
        p.strip_prefix(target)
            .ok()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
    };
    let new: Vec<String> = downloads.iter().filter_map(|d| relative(&d.path)).collect();
    let old: Vec<String> = fs::read(&list)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    for file in old.iter().filter(|f| !new.contains(f)) {
        match fs::remove_file(safe_join(target, file)?) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("Cannot remove {file}: {e}"));
            }
            _ => {}
        }
    }
    fs::create_dir_all(target).map_err(|e| e.to_string())?;
    fs::write(
        list,
        serde_json::to_string(&new).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn pack(name: &str, entries: &[(&str, &str)]) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("cookie-{name}-{}.mrpack", std::process::id()));
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (file, text) in entries {
            zip.start_file(*file, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn overrides_are_installed_and_traversal_is_refused() {
        let index =
            r#"{"name":"P","dependencies":{"minecraft":"26.4","fabric-loader":"1"},"files":[]}"#;
        let good = pack(
            "good",
            &[
                ("modrinth.index.json", index),
                ("overrides/config/a.txt", "1"),
            ],
        );
        assert_eq!(inspect(&good).unwrap().loader, Loader::Fabric);
        let target = std::env::temp_dir().join(format!("cookie-pack-{}", std::process::id()));
        install(&good, &target, &|_, _| {}).unwrap();
        assert_eq!(
            fs::read_to_string(target.join("config/a.txt")).unwrap(),
            "1"
        );
        let evil = pack(
            "evil",
            &[("modrinth.index.json", index), ("overrides/../../x", "1")],
        );
        assert!(install(&evil, &target, &|_, _| {}).is_err());
    }
}
