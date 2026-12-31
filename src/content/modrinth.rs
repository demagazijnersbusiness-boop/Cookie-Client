//! Modrinth API: search and version lookup.

use serde_json::Value;

use crate::net::{self, Hash};

const API: &str = "https://api.modrinth.com/v2";

pub const SORTS: [(&str, &str); 4] = [
    ("relevance", "Relevance"),
    ("downloads", "Popular"),
    ("updated", "Recently updated"),
    ("newest", "Newest"),
];

/// (label, Modrinth category, search words). Modrinth has no PvP, HUD or
/// minimap category, so those search by word.
pub const CATEGORIES: [(&str, &str, &str); 9] = [
    ("All", "", ""),
    ("Performance", "optimization", ""),
    ("PvP", "", "pvp"),
    ("HUD", "", "hud"),
    ("Utility", "utility", ""),
    ("Visual", "decoration", ""),
    ("Minimap", "", "minimap"),
    ("Building", "", "building"),
    ("Multiplayer", "social", ""),
];

#[derive(Clone, Debug)]
pub struct Hit {
    pub project_id: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub downloads: u64,
    pub icon: String,
    pub latest_game: String,
    pub categories: String,
}

pub struct Query<'a> {
    /// "mod" or "modpack"
    pub kind: &'a str,
    pub text: &'a str,
    pub category: usize,
    pub sort: usize,
    pub page: usize,
    pub game_version: &'a str,
    pub loaders: &'a [&'a str],
}

pub const PAGE: usize = 20;

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn search_url(query: &Query) -> String {
    let (_, category, words) = CATEGORIES[query.category.min(CATEGORIES.len() - 1)];
    let mut facets = vec![vec![format!("project_type:{}", query.kind)]];
    if !category.is_empty() {
        facets.push(vec![format!("categories:{category}")]);
    }
    if !query.game_version.is_empty() {
        facets.push(vec![format!("versions:{}", query.game_version)]);
    }
    if !query.loaders.is_empty() {
        facets.push(
            query
                .loaders
                .iter()
                .map(|l| format!("categories:{l}"))
                .collect(),
        );
    }
    let text = format!("{} {words}", query.text);
    format!(
        "{API}/search?query={}&facets={}&index={}&limit={PAGE}&offset={}",
        encode(text.trim()),
        encode(&serde_json::json!(facets).to_string()),
        SORTS[query.sort.min(SORTS.len() - 1)].0,
        query.page * PAGE,
    )
}

pub fn search(query: &Query) -> Result<Vec<Hit>, String> {
    let value = net::json(&search_url(query))?;
    let hits = value["hits"]
        .as_array()
        .ok_or("Cannot read the search result")?;
    Ok(hits
        .iter()
        .filter_map(|h| {
            let text = |key: &str| h[key].as_str().unwrap_or_default().to_owned();
            Some(Hit {
                project_id: h["project_id"].as_str()?.into(),
                title: text("title"),
                author: text("author"),
                description: text("description"),
                downloads: h["downloads"].as_u64().unwrap_or(0),
                icon: text("icon_url"),
                latest_game: h["versions"]
                    .as_array()
                    .and_then(|v| v.last())
                    .and_then(Value::as_str)
                    .unwrap_or("?")
                    .into(),
                categories: h["display_categories"]
                    .as_array()
                    .map(|c| {
                        c.iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default(),
            })
        })
        .collect())
}

#[derive(Clone, Debug)]
pub struct File {
    pub project_id: String,
    pub version_id: String,
    pub number: String,
    pub filename: String,
    pub url: String,
    pub hash: Hash,
    pub dependencies: Vec<String>,
    pub incompatible: Vec<String>,
}

fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Newest compatible release of a project, or the newest beta.
pub fn latest(project: &str, game_version: &str, loaders: &[&str]) -> Result<Option<File>, String> {
    if !is_id(project) {
        return Err("Invalid project".into());
    }
    let mut url = format!("{API}/project/{project}/version?");
    if !game_version.is_empty() {
        url += &format!(
            "game_versions={}&",
            encode(&serde_json::json!([game_version]).to_string())
        );
    }
    if !loaders.is_empty() {
        url += &format!(
            "loaders={}",
            encode(&serde_json::json!(loaders).to_string())
        );
    }
    Ok(pick(&net::json(&url)?))
}

fn pick(versions: &Value) -> Option<File> {
    let list = versions.as_array()?;
    let version = list
        .iter()
        .find(|v| v["version_type"] == "release")
        .or(list.first())?;
    let files = version["files"].as_array()?;
    let file = files
        .iter()
        .find(|f| f["primary"] == true)
        .or(files.first())?;
    let filename = file["filename"].as_str()?;
    if filename.starts_with('.') || filename.contains(['/', '\\', ':']) {
        return None;
    }
    let dependencies = |kind: &str| -> Vec<String> {
        version["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["dependency_type"] == kind)
            .filter_map(|d| d["project_id"].as_str())
            .map(str::to_owned)
            .collect()
    };
    Some(File {
        project_id: version["project_id"].as_str().unwrap_or_default().into(),
        version_id: version["id"].as_str()?.into(),
        number: version["version_number"].as_str().unwrap_or("?").into(),
        filename: filename.into(),
        url: file["url"].as_str()?.into(),
        hash: Hash::Sha512(file["hashes"]["sha512"].as_str()?.into()),
        dependencies: dependencies("required"),
        incompatible: dependencies("incompatible"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_filters_are_encoded() {
        let url = search_url(&Query {
            kind: "mod",
            text: "so dium",
            category: 1,
            sort: 1,
            page: 2,
            game_version: "26.4",
            loaders: &["fabric"],
        });
        assert!(
            url.contains("query=so%20dium")
                && url.contains("index=downloads")
                && url.contains("offset=40")
        );
        assert!(url.contains("versions%3A26.4") && url.contains("categories%3Aoptimization"));
    }

    #[test]
    fn release_preferred_and_bad_names_refused() {
        let version = |kind: &str, name: &str| {
            serde_json::json!({"id": kind, "version_type": kind,
            "files": [{"filename": name, "url": "u", "hashes": {"sha512": "h"}}], "dependencies": []})
        };
        assert_eq!(
            pick(&serde_json::json!([
                version("beta", "b.jar"),
                version("release", "r.jar")
            ]))
            .unwrap()
            .filename,
            "r.jar"
        );
        assert!(pick(&serde_json::json!([version("release", "../x.jar")])).is_none());
    }
}
