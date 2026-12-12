mod commands;
// Cross-platform global OS shortcuts (recentre, screenshot, and on Windows the
// borderless-window drag), wired to the engine.
mod shortcuts;

use scrcpy_engine::{Component, DownloadStage, Engine, EngineOptions, Event};
use serde_json::json;
use tauri::{Emitter, Manager};

#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;

/// The engine's events, forwarded to the webview under the names and shapes it
/// listens to. Events only the engine's own front ends use are not forwarded.
fn forward_event(app: &tauri::AppHandle, event: Event) {
    let _ = match event {
        Event::Log(message) => app.emit("scrcpy-log", message),
        Event::SessionStatus { device, running } => {
            app.emit("scrcpy-status", json!({ "device": device, "running": running }))
        }
        Event::WindowPos { device, x, y } => {
            app.emit("scrcpy-window-pos", json!({ "device": device, "x": x, "y": y }))
        }
        Event::Download { component, stage } => app.emit("scrcpy-status", download_status(component, stage)),
        Event::DownloadProgress { component, percent } => app.emit(
            match component {
                Component::Scrcpy => "download-progress",
                Component::Gnirehtet => "gnirehtet-download-progress",
            },
            json!({ "percent": percent }),
        ),
        Event::RelayDown => app.emit("scrcpy-status", json!({ "type": "gnirehtet-relay-down" })),
        Event::InternetSharing { .. }
        | Event::DevicesChanged(_)
        | Event::DeviceAdded { .. }
        | Event::DeviceRemoved { .. }
        | Event::DevicesSyncing(_)
        | Event::SettingsChanged(_) => Ok(()),
    };
}

fn download_status(component: Component, stage: DownloadStage) -> serde_json::Value {
    let suffix = match component {
        Component::Scrcpy => "",
        Component::Gnirehtet => "-gnirehtet",
    };
    let (kind, message) = match stage {
        DownloadStage::Fetching { platform } => ("downloading", format!("Fetching latest {} release...", platform)),
        DownloadStage::Extracting => ("downloading", "Extracting binaries...".to_string()),
        DownloadStage::Complete { path } => ("download-complete", path),
    };
    json!({ "type": format!("{}{}", kind, suffix), "success": true, "message": message })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Fix for white screen on Linux (Wayland/NVIDIA)
    #[cfg(target_os = "linux")]
    {
        if std::env::var("WEBKIT_DISABLE_COMPOSITING_MODE").is_err() {
            std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
        }

        // Workaround for AppImage blank UI on Fedora/Wayland
        // Preload the host's libwayland-client.so.0 to prevent conflicts with bundled version
        // Checking whether it is an AppImage or not by checking APPDIR environment variable
        if std::env::var("APPDIR").is_ok() && std::env::var("WAYLAND_DISPLAY").is_ok() {
            let preload = std::env::var("LD_PRELOAD").unwrap_or_default();
            if !preload.contains("libwayland-client.so.0") {
                // checking host native libwayland-client.so.0 is loaded or not by checking LD_PRELOAD environment variable
                let paths = [
                    "/usr/lib64/libwayland-client.so.0",
                    "/usr/lib/x86_64-linux-gnu/libwayland-client.so.0",
                    "/usr/lib/libwayland-client.so.0",
                ];
                for path in paths {
                    // if host native libwayland-client.so.0 is found it will be loaded instead of bundled version
                    if std::path::Path::new(path).exists() {
                        let mut new_preload = preload;
                        if !new_preload.is_empty() {
                            new_preload.push(':');
                        }
                        new_preload.push_str(path);
                        std::env::set_var("LD_PRELOAD", &new_preload);

                        let current_exe = std::env::current_exe().unwrap_or_else(|_| {
                            std::path::PathBuf::from(std::env::args().next().unwrap())
                        });
                        let mut cmd = std::process::Command::new(current_exe);
                        cmd.args(std::env::args().skip(1));
                        let _ = cmd.exec();
                        break;
                    }
                }
            }
        }
    }

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        // The global-shortcut plugin must be registered on the builder (its
        // setup wires the OS hotkey manager on the main thread). Individual
        // shortcuts are registered below in setup.
        .plugin(shortcuts::plugin())
        // Remember the main window's size, position and maximized state across
        // restarts. Must be added here, before .setup(), because tauri builds
        // config-defined windows (like "main") before the setup closure runs;
        // registering the plugin inside setup() would miss restoring them. The
        // splashscreen is a transient window and must be excluded from tracking.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::POSITION
                        | tauri_plugin_window_state::StateFlags::MAXIMIZED,
                )
                .with_denylist(&["splashscreen"])
                .build(),
        );

    let app = builder
        .setup(|app| {
            let handle = app.handle().clone();
            app.manage(Engine::new(EngineOptions::default(), move |event| {
                forward_event(&handle, event)
            }));

            // Ctrl+Alt+Shift+C (recentre the active mirror window) on every
            // platform, plus Ctrl+Alt+Shift+W (drag the borderless window) on
            // Windows. Non-fatal if a shortcut fails to register.
            if let Err(e) = shortcuts::register(app.handle()) {
                eprintln!("[shortcuts] failed to register global shortcuts: {e}");
            }

            // Windows-only: start the drag-follow thread backing Ctrl+Alt+Shift+W.
            #[cfg(target_os = "windows")]
            scrcpy_engine::grab::register(app.state::<Engine>().scrcpy_state().clone());

            // Show splashscreen instantly
            if let Some(splash_window) = app.get_webview_window("splashscreen") {
                splash_window.show().unwrap();
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::check_scrcpy,
            commands::get_devices,
            commands::adb_connect,
            commands::get_mdns_devices,
            commands::adb_pair,
            commands::adb_shell,
            commands::push_file,
            commands::install_apk,
            commands::kill_adb,
            commands::run_scrcpy,
            commands::stop_scrcpy,
            commands::recenter_scrcpy_window,
            commands::set_active_device,
            commands::download_scrcpy,
            commands::list_scrcpy_options,
            commands::get_render_drivers,
            commands::get_videos_dir,
            commands::save_report,
            commands::get_scrcpy_bin_dir,
            commands::run_terminal_command,
            commands::check_scrcpy_update,
            commands::check_gnirehtet,
            commands::download_gnirehtet,
            commands::start_reverse_tethering,
            commands::stop_reverse_tethering,
            close_splashscreen,
            commands::get_app_version
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application");

    app.run(|app_handle, event| {
        // Internet sharing must never outlive the app itself: if the relay
        // server is still running when the app exits, kill it here.
        if let tauri::RunEvent::Exit = event {
            app_handle.state::<Engine>().shutdown();
        }
    });
}

#[tauri::command]
async fn close_splashscreen(window: tauri::Window) {
    // Get the main window
    if let Some(main_window) = window.get_webview_window("main") {
        // Show the main window
        main_window.show().unwrap();
    }
    // Close the splashscreen window
    if let Some(splash_window) = window.get_webview_window("splashscreen") {
        splash_window.close().unwrap();
    }
}
