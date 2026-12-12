//! The engine handle: everything a front end calls.
//!
//! Two layers live here. The high-level methods (`refresh_devices`,
//! `start_session`, `connect_device`, ...) run on the saved settings and keep
//! the device list, so a front end only draws and forwards clicks. The
//! primitives below them (`adb_connect`, `run_scrcpy`, ...) take every input
//! explicitly and keep no memory.

mod devices;
mod sessions;
mod settings;

pub use sessions::ScrcpyStatus;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::devices::DeviceRegistry;
use crate::events::{Event, Events};
use crate::outcome::Outcome;
use crate::scrcpy::config::ScrcpyConfig;
use crate::settings::{SettingsStore, WindowPosition};
use crate::state::{GnirehtetState, ScrcpyState};
use crate::{adb, gnirehtet, install, scrcpy, window};

/// Where the engine keeps its files. Everything defaults to the platform's
/// usual place; tests and portable installs override it.
#[derive(Debug, Clone, Default)]
pub struct EngineOptions {
    pub settings_path: Option<PathBuf>,
}

struct Inner {
    events: Events,
    settings: Arc<SettingsStore>,
    scrcpy: Arc<ScrcpyState>,
    gnirehtet: Arc<GnirehtetState>,
    devices: Mutex<DeviceRegistry>,
    syncing: AtomicBool,
    monitoring_paused: AtomicBool,
    monitor_started: AtomicBool,
}

/// Cheap to clone; every clone drives the same sessions.
#[derive(Clone)]
pub struct Engine(Arc<Inner>);

impl Engine {
    /// `sink` receives every [`Event`] the engine raises, from any thread.
    /// Methods that start background work must be called from inside a Tokio
    /// runtime.
    pub fn new(options: EngineOptions, sink: impl Fn(Event) + Send + Sync + 'static) -> Self {
        let settings = Arc::new(SettingsStore::load(
            options
                .settings_path
                .unwrap_or_else(SettingsStore::default_path),
        ));

        // A mirror window's last position is remembered here, as the session
        // reports it, so that no front end has to.
        let remembered = settings.clone();
        let sink = Arc::new(sink);
        let events = Events::new(move |event| {
            if let Event::WindowPos { device, x, y } = &event {
                let position = WindowPosition { x: *x, y: *y };
                let changed = remembered
                    .update(|s| {
                        s.remember_window_position(device, position);
                    })
                    .unwrap_or(false);
                if changed {
                    sink(Event::SettingsChanged(Box::new(remembered.get())));
                }
            }
            sink(event);
        });

        Self(Arc::new(Inner {
            events,
            settings,
            scrcpy: Arc::new(ScrcpyState {
                processes: Mutex::new(HashMap::new()),
                active_device: Mutex::new(None),
                final_capture_hint: Mutex::new(HashMap::new()),
            }),
            gnirehtet: Arc::new(GnirehtetState::default()),
            devices: Mutex::new(DeviceRegistry::default()),
            syncing: AtomicBool::new(false),
            monitoring_paused: AtomicBool::new(false),
            monitor_started: AtomicBool::new(false),
        }))
    }

    pub fn scrcpy_state(&self) -> &Arc<ScrcpyState> {
        &self.0.scrcpy
    }

    // Primitives: explicit inputs, no memory.

    pub async fn adb_connect(
        &self,
        ip: String,
        custom_path: Option<String>,
        silent: Option<bool>,
    ) -> Result<Outcome, String> {
        adb::connection::adb_connect(&self.0.events, ip, custom_path, silent).await
    }

    pub async fn adb_pair(
        &self,
        ip: String,
        code: String,
        custom_path: Option<String>,
    ) -> Result<Outcome, String> {
        adb::connection::adb_pair(&self.0.events, ip, code, custom_path).await
    }

    pub async fn kill_adb(&self, custom_path: Option<String>) -> Result<Outcome, String> {
        adb::connection::kill_adb(&self.0.events, custom_path).await
    }

    pub async fn run_scrcpy(&self, config: ScrcpyConfig) -> Result<(), String> {
        scrcpy::session::run_scrcpy(&self.0.events, &self.0.scrcpy, config).await
    }

    pub async fn stop_scrcpy(&self, device: String) -> Result<(), String> {
        scrcpy::session::stop_scrcpy(&self.0.scrcpy, device).await
    }

    pub async fn download_scrcpy(&self) -> Result<(), String> {
        install::download::download_scrcpy(&self.0.events).await
    }

    pub async fn download_gnirehtet(&self) -> Result<(), String> {
        gnirehtet::download::download_gnirehtet(&self.0.events).await
    }

    pub async fn start_reverse_tethering(
        &self,
        device: String,
        custom_path: Option<String>,
    ) -> Result<Outcome, String> {
        let outcome = gnirehtet::relay::start_reverse_tethering(
            &self.0.events,
            &self.0.gnirehtet,
            device.clone(),
            custom_path,
        )
        .await?;
        if outcome.success {
            self.0.events.emit(Event::InternetSharing {
                device,
                active: true,
            });
        }
        Ok(outcome)
    }

    pub async fn stop_reverse_tethering(
        &self,
        device: String,
        custom_path: Option<String>,
    ) -> Result<(), String> {
        gnirehtet::relay::stop_reverse_tethering(
            &self.0.events,
            &self.0.gnirehtet,
            device.clone(),
            custom_path,
        )
        .await?;
        self.0.events.emit(Event::InternetSharing {
            device,
            active: false,
        });
        Ok(())
    }

    pub fn recenter_device(&self, device: &str) {
        window::recenter::recenter_device(&self.0.scrcpy, device);
    }

    /// Recentres the mirror window the user is looking at, if any.
    pub fn recenter_active(&self) {
        if let Some(device) = window::target::resolve_target_device(&self.0.scrcpy) {
            window::recenter::recenter_device(&self.0.scrcpy, &device);
        }
    }

    /// Screenshots the mirror window the user is looking at to the clipboard
    /// and reports the outcome in the log.
    pub fn screenshot_active(&self) {
        let Some(device) = window::target::resolve_target_device(&self.0.scrcpy) else {
            return;
        };
        let message = if window::screenshot::screenshot_device(&self.0.scrcpy, &device) {
            "[SYSTEM] Screenshot copied to clipboard"
        } else {
            "[SYSTEM] Screenshot failed"
        };
        self.0.events.log(message);
    }

    /// Tells the global shortcuts which device to act on when no mirror
    /// window has the focus.
    pub fn set_active_device(&self, device: Option<String>) {
        window::target::set_active_device(&self.0.scrcpy, device);
    }

    /// Internet sharing must never outlive the app: call this on exit.
    pub fn shutdown(&self) {
        let relay = self.0.gnirehtet.relay.lock().unwrap().take();
        if let Some(mut child) = relay {
            let _ = child.start_kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine_in(name: &str) -> (Engine, PathBuf) {
        let path = std::env::temp_dir()
            .join(format!("scrcpy-engine-mod-{}-{}", name, std::process::id()))
            .join("settings.json");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        (
            Engine::new(
                EngineOptions {
                    settings_path: Some(path.clone()),
                },
                |_| (),
            ),
            path,
        )
    }

    #[test]
    fn test_a_session_reports_its_window_position_and_the_engine_remembers_it() {
        let (engine, _) = engine_in("position");
        engine.0.events.window_pos("phone", 120, 80);

        let settings = engine.settings();
        assert_eq!(
            settings.window_position("phone"),
            Some(WindowPosition { x: 120, y: 80 })
        );
        assert_eq!(settings.session_config("phone").window_x, Some(120));
    }

    #[test]
    fn test_window_positions_are_not_remembered_when_switched_off() {
        let (engine, _) = engine_in("position-off");
        engine
            .update_settings(|s| s.config.remember_window_position = Some(false))
            .unwrap();
        engine.0.events.window_pos("phone", 120, 80);
        assert_eq!(engine.settings().window_position("phone"), None);
    }

    #[test]
    fn test_settings_changes_are_announced() {
        let announced = Arc::new(Mutex::new(0));
        let counter = announced.clone();
        let path = std::env::temp_dir()
            .join(format!("scrcpy-engine-mod-announce-{}", std::process::id()))
            .join("settings.json");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        let engine = Engine::new(
            EngineOptions {
                settings_path: Some(path),
            },
            move |event| {
                if matches!(event, Event::SettingsChanged(_)) {
                    *counter.lock().unwrap() += 1;
                }
            },
        );

        engine
            .update_settings(|s| s.onboarding_done = true)
            .unwrap();
        engine
            .update_settings(|s| s.onboarding_done = true)
            .unwrap();
        assert_eq!(*announced.lock().unwrap(), 1);
    }
}
