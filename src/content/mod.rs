//! Installations ("instances"): each has its own mods, worlds and settings.

pub mod companion;
pub mod modpack;
pub mod modrinth;
pub mod mods;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Loader {
    Vanilla,
    #[default]
    Fabric,
    Quilt,
}

impl Loader {
    pub const ALL: [Loader; 3] = [Loader::Vanilla, Loader::Fabric, Loader::Quilt];

    pub fn label(self) -> &'static str {
        match self {
            Loader::Vanilla => "Vanilla",
            Loader::Fabric => "Fabric",
            Loader::Quilt => "Quilt",
        }
    }

    pub fn meta_url(self) -> Option<&'static str> {
        match self {
            Loader::Vanilla => None,
            Loader::Fabric => Some("https://meta.fabricmc.net/v2"),
            Loader::Quilt => Some("https://meta.quiltmc.org/v3"),
        }
    }

    /// Modrinth loader tag; Quilt also runs Fabric mods.
    pub fn mod_tags(self) -> &'static [&'static str] {
        match self {
            Loader::Vanilla => &[],
            Loader::Fabric => &["fabric"],
            Loader::Quilt => &["quilt", "fabric"],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub game_version: String,
    pub loader: Loader,
    /// Unix seconds, 0 = never.
    pub last_played: u64,
    /// Performance mods still have to be added before the next launch.
    pub wants_performance_mods: bool,
}

impl Instance {
    pub fn dir(&self, data: &Path) -> PathBuf {
        let safe: String = self
            .id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        data.join("instances").join(if safe.is_empty() {
            "default".into()
        } else {
            safe
        })
    }

    pub fn describe(&self) -> String {
        format!("Minecraft {} - {}", self.game_version, self.loader.label())
    }
}

/// A folder name that is not used yet.
pub fn new_id(name: &str, existing: &[Instance]) -> String {
    let base: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(32)
        .collect();
    let base = if base.trim_matches('-').is_empty() {
        "installatie".to_owned()
    } else {
        base
    };
    let mut id = base.clone();
    let mut number = 2;
    while existing.iter().any(|i| i.id == id) {
        id = format!("{base}-{number}");
        number += 1;
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_safe_and_unique() {
        let first = Instance {
            id: new_id("../Mijn PvP!", &[]),
            ..Default::default()
        };
        assert!(!first.id.contains(['.', '/']));
        assert_ne!(
            new_id("../Mijn PvP!", std::slice::from_ref(&first)),
            first.id
        );
    }
}
