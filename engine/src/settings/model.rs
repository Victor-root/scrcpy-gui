//! The persisted settings and the rules that keep them coherent.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::scrcpy::config::ScrcpyConfig;

/// How many wireless endpoints the "recent devices" list keeps.
const HISTORY_LIMIT: usize = 10;

/// Last known screen position of a mirror window. Kept per device because
/// different devices (a phone, a tablet) produce very differently sized
/// windows: one shared position would reopen an unrelated device's window
/// mostly off-screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPosition {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The session options every new session starts from.
    pub config: ScrcpyConfig,
    pub window_positions: HashMap<String, WindowPosition>,
    /// Wireless `ip:port` endpoints connected to before, most recent first.
    pub recent_connections: Vec<String>,
    pub onboarding_done: bool,
    /// Preferences that belong to the front end (theme, language, layout...),
    /// stored as-is so a UI can persist its own choices without the engine
    /// knowing what they mean.
    pub ui: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            config: ScrcpyConfig::app_defaults(),
            window_positions: HashMap::new(),
            recent_connections: Vec::new(),
            onboarding_done: false,
            ui: Map::new(),
        }
    }
}

impl Settings {
    fn remembers_window_position(&self) -> bool {
        self.config.remember_window_position != Some(false)
    }

    /// Where to reopen `device`'s mirror window, unless remembering is off.
    pub fn window_position(&self, device: &str) -> Option<WindowPosition> {
        if !self.remembers_window_position() {
            return None;
        }
        self.window_positions.get(device).copied()
    }

    /// Records where `device`'s mirror window was left, unless remembering is
    /// off. Returns whether anything changed.
    pub fn remember_window_position(&mut self, device: &str, position: WindowPosition) -> bool {
        if !self.remembers_window_position() {
            return false;
        }
        self.window_positions.insert(device.to_string(), position) != Some(position)
    }

    /// Adds an `ip:port` to the recent list (most recent first, no duplicates,
    /// capped). Anything without a port is not a wireless endpoint and is ignored.
    pub fn remember_connection(&mut self, endpoint: &str) {
        if !endpoint.contains(':') {
            return;
        }
        self.recent_connections.retain(|known| known != endpoint);
        self.recent_connections.insert(0, endpoint.to_string());
        self.recent_connections.truncate(HISTORY_LIMIT);
    }

    pub fn clear_recent_connections(&mut self) {
        self.recent_connections.clear();
    }

    /// The options for a new session on `device`: the saved ones, plus the
    /// position this device's window was last left at.
    pub fn session_config(&self, device: &str) -> ScrcpyConfig {
        let position = self.window_position(device);
        ScrcpyConfig {
            device: device.to_string(),
            window_x: position.map(|p| p.x),
            window_y: position.map(|p| p.y),
            ..self.config.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults_match_a_fresh_install() {
        let settings = Settings::default();
        assert_eq!(settings.config.bitrate, Some(8));
        assert_eq!(settings.config.session_mode, "mirror");
        assert_eq!(settings.config.vsync, Some(true));
        assert!(!settings.onboarding_done);
        assert!(settings.recent_connections.is_empty());
    }

    #[test]
    fn test_remember_connection_keeps_most_recent_first_without_duplicates() {
        let mut settings = Settings::default();
        settings.remember_connection("192.168.1.20:5555");
        settings.remember_connection("192.168.1.21:5555");
        settings.remember_connection("192.168.1.20:5555");
        assert_eq!(
            settings.recent_connections,
            vec!["192.168.1.20:5555", "192.168.1.21:5555"]
        );
    }

    #[test]
    fn test_remember_connection_ignores_endpoints_without_a_port() {
        let mut settings = Settings::default();
        settings.remember_connection("0123456789ABCDEF");
        assert!(settings.recent_connections.is_empty());
    }

    #[test]
    fn test_remember_connection_is_capped() {
        let mut settings = Settings::default();
        for last_octet in 0..15 {
            settings.remember_connection(&format!("10.0.0.{}:5555", last_octet));
        }
        assert_eq!(settings.recent_connections.len(), HISTORY_LIMIT);
        assert_eq!(settings.recent_connections[0], "10.0.0.14:5555");
    }

    #[test]
    fn test_window_positions_are_per_device() {
        let mut settings = Settings::default();
        assert!(settings.remember_window_position("phone", WindowPosition { x: 10, y: 20 }));
        assert!(settings.remember_window_position("tablet", WindowPosition { x: -300, y: 40 }));
        assert_eq!(
            settings.window_position("phone"),
            Some(WindowPosition { x: 10, y: 20 })
        );
        assert_eq!(
            settings.window_position("tablet"),
            Some(WindowPosition { x: -300, y: 40 })
        );
        assert_eq!(settings.window_position("unknown"), None);
    }

    #[test]
    fn test_remembering_the_same_position_again_changes_nothing() {
        let mut settings = Settings::default();
        let position = WindowPosition { x: 1, y: 2 };
        assert!(settings.remember_window_position("phone", position));
        assert!(!settings.remember_window_position("phone", position));
    }

    #[test]
    fn test_window_positions_are_ignored_when_remembering_is_off() {
        let mut settings = Settings::default();
        settings.config.remember_window_position = Some(false);
        assert!(!settings.remember_window_position("phone", WindowPosition { x: 1, y: 2 }));
        assert_eq!(settings.window_position("phone"), None);
    }

    #[test]
    fn test_session_config_carries_the_saved_window_position() {
        let mut settings = Settings::default();
        settings.remember_window_position("phone", WindowPosition { x: 40, y: 50 });
        let config = settings.session_config("phone");
        assert_eq!(config.device, "phone");
        assert_eq!((config.window_x, config.window_y), (Some(40), Some(50)));
        assert_eq!(config.bitrate, Some(8));

        let other = settings.session_config("tablet");
        assert_eq!((other.window_x, other.window_y), (None, None));
    }

    #[test]
    fn test_partial_settings_fill_in_the_rest_with_defaults() {
        let settings: Settings =
            serde_json::from_str(r#"{ "onboardingDone": true, "config": { "bitrate": 20 } }"#)
                .unwrap();
        assert!(settings.onboarding_done);
        assert_eq!(settings.config.bitrate, Some(20));
        assert_eq!(settings.config.session_mode, "mirror");
        assert!(settings.recent_connections.is_empty());
    }
}
