//! Mojang's official version list and news feed.

use serde_json::Value;

use crate::net;

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const NEWS: &str = "https://launchercontent.mojang.com/v2/javaPatchNotes.json";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Release,
    Snapshot,
    Beta,
    Alpha,
}

#[derive(Clone, Debug)]
pub struct Version {
    pub id: String,
    pub kind: Kind,
    pub url: String,
    pub sha1: String,
    pub released: String,
}

#[derive(Default)]
pub struct Manifest {
    pub latest: String,
    pub versions: Vec<Version>,
}

impl Manifest {
    pub fn find(&self, id: &str) -> Option<&Version> {
        self.versions.iter().find(|v| v.id == id)
    }
}

pub struct News {
    pub title: String,
    pub summary: String,
    pub image: String,
}

pub fn fetch() -> Result<Manifest, String> {
    parse(&net::json(MANIFEST)?)
}

fn parse(value: &Value) -> Result<Manifest, String> {
    let list = value["versions"]
        .as_array()
        .ok_or("Cannot read the version list")?;
    let versions = list
        .iter()
        .filter_map(|v| {
            Some(Version {
                id: v["id"].as_str()?.into(),
                kind: match v["type"].as_str()? {
                    "release" => Kind::Release,
                    "snapshot" => Kind::Snapshot,
                    "old_beta" => Kind::Beta,
                    "old_alpha" => Kind::Alpha,
                    _ => return None,
                },
                url: v["url"].as_str()?.into(),
                sha1: v["sha1"].as_str().unwrap_or_default().into(),
                released: v["releaseTime"].as_str()?.get(..10)?.into(),
            })
        })
        .collect();
    let latest = value["latest"]["release"]
        .as_str()
        .unwrap_or_default()
        .into();
    Ok(Manifest { latest, versions })
}

pub fn news() -> Result<Vec<News>, String> {
    let value = net::json(NEWS)?;
    let entries = value["entries"].as_array().ok_or("Cannot read the news")?;
    Ok(entries
        .iter()
        .take(3)
        .filter_map(|e| {
            Some(News {
                title: e["title"].as_str()?.into(),
                summary: e["shortText"]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(90)
                    .collect(),
                image: format!(
                    "https://launchercontent.mojang.com{}",
                    e["image"]["url"].as_str()?
                ),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_version_kinds() {
        let entry = |id: &str, kind: &str| serde_json::json!({"id": id, "type": kind, "url": "u", "releaseTime": "2020-01-02T00:00:00Z"});
        let manifest = parse(&serde_json::json!({"latest": {"release": "a"}, "versions": [
            entry("a", "release"), entry("b", "snapshot"), entry("c", "old_beta"), entry("d", "old_alpha")]}))
        .unwrap();
        assert_eq!(manifest.versions.len(), 4);
        assert_eq!(manifest.find("c").unwrap().kind, Kind::Beta);
    }
}
