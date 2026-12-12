//! The settings of one scrcpy session.

use serde::{Deserialize, Serialize};

/// The settings of one scrcpy session. An unset option means "leave it to
/// scrcpy's own default".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrcpyConfig {
    #[serde(default)]
    pub device: String,
    #[serde(default = "default_session_mode")]
    pub session_mode: String,
    pub bitrate: Option<u32>,
    pub fps: Option<u32>,
    pub stay_awake: Option<bool>,
    pub turn_off: Option<bool>,
    pub audio_enabled: Option<bool>,
    pub audio_codec: Option<String>,
    pub always_on_top: Option<bool>,
    pub fullscreen: Option<bool>,
    pub borderless: Option<bool>,
    pub record: Option<bool>,
    pub record_path: Option<String>,
    pub scrcpy_path: Option<String>,
    pub otg_pure: Option<bool>,
    pub camera_facing: Option<String>,
    pub camera_id: Option<String>,
    pub codec: Option<String>,
    pub camera_ar: Option<String>,
    pub camera_high_speed: Option<bool>,
    pub vd_width: Option<u32>,
    pub vd_height: Option<u32>,
    pub vd_dpi: Option<u32>,
    pub rotation: Option<String>,
    pub res: Option<String>,
    pub hid_keyboard: Option<bool>,
    pub hid_mouse: Option<bool>,
    /// Stops the mouse's hover/motion events from reaching the device (only
    /// clicks do) in scrcpy's default (non-HID) mouse mode, so passing the
    /// cursor over a button no longer triggers Android's real hover effect --
    /// something that never happens with actual touch input either. Off by
    /// default, matching scrcpy's own default behavior.
    pub disable_mouse_hover: Option<bool>,
    pub render_driver: Option<String>,
    // v4 features
    pub flex_display: Option<bool>,
    pub camera_torch: Option<bool>,
    pub camera_zoom: Option<f32>,
    pub background_color: Option<String>,
    pub keep_active: Option<bool>,
    /// Force SDL renderer VSync on/off (anti-tearing). scrcpy 4.0 (SDL3)
    /// disables renderer VSync by default; this re-asserts it via the SDL hint.
    pub vsync: Option<bool>,
    /// Last known screen position of the scrcpy mirror window. Captured (client
    /// area top-left) while a windowed session runs and restored via
    /// --window-x / --window-y on the next launch, so the window reopens where
    /// the user left it, including when relaunching borderless.
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    /// Whether the device clipboard should auto-sync to the computer's on every
    /// change. On by default, matching scrcpy's own default and the app's
    /// existing behavior; some users disable it because background clipboard
    /// changes on the device (keyboard suggestions, apps, ...) can otherwise
    /// silently clobber the computer clipboard while mirroring.
    pub clipboard_autosync: Option<bool>,
    /// Whether to remember each device's mirror window position and restore it
    /// on the next launch. On unless switched off: some users find a window
    /// that always reopens at scrcpy's default spot less surprising.
    pub remember_window_position: Option<bool>,
}

fn default_session_mode() -> String {
    "mirror".to_string()
}

impl ScrcpyConfig {
    /// The values a fresh install starts from.
    pub fn app_defaults() -> Self {
        Self {
            bitrate: Some(8),
            audio_enabled: Some(true),
            audio_codec: Some("auto".to_string()),
            res: Some("0".to_string()),
            vd_width: Some(1920),
            vd_height: Some(1080),
            vd_dpi: Some(420),
            camera_zoom: Some(1.0),
            vsync: Some(true),
            remember_window_position: Some(true),
            clipboard_autosync: Some(true),
            ..Self::empty()
        }
    }

    /// Nothing chosen: every option left to scrcpy.
    pub fn empty() -> Self {
        Self {
            device: String::new(),
            session_mode: default_session_mode(),
            bitrate: None,
            fps: None,
            stay_awake: None,
            turn_off: None,
            audio_enabled: None,
            audio_codec: None,
            always_on_top: None,
            fullscreen: None,
            borderless: None,
            record: None,
            record_path: None,
            scrcpy_path: None,
            otg_pure: None,
            camera_facing: None,
            camera_id: None,
            codec: None,
            camera_ar: None,
            camera_high_speed: None,
            vd_width: None,
            vd_height: None,
            vd_dpi: None,
            rotation: None,
            res: None,
            hid_keyboard: None,
            hid_mouse: None,
            disable_mouse_hover: None,
            render_driver: None,
            flex_display: None,
            camera_torch: None,
            camera_zoom: None,
            background_color: None,
            keep_active: None,
            vsync: None,
            window_x: None,
            window_y: None,
            clipboard_autosync: None,
            remember_window_position: None,
        }
    }
}
