//! Downloads version metadata, client jar, libraries, natives, assets and Java.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::manifest::Manifest;
use super::version::{self, allowed, maven_path, os_name};
use crate::content::Loader;
use crate::net::{self, Download, Hash, safe_join};

const RESOURCES: &str = "https://resources.download.minecraft.net";
const JAVA_RUNTIMES: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

/// (fraction 0..1, what is happening)
pub type Progress<'a> = dyn Fn(f32, &str) + Sync + 'a;

pub struct Installed {
    pub version: Value,
    pub classpath: Vec<PathBuf>,
    pub natives: PathBuf,
    pub assets: PathBuf,
    pub game_assets: PathBuf,
    pub libraries: PathBuf,
    pub java: PathBuf,
}

pub struct Request<'a> {
    pub data: &'a Path,
    pub game_dir: &'a Path,
    pub game_version: &'a str,
    pub loader: Loader,
    /// Empty: use Mojang's own Java runtime.
    pub java_path: &'a str,
}

pub fn install(
    request: &Request,
    manifest: &Manifest,
    progress: &Progress,
) -> Result<Installed, String> {
    let data = request.data;
    progress(0.0, "Versiegegevens...");
    let vanilla = version_json(data, manifest, request.game_version)?;
    let merged = match request.loader.meta_url() {
        Some(meta) => version::merge(vanilla, &loader_profile(data, meta, request.game_version)?),
        None => vanilla,
    };

    let libraries = data.join("libraries");
    let natives = data.join("natives").join(request.game_version);
    let (mut downloads, mut classpath, native_jars) = libraries_of(&merged, &libraries)?;

    // Loader versions reuse the vanilla client jar.
    let client = data
        .join("versions")
        .join(request.game_version)
        .join(format!("{}.jar", request.game_version));
    let info = &merged["downloads"]["client"];
    downloads.push(Download {
        url: info["url"]
            .as_str()
            .ok_or("No client jar for this version")?
            .into(),
        path: client.clone(),
        hash: Hash::sha1(info["sha1"].as_str()),
    });
    classpath.push(client);

    let report = |from: f32, span: f32, label: &'static str| {
        move |done: usize, total: usize| progress(from + span * done as f32 / total as f32, label)
    };
    net::fetch_all(&downloads, &report(0.05, 0.30, "Spelbestanden downloaden"))?;
    for (jar, exclude) in &native_jars {
        extract(jar, &natives, exclude)?;
    }
    fs::create_dir_all(&natives).map_err(|e| e.to_string())?;

    let (assets, game_assets) = install_assets(
        data,
        request.game_dir,
        &merged,
        &report(0.35, 0.45, "Geluiden en textures"),
    )?;

    let java = if request.java_path.trim().is_empty() {
        install_java(data, &merged, &report(0.80, 0.19, "Java installeren"))?
    } else {
        let path = PathBuf::from(request.java_path.trim());
        if !path.is_file() {
            return Err(format!("Java not found: {}", path.display()));
        }
        path
    };
    progress(1.0, "Klaar");
    Ok(Installed {
        version: merged,
        classpath,
        natives,
        assets,
        game_assets,
        libraries,
        java,
    })
}

/// Cached on disk so an installed version also starts when Mojang is unreachable.
fn version_json(data: &Path, manifest: &Manifest, id: &str) -> Result<Value, String> {
    let path = safe_join(&data.join("versions"), id)?.join(format!("{id}.json"));
    if let Some(entry) = manifest.find(id) {
        net::fetch(&Download {
            url: entry.url.clone(),
            path: path.clone(),
            hash: Hash::sha1(Some(&entry.sha1)),
        })?;
    }
    read_json(&path).map_err(|_| format!("Unknown or not downloaded version: {id}"))
}

fn loader_profile(data: &Path, meta: &str, game: &str) -> Result<Value, String> {
    let cache = safe_join(&data.join("loaders"), game)?.join(format!(
        "{}.json",
        meta.split('/').nth(2).unwrap_or("loader")
    ));
    let fresh = net::json(&format!("{meta}/versions/loader/{game}")).and_then(|list| {
        let entries = list.as_array().ok_or("onleesbaar")?;
        let stable = |e: &&Value| {
            let v = e["loader"]["version"].as_str().unwrap_or_default();
            e["loader"]["stable"] == true || !(v.contains("beta") || v.contains("pre"))
        };
        let entry = entries.iter().find(stable).or(entries.first());
        let loader = entry
            .and_then(|e| e["loader"]["version"].as_str())
            .ok_or_else(|| format!("This loader does not support Minecraft {game}"))?;
        net::json(&format!(
            "{meta}/versions/loader/{game}/{loader}/profile/json"
        ))
    });
    match fresh {
        Ok(profile) => {
            if let Some(parent) = cache.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::write(&cache, profile.to_string()).map_err(|e| e.to_string())?;
            Ok(profile)
        }
        Err(error) => read_json(&cache).map_err(|_| error),
    }
}

fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

type Libraries = (Vec<Download>, Vec<PathBuf>, Vec<(PathBuf, Vec<String>)>);

fn libraries_of(version: &Value, root: &Path) -> Result<Libraries, String> {
    let (mut downloads, mut classpath, mut natives) = (Vec::new(), Vec::new(), Vec::new());
    let no_features = HashSet::new();
    for library in version["libraries"].as_array().into_iter().flatten() {
        if !allowed(library, &no_features) {
            continue;
        }
        let name = library["name"].as_str().unwrap_or_default();
        let info = &library["downloads"];
        // Old versions ship native code in a separate "classifier" jar.
        if let Some(classifier) = library["natives"][os_name()].as_str() {
            let classifier = classifier.replace("${arch}", "64");
            let native = &info["classifiers"][&classifier];
            if let (Some(url), Some(path)) = (native["url"].as_str(), native["path"].as_str()) {
                let path = safe_join(root, path)?;
                let exclude = library["extract"]["exclude"].as_array();
                let exclude = exclude
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
                natives.push((path.clone(), exclude));
                downloads.push(Download {
                    url: url.into(),
                    path,
                    hash: Hash::sha1(native["sha1"].as_str()),
                });
            }
        }
        let artifact = &info["artifact"];
        let (path, url, sha1) = if artifact.is_object() {
            let path = artifact["path"]
                .as_str()
                .map(str::to_owned)
                .or_else(|| maven_path(name));
            (
                path,
                artifact["url"].as_str().map(str::to_owned),
                artifact["sha1"].as_str(),
            )
        } else if info.is_object() {
            continue; // natives only
        } else {
            let path = maven_path(name);
            let base = library["url"]
                .as_str()
                .unwrap_or("https://libraries.minecraft.net/");
            let url = path
                .as_ref()
                .map(|p| format!("{}/{p}", base.trim_end_matches('/')));
            (path, url, library["sha1"].as_str())
        };
        let path = safe_join(
            root,
            &path.ok_or_else(|| format!("Onbekende library: {name}"))?,
        )?;
        if let Some(url) = url.filter(|u| !u.is_empty()) {
            downloads.push(Download {
                url,
                path: path.clone(),
                hash: Hash::sha1(sha1),
            });
        }
        classpath.push(path);
    }
    Ok((downloads, classpath, natives))
}

fn extract(jar: &Path, target: &Path, exclude: &[String]) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("Unpacking natives failed: {e}");
    let file = fs::File::open(jar).map_err(|e| fail(&e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| fail(&e))?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| fail(&e))?;
        let name = entry.name().to_owned();
        if entry.is_dir() || exclude.iter().any(|p| name.starts_with(p)) {
            continue;
        }
        let path = safe_join(target, &name)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| fail(&e))?;
        }
        let mut out = fs::File::create(path).map_err(|e| fail(&e))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| fail(&e))?;
    }
    Ok(())
}

fn install_assets(
    data: &Path,
    game_dir: &Path,
    version: &Value,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<(PathBuf, PathBuf), String> {
    let assets = data.join("assets");
    let index = &version["assetIndex"];
    let id = index["id"].as_str().ok_or("Version has no asset index")?;
    let index_path = safe_join(&assets.join("indexes"), &format!("{id}.json"))?;
    net::fetch(&Download {
        url: index["url"].as_str().ok_or("No asset address")?.into(),
        path: index_path.clone(),
        hash: Hash::sha1(index["sha1"].as_str()),
    })?;
    let list = read_json(&index_path)?;
    let objects = list["objects"]
        .as_object()
        .ok_or("Cannot read the asset index")?;

    let mut seen = HashSet::new();
    let mut downloads = Vec::new();
    let mut files = Vec::new();
    for (name, object) in objects {
        let hash = object["hash"]
            .as_str()
            .filter(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()));
        let hash = hash.ok_or("Invalid asset in the index")?;
        let path = assets.join("objects").join(&hash[..2]).join(hash);
        files.push((name, path.clone()));
        if seen.insert(hash) {
            downloads.push(Download {
                url: format!("{RESOURCES}/{}/{hash}", &hash[..2]),
                path,
                hash: Hash::sha1(Some(hash)),
            });
        }
    }
    net::fetch_all(&downloads, progress)?;

    // Very old versions read assets by name instead of by hash.
    let named = if list["map_to_resources"] == true {
        Some(game_dir.join("resources"))
    } else if list["virtual"] == true {
        Some(safe_join(&assets.join("virtual"), id)?)
    } else {
        None
    };
    if let Some(folder) = &named {
        for (name, source) in files {
            let target = safe_join(folder, name)?;
            if !target.is_file() {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                fs::copy(source, target).map_err(|e| e.to_string())?;
            }
        }
    }
    let game_assets = named.unwrap_or_else(|| assets.clone());
    Ok((assets, game_assets))
}

/// Mojang publishes the exact Java build every version needs.
fn install_java(
    data: &Path,
    version: &Value,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Result<PathBuf, String> {
    let component = version["javaVersion"]["component"]
        .as_str()
        .unwrap_or("jre-legacy");
    let platform = match (os_name(), std::env::consts::ARCH) {
        ("windows", "aarch64") => "windows-arm64",
        ("windows", "x86") => "windows-x86",
        ("windows", _) => "windows-x64",
        ("osx", "aarch64") => "mac-os-arm64",
        ("osx", _) => "mac-os",
        _ => "linux",
    };
    let root = safe_join(&data.join("java"), component)?;
    let java = root.join(if cfg!(windows) {
        "bin/javaw.exe"
    } else if cfg!(target_os = "macos") {
        "jre.bundle/Contents/Home/bin/java"
    } else {
        "bin/java"
    });
    let marker = root.join(".complete");
    if marker.is_file() && java.is_file() {
        return Ok(java);
    }
    let all = net::json(JAVA_RUNTIMES)?;
    let url = all[platform][component][0]["manifest"]["url"]
        .as_str()
        .ok_or_else(|| {
            format!("Mojang has no {component} for {platform}. Pick a Java yourself in Settings.")
        })?;
    let list = net::json(url)?;
    let files = list["files"]
        .as_object()
        .ok_or("Cannot read the Java list")?;
    let mut downloads = Vec::new();
    let mut executables = Vec::new();
    for (name, file) in files {
        if file["type"] != "file" {
            continue;
        }
        let path = safe_join(&root, name)?;
        let raw = &file["downloads"]["raw"];
        downloads.push(Download {
            url: raw["url"]
                .as_str()
                .ok_or("Java file without an address")?
                .into(),
            path: path.clone(),
            hash: Hash::sha1(raw["sha1"].as_str()),
        });
        if file["executable"] == true {
            executables.push(path);
        }
    }
    net::fetch_all(&downloads, progress)?;
    #[cfg(unix)]
    for path in executables {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    fs::write(marker, component).map_err(|e| e.to_string())?;
    Ok(java)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn library_list_covers_mojang_and_fabric_styles() {
        let version = json!({"libraries": [
            {"name": "a:b:1", "downloads": {"artifact": {"path": "a/b.jar", "url": "https://x/b.jar", "sha1": "1"}}},
            {"name": "net.fabricmc:loader:2", "url": "https://maven.fabricmc.net/"},
            {"name": "c:d:1", "rules": [{"action": "allow", "os": {"name": "nope"}}]}]});
        let (downloads, classpath, _) = libraries_of(&version, Path::new("libs")).unwrap();
        assert_eq!(classpath.len(), 2);
        assert_eq!(
            downloads[1].url,
            "https://maven.fabricmc.net/net/fabricmc/loader/2/loader-2.jar"
        );
    }
}
