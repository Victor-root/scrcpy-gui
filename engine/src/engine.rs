use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::events::Events;
use crate::scrcpy::config::ScrcpyConfig;
use crate::state::{GnirehtetState, ScrcpyState};
use crate::{adb, gnirehtet, install, scrcpy, window};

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

    pub async fn adb_connect(
        &self,
        ip: String,
        custom_path: Option<String>,
        silent: Option<bool>,
    ) -> Result<serde_json::Value, String> {
        adb::connection::adb_connect(&self.events, ip, custom_path, silent).await
    }

    pub async fn adb_pair(
        &self,
        ip: String,
        code: String,
        custom_path: Option<String>,
    ) -> Result<serde_json::Value, String> {
        adb::connection::adb_pair(&self.events, ip, code, custom_path).await
    }

    pub async fn kill_adb(&self, custom_path: Option<String>) -> Result<serde_json::Value, String> {
        adb::connection::kill_adb(&self.events, custom_path).await
    }

    pub async fn run_scrcpy(&self, config: ScrcpyConfig) -> Result<(), String> {
        scrcpy::session::run_scrcpy(&self.events, &self.scrcpy, config).await
    }

    pub async fn stop_scrcpy(&self, device: String) -> Result<(), String> {
        scrcpy::session::stop_scrcpy(&self.scrcpy, device).await
    }

    pub fn recenter_device(&self, device: &str) {
        window::recenter::recenter_device(&self.scrcpy, device);
    }

    /// Recentres the mirror window the user is looking at, if any.
    pub fn recenter_active(&self) {
        if let Some(device) = window::target::resolve_target_device(&self.scrcpy) {
            window::recenter::recenter_device(&self.scrcpy, &device);
        }
    }

    /// Screenshots the mirror window the user is looking at to the clipboard
    /// and reports the outcome in the log.
    pub fn screenshot_active(&self) {
        let Some(device) = window::target::resolve_target_device(&self.scrcpy) else {
            return;
        };
        let message = if window::screenshot::screenshot_device(&self.scrcpy, &device) {
            "[SYSTEM] Screenshot copied to clipboard"
        } else {
            "[SYSTEM] Screenshot failed"
        };
        self.events.log(message);
    }

    pub fn set_active_device(&self, device: Option<String>) {
        window::target::set_active_device(&self.scrcpy, device);
    }

    pub async fn start_reverse_tethering(
        &self,
        device: String,
        custom_path: Option<String>,
    ) -> Result<serde_json::Value, String> {
        gnirehtet::relay::start_reverse_tethering(
            &self.events,
            &self.gnirehtet,
            device,
            custom_path,
        )
        .await
    }

    pub async fn stop_reverse_tethering(
        &self,
        device: String,
        custom_path: Option<String>,
    ) -> Result<(), String> {
        gnirehtet::relay::stop_reverse_tethering(&self.events, &self.gnirehtet, device, custom_path)
            .await
    }

    pub async fn download_scrcpy(&self) -> Result<(), String> {
        install::download::download_scrcpy(&self.events).await
    }

    pub async fn download_gnirehtet(&self) -> Result<(), String> {
        gnirehtet::download::download_gnirehtet(&self.events).await
    }

    /// Internet sharing must never outlive the app: call this on exit.
    pub fn shutdown(&self) {
        let relay = self.gnirehtet.relay.lock().unwrap().take();
        if let Some(mut child) = relay {
            let _ = child.start_kill();
        }
    }
}
