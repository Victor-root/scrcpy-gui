//! Loading and saving the settings file.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::model::Settings;

/// The settings, in memory and on disk. Every change is written straight away,
/// so a crash never loses more than the change being made.
pub struct SettingsStore {
    path: PathBuf,
    current: Mutex<Settings>,
}

impl SettingsStore {
    /// `~/.config/ScrcpyGUI/settings.json` or the platform's equivalent.
    pub fn default_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("ScrcpyGUI")
            .join("settings.json")
    }

    /// Reads the file at `path`. A missing file starts from the defaults; an
    /// unreadable one is kept aside as `settings.json.broken` before starting
    /// from the defaults, so nothing the user had is silently overwritten.
    pub fn load(path: PathBuf) -> Self {
        let settings = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| {
                let _ = fs::rename(&path, path.with_extension("json.broken"));
                Settings::default()
            }),
            Err(_) => Settings::default(),
        };
        Self {
            path,
            current: Mutex::new(settings),
        }
    }

    pub fn get(&self) -> Settings {
        self.current.lock().unwrap().clone()
    }

    /// Applies `change` and saves. Returns whether the settings actually
    /// changed: when they did not, nothing is written.
    pub fn update(&self, change: impl FnOnce(&mut Settings)) -> Result<bool, String> {
        let mut current = self.current.lock().unwrap();
        let before = current.clone();
        change(&mut current);
        let changed = *current != before;
        if changed {
            write_atomically(&self.path, &current)?;
        }
        Ok(changed)
    }
}

/// Writes to a sibling file and renames it over the target, so an interrupted
/// write cannot leave a half-written settings file.
fn write_atomically(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    let staging = path.with_extension("json.tmp");
    fs::write(&staging, text).map_err(|e| e.to_string())?;
    fs::rename(&staging, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::WindowPosition;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("scrcpy-engine-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_missing_file_starts_from_defaults() {
        let dir = temp_dir("missing");
        let store = SettingsStore::load(dir.join("settings.json"));
        assert_eq!(store.get(), Settings::default());
        assert!(!dir.join("settings.json").exists());
    }

    #[test]
    fn test_changes_survive_a_reload() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("nested").join("settings.json");
        let store = SettingsStore::load(path.clone());
        store
            .update(|s| {
                s.remember_connection("192.168.1.20:5555");
                s.remember_window_position("phone", WindowPosition { x: 5, y: 6 });
                s.config.bitrate = Some(32);
            })
            .unwrap();

        let reloaded = SettingsStore::load(path).get();
        assert_eq!(reloaded.recent_connections, vec!["192.168.1.20:5555"]);
        assert_eq!(
            reloaded.window_position("phone"),
            Some(WindowPosition { x: 5, y: 6 })
        );
        assert_eq!(reloaded.config.bitrate, Some(32));
    }

    #[test]
    fn test_an_unchanged_update_writes_nothing() {
        let dir = temp_dir("noop");
        let path = dir.join("settings.json");
        let store = SettingsStore::load(path.clone());
        store.update(|_| ()).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn test_unreadable_file_is_kept_aside() {
        let dir = temp_dir("broken");
        let path = dir.join("settings.json");
        fs::write(&path, "{ not json").unwrap();

        let store = SettingsStore::load(path.clone());
        assert_eq!(store.get(), Settings::default());
        assert_eq!(
            fs::read_to_string(dir.join("settings.json.broken")).unwrap(),
            "{ not json"
        );
    }

    #[test]
    fn test_no_staging_file_is_left_behind() {
        let dir = temp_dir("staging");
        let path = dir.join("settings.json");
        let store = SettingsStore::load(path.clone());
        store.update(|s| s.onboarding_done = true).unwrap();
        assert!(path.exists());
        assert!(!dir.join("settings.json.tmp").exists());
    }
}
