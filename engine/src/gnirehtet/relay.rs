//! Reverse tethering ("internet sharing") through the Gnirehtet relay server.

use crate::events::{Event, Events};
use crate::outcome::{Outcome, ToolStatus};
use crate::paths::get_binary_path;
use crate::process::create_command;
use crate::state::GnirehtetState;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command as TokioCommand;
use tokio::time::Duration;

// The gnirehtet binary resolves gnirehtet.apk relative to its current
// working directory, not its own executable path, so "install" would
// silently fail to find the bundled apk unless we override its location
// through this environment variable (supported since gnirehtet-rust).
pub(crate) fn gnirehtet_command(gnirehtet_path: &str, adb_path: &str) -> TokioCommand {
    let mut cmd = create_command(gnirehtet_path);
    cmd.env("ADB", adb_path);
    if let Some(parent) = Path::new(gnirehtet_path).parent() {
        if !parent.as_os_str().is_empty() {
            cmd.env("GNIREHTET_APK", parent.join("gnirehtet.apk"));
        }
    }
    cmd
}

// Forwards the relay's own output to the log panel. When `ready` is set, also
// watches for the relay's "Relay server started" line and wakes up any
// waiter as soon as it appears, instead of guessing with a fixed delay.
pub(crate) fn pipe_gnirehtet_output(
    events: &Events,
    stdout: Option<tokio::process::ChildStdout>,
    stderr: Option<tokio::process::ChildStderr>,
    ready: Option<Arc<tokio::sync::Notify>>,
) {
    if let Some(stdout) = stdout {
        let events = events.clone();
        let ready = ready.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(ready) = &ready {
                    if line.contains("Relay server started") {
                        ready.notify_one();
                    }
                }
                events.log(format!("[GNIREHTET] {}", line));
            }
        });
    }
    if let Some(stderr) = stderr {
        let events = events.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(ready) = &ready {
                    if line.contains("Relay server started") {
                        ready.notify_one();
                    }
                }
                events.log(format!("[GNIREHTET] {}", line));
            }
        });
    }
}

// Stops reverse tethering for a single device and, once no device still
// uses it, tears down the shared relay server. Internet sharing is
// independent of any mirror session, so this only runs from an explicit
// stop_reverse_tethering call (or when a device disconnects, from the
// frontend) rather than being tied to run_scrcpy's lifecycle.
pub(crate) async fn deactivate_gnirehtet_device(
    events: &Events,
    gnirehtet_state: &GnirehtetState,
    device: &str,
    custom_path: Option<String>,
) {
    let was_active = gnirehtet_state
        .active_devices
        .lock()
        .unwrap()
        .remove(device);
    if !was_active {
        return;
    }

    let adb_path = get_binary_path("adb", custom_path.clone());
    let gnirehtet_path = get_binary_path("gnirehtet", custom_path);

    events.log(format!(
        "[GNIREHTET] Stopping internet sharing for {}...",
        device
    ));
    let _ = gnirehtet_command(&gnirehtet_path, &adb_path)
        .arg("stop")
        .arg(device)
        .output()
        .await;

    let relay_child = {
        let still_in_use = !gnirehtet_state.active_devices.lock().unwrap().is_empty();
        if still_in_use {
            None
        } else {
            gnirehtet_state.relay.lock().unwrap().take()
        }
    };

    if let Some(mut child) = relay_child {
        events.log(
            "[GNIREHTET] No device left using internet sharing, stopping relay server.".to_string(),
        );
        let _ = child.kill().await;
    }
}

pub async fn check_gnirehtet(custom_path: Option<String>) -> ToolStatus {
    let exe_path = get_binary_path("gnirehtet", custom_path);

    // Unlike scrcpy/adb, gnirehtet has no --help/--version flag: an unknown
    // argument exits 1, so probe with no arguments at all (it prints usage
    // and exits 0 in that case).
    let output = create_command(&exe_path).output().await;

    match output {
        Ok(o) if o.status.success() => ToolStatus {
            found: true,
            message: "Gnirehtet Ready".to_string(),
        },
        Ok(_) => ToolStatus {
            found: false,
            message: "Failed to start gnirehtet (Exit Code != 0)".to_string(),
        },
        Err(_) => ToolStatus {
            found: false,
            message: "Gnirehtet not found".to_string(),
        },
    }
}

pub async fn start_reverse_tethering(
    events: &Events,
    state: &Arc<GnirehtetState>,
    device: String,
    custom_path: Option<String>,
) -> Result<Outcome, String> {
    let adb_path = get_binary_path("adb", custom_path.clone());
    let gnirehtet_path = get_binary_path("gnirehtet", custom_path);

    // Lazily start the shared relay server; several devices can reuse the same
    // one. If a previous relay process has died without us noticing (e.g. it
    // crashed), treat it as absent so a fresh one gets spawned instead of
    // silently trying to talk to a dead process.
    let should_spawn_relay = {
        let mut relay_guard = state.relay.lock().unwrap();
        let is_dead = match relay_guard.as_mut() {
            Some(child) => matches!(child.try_wait(), Ok(Some(_)) | Err(_)),
            None => false,
        };
        if is_dead {
            *relay_guard = None;
        }
        relay_guard.is_none()
    };

    if should_spawn_relay {
        events.log("[GNIREHTET] Starting relay server...".to_string());

        let mut cmd = gnirehtet_command(&gnirehtet_path, &adb_path);
        cmd.arg("relay");
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start gnirehtet relay: {}", e))?;
        let ready = Arc::new(tokio::sync::Notify::new());
        pipe_gnirehtet_output(
            events,
            child.stdout.take(),
            child.stderr.take(),
            Some(ready.clone()),
        );
        *state.relay.lock().unwrap() = Some(child);

        // Wait for the relay's own readiness line instead of guessing with a
        // fixed delay; bounded so a wording change upstream can never hang this.
        if tokio::time::timeout(Duration::from_secs(3), ready.notified())
            .await
            .is_err()
        {
            events.log(
                "[GNIREHTET] Relay did not confirm readiness in time, continuing anyway..."
                    .to_string(),
            );
        }

        // Supervise the relay in the background: if it dies while devices are
        // still using it, clear their state instead of leaving the UI stuck
        // showing internet sharing as active.
        let state_mon = state.clone();
        let events_mon = events.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                let gnirehtet_state = &state_mon;
                let died = {
                    let mut relay_guard = gnirehtet_state.relay.lock().unwrap();
                    match relay_guard.as_mut() {
                        Some(child) => match child.try_wait() {
                            Ok(Some(_)) | Err(_) => {
                                *relay_guard = None;
                                true
                            }
                            Ok(None) => false,
                        },
                        None => true,
                    }
                };
                if died {
                    let had_active = {
                        let mut active = gnirehtet_state.active_devices.lock().unwrap();
                        let was_nonempty = !active.is_empty();
                        active.clear();
                        was_nonempty
                    };
                    if had_active {
                        events_mon.log("[GNIREHTET] Relay server stopped unexpectedly, internet sharing disabled.".to_string());
                        events_mon.emit(Event::RelayDown);
                    }
                    break;
                }
            }
        });
    }

    events.log(format!("[GNIREHTET] Installing client on {}...", device));
    let install_output = gnirehtet_command(&gnirehtet_path, &adb_path)
        .arg("install")
        .arg(&device)
        .output()
        .await;
    if let Ok(o) = &install_output {
        let out_text = String::from_utf8_lossy(&o.stdout).trim().to_string();
        let err_text = String::from_utf8_lossy(&o.stderr).trim().to_string();
        if !out_text.is_empty() {
            events.log(format!("[GNIREHTET] {}", out_text));
        }
        if !err_text.is_empty() {
            events.log(format!("[GNIREHTET] {}", err_text));
        }
    }

    events.log(format!(
        "[GNIREHTET] Requesting internet sharing for {}...",
        device
    ));
    let start_output = gnirehtet_command(&gnirehtet_path, &adb_path)
        .arg("start")
        .arg(&device)
        .output()
        .await
        .map_err(|e| format!("Failed to start gnirehtet client: {}", e))?;

    if !start_output.status.success() {
        let err_text = String::from_utf8_lossy(&start_output.stderr)
            .trim()
            .to_string();
        let message = if err_text.is_empty() {
            "gnirehtet start failed".to_string()
        } else {
            err_text
        };
        events.log(format!("[GNIREHTET] {}", message));
        return Ok(Outcome::failed(message));
    }

    state.active_devices.lock().unwrap().insert(device.clone());
    events.log(format!(
        "[GNIREHTET] Internet sharing active for {}. Accept the VPN prompt on the device if shown.",
        device
    ));

    Ok(Outcome::ok(""))
}

pub async fn stop_reverse_tethering(
    events: &Events,
    state: &GnirehtetState,
    device: String,
    custom_path: Option<String>,
) -> Result<(), String> {
    deactivate_gnirehtet_device(events, state, &device, custom_path).await;
    Ok(())
}
