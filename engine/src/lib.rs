//! ScrcpyGUI engine: everything that drives adb, scrcpy and Gnirehtet, with no
//! dependency on any UI toolkit. A front end owns an [`Engine`], listens to the
//! [`Event`]s it emits and calls its methods.

mod events;
#[cfg(target_os = "windows")]
pub mod grab;
mod ops;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use tokio::process::Child;

pub use events::{Event, Events};
pub use ops::*;

pub struct ScrcpyState {
    pub processes: Mutex<HashMap<String, Child>>,
    pub active_device: Mutex<Option<String>>,
    /// A raw window position captured by `stop_scrcpy` right before it kills
    /// the process (the window is still exactly where the user left it at
    /// that instant), handed off to the run_scrcpy monitor loop so it can
    /// apply its already-learned decoration offset instead of persisting its
    /// own periodic sample, which can be a few seconds stale. See
    /// `resolve_window_pos_to_persist` in ops.rs.
    pub final_capture_hint: Mutex<HashMap<String, (i32, i32)>>,
}

#[derive(Default)]
pub struct GnirehtetState {
    pub relay: Mutex<Option<Child>>,
    pub active_devices: Mutex<HashSet<String>>,
}

/// The engine handle. Cheap to clone; every clone drives the same sessions.
/// Anything that needs session state or has to report progress lives here;
/// stateless helpers (device listing, adb commands, version checks) are plain
/// functions of this crate.
#[derive(Clone)]
pub struct Engine {
    events: Events,
    scrcpy: Arc<ScrcpyState>,
    gnirehtet: Arc<GnirehtetState>,
}

impl Engine {
    pub fn new(events: Events) -> Self {
        Self {
            events,
            scrcpy: Arc::new(ScrcpyState {
                processes: Mutex::new(HashMap::new()),
                active_device: Mutex::new(None),
                final_capture_hint: Mutex::new(HashMap::new()),
            }),
            gnirehtet: Arc::new(GnirehtetState::default()),
        }
    }

    pub fn events(&self) -> &Events {
        &self.events
    }

    pub fn scrcpy_state(&self) -> &Arc<ScrcpyState> {
        &self.scrcpy
    }

    pub async fn adb_connect(&self, ip: String, custom_path: Option<String>, silent: Option<bool>) -> Result<serde_json::Value, String> {
        ops::adb_connect(&self.events, ip, custom_path, silent).await
    }

    pub async fn adb_pair(&self, ip: String, code: String, custom_path: Option<String>) -> Result<serde_json::Value, String> {
        ops::adb_pair(&self.events, ip, code, custom_path).await
    }

    pub async fn kill_adb(&self, custom_path: Option<String>) -> Result<serde_json::Value, String> {
        ops::kill_adb(&self.events, custom_path).await
    }

    pub async fn run_scrcpy(&self, config: ScrcpyConfig) -> Result<(), String> {
        ops::run_scrcpy(&self.events, &self.scrcpy, config).await
    }

    pub async fn stop_scrcpy(&self, device: String) -> Result<(), String> {
        ops::stop_scrcpy(&self.scrcpy, device).await
    }

    pub fn recenter_device(&self, device: &str) {
        ops::recenter_device(&self.scrcpy, device);
    }

    /// Recentres the mirror window the user is looking at, if any.
    pub fn recenter_active(&self) {
        if let Some(device) = ops::resolve_target_device(&self.scrcpy) {
            ops::recenter_device(&self.scrcpy, &device);
        }
    }

    /// Screenshots the mirror window the user is looking at to the clipboard
    /// and reports the outcome in the log.
    pub fn screenshot_active(&self) {
        let Some(device) = ops::resolve_target_device(&self.scrcpy) else { return };
        let message = if ops::screenshot_device(&self.scrcpy, &device) {
            "[SYSTEM] Screenshot copied to clipboard"
        } else {
            "[SYSTEM] Screenshot failed"
        };
        self.events.log(message);
    }

    pub fn set_active_device(&self, device: Option<String>) {
        ops::set_active_device(&self.scrcpy, device);
    }

    pub async fn start_reverse_tethering(&self, device: String, custom_path: Option<String>) -> Result<serde_json::Value, String> {
        ops::start_reverse_tethering(&self.events, &self.gnirehtet, device, custom_path).await
    }

    pub async fn stop_reverse_tethering(&self, device: String, custom_path: Option<String>) -> Result<(), String> {
        ops::stop_reverse_tethering(&self.events, &self.gnirehtet, device, custom_path).await
    }

    pub async fn download_scrcpy(&self) -> Result<(), String> {
        ops::download_scrcpy(&self.events).await
    }

    pub async fn download_gnirehtet(&self) -> Result<(), String> {
        ops::download_gnirehtet(&self.events).await
    }

    /// Internet sharing must never outlive the app: call this on exit.
    pub fn shutdown(&self) {
        let relay = self.gnirehtet.relay.lock().unwrap().take();
        if let Some(mut child) = relay {
            let _ = child.start_kill();
        }
    }
}
