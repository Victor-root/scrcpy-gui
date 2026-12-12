//! The settings of one scrcpy session.

use serde::Deserialize;

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ScrcpyConfig {
    pub device: String,
    pub session_mode: String,
    // ... other fields matching JS ...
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
}
