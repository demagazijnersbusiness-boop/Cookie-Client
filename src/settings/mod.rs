//! JSON settings and server list. A damaged file is backed up, never fatal.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::auth::Profile;
use crate::content::Instance;

pub const FPS_RANGE: std::ops::RangeInclusive<u32> = 30..=360;
pub const SCALE_RANGE: std::ops::RangeInclusive<f32> = 0.8..=1.5;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub vsync: bool,
    pub fps_limit: u32,
    pub fullscreen: bool,
    pub ui_scale: f32,
    pub animations: bool,
    pub show_stats: bool,
    pub memory_gb: u32,
    /// Empty: Mojang's Java runtime.
    pub java_path: String,
    pub java_args: String,
    pub width: u32,
    pub height: u32,
    pub game_fullscreen: bool,
    pub game_vsync: bool,
    /// No frame limit in game.
    pub max_fps: bool,
    /// Empty: the default folder.
    pub data_dir: String,
    pub accent: usize,
    pub selected_instance: String,
    pub service_url: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            vsync: true,
            fps_limit: 144,
            fullscreen: false,
            ui_scale: 1.0,
            animations: true,
            show_stats: false,
            memory_gb: 4,
            java_path: String::new(),
            java_args: "-XX:+UseG1GC -XX:MaxGCPauseMillis=50 -XX:+ParallelRefProcEnabled".into(),
            width: 1280,
            height: 720,
            game_fullscreen: false,
            game_vsync: false,
            max_fps: true,
            data_dir: String::new(),
            accent: 0,
            selected_instance: String::new(),
            service_url: crate::service::DEFAULT_URL.into(),
        }
    }
}

impl Settings {
    fn validated(mut self) -> Self {
        self.fps_limit = self.fps_limit.clamp(*FPS_RANGE.start(), *FPS_RANGE.end());
        self.ui_scale = self
            .ui_scale
            .clamp(*SCALE_RANGE.start(), *SCALE_RANGE.end());
        self.memory_gb = self.memory_gb.clamp(2, 16);
        self.width = self.width.clamp(640, 7680);
        self.height = self.height.clamp(360, 4320);
        self
    }
}

/// Public account data only; tokens are in the OS credential store.
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Accounts {
    pub profiles: Vec<Profile>,
    pub selected: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ServerEntry {
    pub name: String,
    pub address: String,
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn open() -> Self {
        let dir = directories::ProjectDirs::from("", "", "CookieClient")
            .map(|d| d.config_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("config"));
        Self { dir }
    }

    #[cfg(test)]
    pub fn at(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn load_settings(&self) -> (Settings, Option<String>) {
        let (settings, warning): (Settings, _) = self.load("settings.json");
        (settings.validated(), warning)
    }

    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        self.save("settings.json", settings)
    }

    /// Game files. `data_dir` in the settings overrides the default.
    pub fn data_dir(&self, custom: &str) -> PathBuf {
        match custom.trim() {
            "" => self.dir.join("data"),
            path => PathBuf::from(path),
        }
    }

    pub fn load_instances(&self) -> (Vec<Instance>, Option<String>) {
        self.load("instances.json")
    }

    pub fn save_instances(&self, instances: &[Instance]) -> io::Result<()> {
        self.save("instances.json", &instances)
    }

    pub fn load_accounts(&self) -> (Accounts, Option<String>) {
        self.load("accounts.json")
    }

    pub fn save_accounts(&self, accounts: &Accounts) -> io::Result<()> {
        self.save("accounts.json", accounts)
    }

    pub fn load_servers(&self) -> (Vec<ServerEntry>, Option<String>) {
        self.load("servers.json")
    }

    pub fn save_servers(&self, servers: &[ServerEntry]) -> io::Result<()> {
        self.save("servers.json", &servers)
    }

    fn load<T: DeserializeOwned + Default>(&self, name: &str) -> (T, Option<String>) {
        let path = self.dir.join(name);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return (T::default(), None),
            Err(e) => return (T::default(), Some(format!("Cannot read {name}: {e}"))),
        };
        match serde_json::from_str(&text) {
            Ok(value) => (value, None),
            Err(error) => {
                let backup = path.with_extension("json.broken");
                let note = match fs::rename(&path, &backup) {
                    Ok(()) => format!(
                        "{name} was damaged; a copy was kept as {}",
                        backup.display()
                    ),
                    Err(e) => format!("{name} is damaged and could not be kept: {e}"),
                };
                tracing::warn!("{note} ({error})");
                (T::default(), Some(note))
            }
        }
    }

    /// Writes to a temporary file first so a crash cannot leave half a file.
    fn save<T: Serialize>(&self, name: &str, value: &T) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let temporary = self.dir.join(format!("{name}.tmp"));
        fs::write(&temporary, serde_json::to_string_pretty(value)?)?;
        fs::rename(temporary, self.dir.join(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("cookie-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Store::at(dir)
    }

    #[test]
    fn settings_round_trip_and_validation() {
        let store = store("roundtrip");
        let settings = Settings {
            fps_limit: 9999,
            vsync: false,
            ..Settings::default()
        };
        store.save_settings(&settings).unwrap();
        store.save_settings(&settings).unwrap(); // overwrite must work too
        let (loaded, warning) = store.load_settings();
        assert_eq!(loaded.fps_limit, *FPS_RANGE.end());
        assert!(!loaded.vsync && warning.is_none());
    }

    #[test]
    fn broken_file_is_backed_up() {
        let store = store("broken");
        fs::create_dir_all(store.dir()).unwrap();
        fs::write(store.dir().join("settings.json"), "{ nope").unwrap();
        let (loaded, warning) = store.load_settings();
        assert_eq!(loaded, Settings::default());
        assert!(warning.is_some());
        assert!(store.dir().join("settings.json.broken").exists());
    }
}
