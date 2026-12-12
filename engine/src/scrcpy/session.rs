//! Starting, supervising and stopping scrcpy sessions.

use crate::events::Events;
use crate::paths::get_binary_path;
use crate::process::create_command;
#[cfg(target_os = "windows")]
use crate::process::CREATE_NO_WINDOW;
use crate::scrcpy::args::build_scrcpy_args;
use crate::scrcpy::audio::{is_audio_codec_error, AUDIO_FALLBACK_CHAIN};
use crate::scrcpy::config::ScrcpyConfig;
use crate::state::ScrcpyState;
use crate::window::position::{resolve_window_pos_to_persist, try_capture_window_pos};
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command as StdCommand, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::time::Duration;

/// Emits the resolved window position (when one was captured) followed by the
/// session-stopped status. Shared by every monitor-loop exit path.
pub(crate) fn emit_window_pos_and_stop(
    events: &Events,
    device: &str,
    requested: Option<(i32, i32)>,
    first: Option<(i32, i32)>,
    last: Option<(i32, i32)>,
) {
    if let Some(last) = last {
        let (x, y) = resolve_window_pos_to_persist(requested, first, last);
        events.window_pos(device, x, y);
    }
    events.session(device, false);
}

pub(crate) async fn spawn_scrcpy_streams(
    events: &Events,
    exe_path: &str,
    adb_exe_path: &str,
    server_path: Option<&str>,
    args: &[String],
    vsync: bool,
) -> Result<(tokio::process::Child, Arc<AtomicBool>), String> {
    let command_str = format!("> scrcpy {}", args.join(" "));
    events.log(command_str);

    let mut command = create_command(exe_path);
    command.args(args);
    command.env("ADB", adb_exe_path);
    if let Some(sp) = server_path {
        if Path::new(sp).exists() {
            command.env("SCRCPY_SERVER_PATH", sp);
        }
    }
    // scrcpy 4.0 migrated from SDL2 to SDL3, which leaves the renderer's VSync
    // disabled by default and reintroduced screen tearing for users who had
    // none on scrcpy 3.x (SDL2). Re-assert VSync through SDL's hint env var so
    // the renderer syncs to the display refresh; "0" lets the user opt out
    // (slightly lower input latency) via the in-app toggle.
    command.env("SDL_RENDER_VSYNC", if vsync { "1" } else { "0" });
    command.stdout(Stdio::piped());
    command.stderr(Stdio::piped());

    let mut child = command.spawn().map_err(|e| e.to_string())?;

    let stdout = child.stdout.take().expect("Failed to capture stdout");
    let stderr = child.stderr.take().expect("Failed to capture stderr");

    let audio_error_flag = Arc::new(AtomicBool::new(false));

    let events_stdout = events.clone();
    tokio::spawn(async move {
        let reader = BufReader::new(stdout);
        let mut lines = reader.lines();
        let mut buffer = Vec::new();
        let mut interval = tokio::time::interval(Duration::from_millis(100));

        loop {
            tokio::select! {
                line_res = lines.next_line() => {
                    match line_res {
                        Ok(Some(line)) => buffer.push(line),
                        Ok(None) => break,
                        Err(_) => break,
                    }
                }
                _ = interval.tick() => {
                    if !buffer.is_empty() {
                        let combined = buffer.join("\n");
                        events_stdout.log(combined);
                        buffer.clear();
                    }
                }
            }
        }
        if !buffer.is_empty() {
            events_stdout.log(buffer.join("\n"));
        }
    });

    let events_stderr = events.clone();
    let flag_clone = audio_error_flag.clone();
    tokio::spawn(async move {
        let reader = BufReader::new(stderr);
        let mut lines = reader.lines();
        let mut buffer = Vec::new();
        let mut interval = tokio::time::interval(Duration::from_millis(100));

        loop {
            tokio::select! {
                line_res = lines.next_line() => {
                    match line_res {
                        Ok(Some(line)) => {
                            if is_audio_codec_error(&line) {
                                flag_clone.store(true, Ordering::SeqCst);
                            }
                            buffer.push(line);
                        }
                        Ok(None) => break,
                        Err(_) => break,
                    }
                }
                _ = interval.tick() => {
                    if !buffer.is_empty() {
                        let combined = buffer.join("\n");
                        events_stderr.log(combined);
                        buffer.clear();
                    }
                }
            }
        }
        if !buffer.is_empty() {
            events_stderr.log(buffer.join("\n"));
        }
    });

    Ok((child, audio_error_flag))
}

pub(crate) enum AttemptOutcome {
    Exited(String),
    WaitError(String),
    UserStopped,
}

pub async fn run_scrcpy(
    events: &Events,
    state: &Arc<ScrcpyState>,
    config: ScrcpyConfig,
) -> Result<(), String> {
    let video_dir = dirs::video_dir().map(|p| p.to_string_lossy().to_string());

    let exe_path = get_binary_path("scrcpy", config.scrcpy_path.clone());

    // Log the session details for the user
    let mode_label = match config.session_mode.as_str() {
        "camera" => "Camera Mode",
        "desktop" => "Desktop Mode",
        _ => "Screen Mirroring",
    };

    let res_label = config
        .res
        .as_ref()
        .map(|r| if r == "0" { "Original" } else { r })
        .unwrap_or("Original");
    let bitrate_label = format!("{}Mbps", config.bitrate.unwrap_or(8));
    let fps_label = format!("{}fps", config.fps.unwrap_or(60));

    events.log(format!("[SYSTEM] Starting {} session...", mode_label));
    events.log(format!(
        "[SYSTEM] Target: {} | Config: {} @ {}, {}",
        config.device, res_label, bitrate_label, fps_label
    ));

    if config.record.unwrap_or(false) {
        let path = config
            .record_path
            .as_ref()
            .map(|p| if p.is_empty() { "Videos" } else { p })
            .unwrap_or("Videos");
        events.log(format!("[SYSTEM] Recording enabled -> output to {}", path));
    }

    let adb_exe_path = get_binary_path("adb", config.scrcpy_path.clone());
    let server_path = if !exe_path.is_empty() && exe_path != "scrcpy" {
        Path::new(&exe_path)
            .parent()
            .map(|p| p.join("scrcpy-server").to_string_lossy().to_string())
    } else {
        None
    };

    events.log(format!("[SYSTEM] Using scrcpy: {}", exe_path));
    events.log(format!("[SYSTEM] Using adb: {}", adb_exe_path));

    // Decide whether automatic audio codec fallback should kick in on errors.
    let audio_enabled = config.audio_enabled.unwrap_or(true);
    let audio_codec_mode = config.audio_codec.as_deref().unwrap_or("auto").trim();
    let should_auto_fallback = audio_enabled
        && (audio_codec_mode.is_empty() || audio_codec_mode.eq_ignore_ascii_case("auto"));

    // First attempt: honour the user's audio codec choice. In "auto" mode this
    // launches without --audio-codec, matching the previous default behaviour.
    let initial_args = build_scrcpy_args(&config, video_dir.clone(), None);

    let (child, audio_error_flag) = spawn_scrcpy_streams(
        events,
        &exe_path,
        &adb_exe_path,
        server_path.as_deref(),
        &initial_args,
        config.vsync.unwrap_or(true),
    )
    .await?;

    let initial_scrcpy_pid = child.id();
    state
        .processes
        .lock()
        .unwrap()
        .insert(config.device.clone(), child);
    events.session(&config.device, true);

    // Monitor for exit (and orchestrate the audio codec fallback chain)
    let device_mon = config.device.clone();
    let events_mon = events.clone();
    let state_mon = state.clone();
    let video_dir_mon = video_dir;
    let exe_path_mon = exe_path;
    let adb_exe_path_mon = adb_exe_path;
    let server_path_mon = server_path;
    let config_mon = config.clone();

    // Position we asked scrcpy to open at this launch (if any). Used to learn
    // the decoration offset so the saved position round-trips exactly. See
    // resolve_window_pos_to_persist.
    let requested_pos: Option<(i32, i32)> = match (config_mon.window_x, config_mon.window_y) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    };
    // Only track and persist the position for windowed mirror sessions. A
    // fullscreen session has no meaningful position (it would report the
    // monitor origin, e.g. 0,0), and camera/desktop sessions must not overwrite
    // the mirror window's remembered position.
    let track_pos = config_mon.session_mode == "mirror" && !config_mon.fullscreen.unwrap_or(false);

    tokio::spawn(async move {
        let mut current_audio_flag = audio_error_flag;
        let mut chain_index: usize = 0;
        let mut current_scrcpy_pid = initial_scrcpy_pid;
        let mut first_window_pos: Option<(i32, i32)> = None;
        let mut last_window_pos: Option<(i32, i32)> = None;

        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;

            // Sample the live window position on every tick. This is the only
            // path that can catch a move made right before the user closes the
            // mirror window itself (rather than through stop_scrcpy, which
            // grabs its own guaranteed-fresh sample): SDL destroys the window
            // before the process exits, so by the time that exit is detected
            // below the position is unreadable, and this periodic sample is
            // all that is left to persist. Sampling every tick instead of
            // every few seconds keeps that worst case down to ~500ms stale
            // instead of several seconds.
            if track_pos {
                if let Some(pid) = current_scrcpy_pid {
                    if let Some(pos) = try_capture_window_pos(pid) {
                        if first_window_pos.is_none() {
                            first_window_pos = Some(pos);
                        }
                        last_window_pos = Some(pos);
                    }
                }
            }

            let outcome = {
                let mut processes = state_mon.processes.lock().unwrap();
                match processes.get_mut(&device_mon) {
                    Some(child) => match child.try_wait() {
                        Ok(Some(status)) => {
                            processes.remove(&device_mon);
                            Some(AttemptOutcome::Exited(status.to_string()))
                        }
                        Ok(None) => None,
                        Err(e) => {
                            processes.remove(&device_mon);
                            Some(AttemptOutcome::WaitError(e.to_string()))
                        }
                    },
                    None => Some(AttemptOutcome::UserStopped),
                }
            };

            let outcome = match outcome {
                Some(o) => o,
                None => continue,
            };

            match outcome {
                AttemptOutcome::WaitError(e) => {
                    events_mon.log(format!("[SYSTEM] Error waiting for scrcpy: {}", e));
                    emit_window_pos_and_stop(
                        &events_mon,
                        &device_mon,
                        requested_pos,
                        first_window_pos,
                        last_window_pos,
                    );
                    break;
                }
                AttemptOutcome::UserStopped => {
                    // stop_scrcpy grabs one last, guaranteed-fresh sample right
                    // before killing the process -- prefer it over our own
                    // periodic sample, which can be up to ~3s stale if the
                    // window was moved and closed in the same breath.
                    let fresh_pos = state_mon
                        .final_capture_hint
                        .lock()
                        .unwrap()
                        .remove(&device_mon);
                    let pos_to_persist = fresh_pos.or(last_window_pos);
                    emit_window_pos_and_stop(
                        &events_mon,
                        &device_mon,
                        requested_pos,
                        first_window_pos,
                        pos_to_persist,
                    );
                    break;
                }
                AttemptOutcome::Exited(status) => {
                    events_mon.log(format!(
                        "[SYSTEM] Scrcpy process exited with status: {}",
                        status
                    ));

                    // Give stream reader tasks a moment to flush remaining stderr
                    // lines (the audio error pattern may still be in flight).
                    tokio::time::sleep(Duration::from_millis(250)).await;

                    let audio_failed = current_audio_flag.load(Ordering::SeqCst);

                    if should_auto_fallback
                        && audio_failed
                        && chain_index < AUDIO_FALLBACK_CHAIN.len()
                    {
                        let next_codec = AUDIO_FALLBACK_CHAIN[chain_index];
                        events_mon.log(format!(
                            "[SYSTEM] Default audio codec failed, retrying with {}...",
                            next_codec.to_uppercase()
                        ));

                        let new_args =
                            build_scrcpy_args(&config_mon, video_dir_mon.clone(), Some(next_codec));

                        match spawn_scrcpy_streams(
                            &events_mon,
                            &exe_path_mon,
                            &adb_exe_path_mon,
                            server_path_mon.as_deref(),
                            &new_args,
                            config_mon.vsync.unwrap_or(true),
                        )
                        .await
                        {
                            Ok((new_child, new_flag)) => {
                                current_scrcpy_pid = new_child.id();
                                // New window: re-learn its decoration offset by
                                // resampling this attempt from scratch. Clear the
                                // last sample too, so we never persist the old
                                // window's position with the new (unlearned)
                                // offset if this attempt closes before its first
                                // sample.
                                first_window_pos = None;
                                last_window_pos = None;
                                state_mon
                                    .processes
                                    .lock()
                                    .unwrap()
                                    .insert(device_mon.clone(), new_child);
                                current_audio_flag = new_flag;
                                chain_index += 1;
                                continue;
                            }
                            Err(e) => {
                                events_mon.log(format!("[SYSTEM] Failed to spawn retry: {}", e));
                                emit_window_pos_and_stop(
                                    &events_mon,
                                    &device_mon,
                                    requested_pos,
                                    first_window_pos,
                                    last_window_pos,
                                );
                                break;
                            }
                        }
                    } else if should_auto_fallback && audio_failed {
                        events_mon.log("[SYSTEM] No compatible audio codec found. Consider disabling audio forwarding.".to_string(),
                        );
                        emit_window_pos_and_stop(
                            &events_mon,
                            &device_mon,
                            requested_pos,
                            first_window_pos,
                            last_window_pos,
                        );
                        break;
                    } else {
                        emit_window_pos_and_stop(
                            &events_mon,
                            &device_mon,
                            requested_pos,
                            first_window_pos,
                            last_window_pos,
                        );
                        break;
                    }
                }
            }
        }
    });

    Ok(())
}

pub async fn stop_scrcpy(state: &ScrcpyState, device: String) -> Result<(), String> {
    let child = {
        let mut processes = state.processes.lock().unwrap();
        processes.remove(&device)
    };

    if let Some(mut c) = child {
        if let Some(pid) = c.id() {
            // Grab the window's position now, one last time, before it's
            // killed: this is the only moment it's guaranteed to still be
            // exactly where the user left it. The run_scrcpy monitor loop
            // only refreshes its own sample every ~3s, so stopping right
            // after a move could otherwise persist a stale, pre-move spot.
            if let Some(pos) = try_capture_window_pos(pid) {
                state
                    .final_capture_hint
                    .lock()
                    .unwrap()
                    .insert(device.clone(), pos);
            }

            #[cfg(target_os = "windows")]
            {
                let _ = StdCommand::new("taskkill")
                    .args(&["/PID", &pid.to_string()])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output();
            }

            #[cfg(not(target_os = "windows"))]
            {
                // Try graceful termination first via SIGTERM
                let _ = StdCommand::new("kill").arg(pid.to_string()).output();
            }

            // Give it a moment to finalize, but don't block too long
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        } else {
            let _ = c.kill().await;
        }
    }
    Ok(())
}
