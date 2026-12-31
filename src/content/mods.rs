//! Mods of one installation: install with dependencies, update, toggle, import.

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Instance, Loader, modrinth};
use crate::net::{self, Download};

const INDEX: &str = "cookie-mods.json";

/// Added to the default installation: (Modrinth slug).
pub const PERFORMANCE: [&str; 7] = [
    "sodium",
    "lithium",
    "ferrite-core",
    "immediatelyfast",
    "entityculling",
    "dynamic-fps",
    "modmenu",
];

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Record {
    file: String,
    project: String,
    version: String,
    number: String,
    title: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    /// File name without the `.disabled` suffix.
    pub file: String,
    pub enabled: bool,
    pub title: String,
    pub number: String,
    /// Empty for imported files.
    pub project: String,
    pub warning: Option<String>,
}

fn records(dir: &Path) -> Vec<Record> {
    fs::read(dir.join(INDEX))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_records(dir: &Path, records: &[Record]) -> Result<(), String> {
    let text = serde_json::to_string_pretty(records).map_err(|e| e.to_string())?;
    fs::write(dir.join(INDEX), text).map_err(|e| format!("Could not save the mod list: {e}"))
}

fn plain_name(file: &str) -> Result<&str, String> {
    let bad = file.starts_with('.') || file.contains(['/', '\\', ':']) || !file.ends_with(".jar");
    if bad {
        Err(format!("Invalid file name: {file}"))
    } else {
        Ok(file)
    }
}

/// Reads `fabric.mod.json` (or Quilt's variant) from a jar.
fn metadata(jar: &Path) -> Option<(String, String, Value)> {
    let mut archive = zip::ZipArchive::new(fs::File::open(jar).ok()?).ok()?;
    for name in ["fabric.mod.json", "quilt.mod.json"] {
        let Ok(entry) = archive.by_name(name) else {
            continue;
        };
        let mut text = String::new();
        entry.take(1 << 20).read_to_string(&mut text).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        let root = if name.starts_with("quilt") {
            &value["quilt_loader"]
        } else {
            &value
        };
        let id = root["id"].as_str()?.to_owned();
        let title = root["name"]
            .as_str()
            .or(root["metadata"]["name"].as_str())
            .unwrap_or(&id)
            .to_owned();
        return Some((id, title, root["depends"].clone()));
    }
    None
}

pub fn list(dir: &Path) -> Vec<Installed> {
    let records = records(dir);
    let mut found = Vec::new();
    let mut ids = HashSet::new();
    let mut wanted = Vec::new();
    for entry in fs::read_dir(dir.join("mods"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let (file, enabled) = match name.strip_suffix(".disabled") {
            Some(file) => (file.to_owned(), false),
            None => (name, true),
        };
        if plain_name(&file).is_err() {
            continue;
        }
        let record = records.iter().find(|r| r.file == file);
        let meta = metadata(&entry.path());
        let mut warning = meta
            .is_none()
            .then(|| "Not a Fabric/Quilt mod: it will not load".to_owned());
        if let Some((id, _, depends)) = &meta {
            if enabled && !ids.insert(id.clone()) {
                warning = Some(format!("Duplicate mod: {id}"));
            }
            if enabled && let Some(map) = depends.as_object() {
                wanted.push((found.len(), map.keys().cloned().collect::<Vec<_>>()));
            }
        }
        found.push(Installed {
            title: record
                .map(|r| r.title.clone())
                .or(meta.map(|m| m.1))
                .unwrap_or_else(|| file.clone()),
            number: record.map(|r| r.number.clone()).unwrap_or_default(),
            project: record.map(|r| r.project.clone()).unwrap_or_default(),
            file,
            enabled,
            warning,
        });
    }
    // Built into the game or loader, and Fabric API modules, are not separate mods.
    let provided = |id: &str| {
        matches!(id, "minecraft" | "java" | "fabricloader" | "quilt_loader")
            || id.starts_with("fabric")
    };
    for (index, needs) in wanted {
        let missing: Vec<_> = needs
            .iter()
            .filter(|id| !provided(id) && !ids.contains(*id))
            .cloned()
            .collect();
        if !missing.is_empty() && found[index].project.is_empty() {
            found[index].warning = Some(format!("Possibly missing: {}", missing.join(", ")));
        }
    }
    found.sort_by_key(|m| m.title.to_lowercase());
    found
}

/// Installs projects plus required dependencies. Returns projects with no
/// compatible file: those are reported, never installed anyway.
pub fn install(
    dir: &Path,
    instance: &Instance,
    projects: &[(String, String)],
    status: &dyn Fn(&str),
) -> Result<Vec<String>, String> {
    if instance.loader == Loader::Vanilla {
        return Err("Vanilla cannot load mods. Pick a Fabric or Quilt installation.".into());
    }
    let mods = dir.join("mods");
    fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    let mut records = records(dir);
    let mut queue: VecDeque<(String, String, bool)> = projects
        .iter()
        .map(|(id, title)| (id.clone(), title.clone(), true))
        .collect();
    let mut seen = HashSet::new();
    let mut unavailable = Vec::new();
    while let Some((project, title, requested)) = queue.pop_front() {
        let known = records.iter().position(|r| r.project == project);
        // Dependencies that are already there stay as they are.
        if !seen.insert(project.clone()) || (!requested && known.is_some()) {
            continue;
        }
        status(&format!("Mod: {title}"));
        let Some(file) =
            modrinth::latest(&project, &instance.game_version, instance.loader.mod_tags())?
        else {
            if !requested {
                return Err(format!(
                    "A mod required by {title} is not available for {}",
                    instance.game_version
                ));
            }
            unavailable.push(title);
            continue;
        };
        if let Some(other) = records
            .iter()
            .find(|r| file.incompatible.contains(&r.project))
        {
            return Err(format!(
                "{title} does not work with {}. Remove that first.",
                other.title
            ));
        }
        // Store Modrinth's own id: a slug like "sodium" is not what dependencies use.
        let project = if file.project_id.is_empty() {
            project
        } else {
            file.project_id.clone()
        };
        let known = records
            .iter()
            .position(|r| r.project == project || r.file == file.filename);
        if !requested && known.is_some() {
            continue;
        }
        plain_name(&file.filename)?;
        // Keep a disabled mod disabled when it is updated.
        let disabled =
            known.is_some_and(|i| mods.join(format!("{}.disabled", records[i].file)).is_file());
        let target = if disabled {
            format!("{}.disabled", file.filename)
        } else {
            file.filename.clone()
        };
        net::fetch(&Download {
            url: file.url.clone(),
            path: mods.join(&target),
            hash: file.hash.clone(),
        })?;
        let real_project = metadata(&mods.join(&target))
            .map(|m| m.1)
            .unwrap_or_else(|| title.clone());
        if let Some(index) = known {
            let old = records.remove(index);
            if old.file != file.filename {
                delete(&mods, &old.file)?;
            }
        }
        records.push(Record {
            file: file.filename.clone(),
            project,
            version: file.version_id.clone(),
            number: file.number.clone(),
            title: real_project,
        });
        save_records(dir, &records)?;
        queue.extend(
            file.dependencies
                .iter()
                .map(|id| (id.clone(), title.clone(), false)),
        );
    }
    Ok(unavailable)
}

/// Checks every Modrinth mod for a newer compatible version.
pub fn update_all(dir: &Path, instance: &Instance, status: &dyn Fn(&str)) -> Result<usize, String> {
    let mut outdated = Vec::new();
    for record in records(dir).iter().filter(|r| !r.project.is_empty()) {
        status(&format!("Checking: {}", record.title));
        if let Some(file) = modrinth::latest(
            &record.project,
            &instance.game_version,
            instance.loader.mod_tags(),
        )? && file.version_id != record.version
        {
            outdated.push((record.project.clone(), record.title.clone()));
        }
    }
    install(dir, instance, &outdated, status)?;
    Ok(outdated.len())
}

fn delete(mods: &Path, file: &str) -> Result<(), String> {
    for path in [mods.join(file), mods.join(format!("{file}.disabled"))] {
        match fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!(
                    "Cannot remove {file} (is the game still running?): {e}"
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn remove(dir: &Path, file: &str) -> Result<(), String> {
    delete(&dir.join("mods"), plain_name(file)?)?;
    let mut records = records(dir);
    records.retain(|r| r.file != file);
    save_records(dir, &records)
}

pub fn set_enabled(dir: &Path, file: &str, enabled: bool) -> Result<(), String> {
    let on = dir.join("mods").join(plain_name(file)?);
    let off = dir.join("mods").join(format!("{file}.disabled"));
    let (from, to) = if enabled { (off, on) } else { (on, off) };
    fs::rename(from, to).map_err(|e| format!("Could not switch the mod: {e}"))
}

/// Copies a jar the user picked. It is never executed by the launcher itself.
pub fn import(dir: &Path, source: &Path) -> Result<String, String> {
    let file = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Invalid file")?;
    plain_name(file)?;
    let (id, title, _) =
        metadata(source).ok_or("This is not a Fabric or Quilt mod (.jar with fabric.mod.json)")?;
    let mods = dir.join("mods");
    fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    let duplicate = fs::read_dir(&mods)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            e.file_name().to_string_lossy().starts_with(file)
                || metadata(&e.path()).is_some_and(|m| m.0 == id)
        });
    if duplicate {
        return Err(format!("{title} is already installed"));
    }
    fs::copy(source, mods.join(file)).map_err(|e| format!("Copy failed: {e}"))?;
    Ok(title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn import_toggle_remove_and_duplicates() {
        let dir = std::env::temp_dir().join(format!("cookie-mods-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let jar = dir.join("demo.jar");
        let mut zip = zip::ZipWriter::new(fs::File::create(&jar).unwrap());
        zip.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(br#"{"id":"demo","name":"Demo","depends":{"minecraft":"*","cloth":"*"}}"#)
            .unwrap();
        zip.finish().unwrap();

        let instance = dir.join("instance");
        assert_eq!(import(&instance, &jar).unwrap(), "Demo");
        assert!(import(&instance, &jar).is_err(), "duplicate");
        assert!(
            list(&instance)[0]
                .warning
                .as_deref()
                .unwrap()
                .contains("cloth")
        );
        set_enabled(&instance, "demo.jar", false).unwrap();
        assert!(!list(&instance)[0].enabled);
        remove(&instance, "demo.jar").unwrap();
        assert!(list(&instance).is_empty());
        assert!(remove(&instance, "../demo.jar").is_err());
    }
}
