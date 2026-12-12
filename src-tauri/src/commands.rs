//! The webview's door into the engine: every `invoke` name the front end uses
//! maps to one engine call, with no logic of its own.

use scrcpy_engine::{
    Engine, Outcome, RenderDrivers, ScrcpyConfig, ShellOutput, TerminalOutput, ToolStatus, UpdateInfo,
};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, State};

/// The webview reads a failed-to-start command as `{ success: false, message }`.
fn reported<T: Serialize>(result: Result<T, String>) -> Value {
    match result {
        Ok(value) => json!(value),
        Err(message) => json!({ "success": false, "message": message }),
    }
}

/// The webview reads a failed listing as `{ error: true, message }`.
fn listing<T>(result: Result<T, String>, wrap: impl FnOnce(T) -> Value) -> Value {
    match result {
        Ok(value) => wrap(value),
        Err(message) => json!({ "error": true, "message": message }),
    }
}

#[tauri::command]
pub async fn check_scrcpy(custom_path: Option<String>) -> ToolStatus {
    scrcpy_engine::check_scrcpy(custom_path).await
}

#[tauri::command]
pub async fn get_devices(custom_path: Option<String>) -> Value {
    listing(scrcpy_engine::get_devices(custom_path).await, |found| {
        json!({ "error": false, "devices": found.serials, "deviceModels": found.models })
    })
}

#[tauri::command]
pub async fn get_mdns_devices(custom_path: Option<String>) -> Value {
    listing(scrcpy_engine::get_mdns_devices(custom_path).await, |services| {
        json!({ "error": false, "services": services })
    })
}

#[tauri::command]
pub async fn adb_connect(engine: State<'_, Engine>, ip: String, custom_path: Option<String>, silent: Option<bool>) -> Result<Outcome, String> {
    engine.adb_connect(ip, custom_path, silent).await
}

#[tauri::command]
pub async fn adb_pair(engine: State<'_, Engine>, ip: String, code: String, custom_path: Option<String>) -> Result<Outcome, String> {
    engine.adb_pair(ip, code, custom_path).await
}

#[tauri::command]
pub async fn adb_shell(device: String, command: String, custom_path: Option<String>) -> Value {
    reported::<ShellOutput>(scrcpy_engine::adb_shell(device, command, custom_path).await)
}

#[tauri::command]
pub async fn run_terminal_command(device: Option<String>, cmd: String, custom_path: Option<String>) -> Value {
    reported::<TerminalOutput>(scrcpy_engine::run_terminal_command(device, cmd, custom_path).await)
}

#[tauri::command]
pub async fn push_file(device: String, file_path: String, custom_path: Option<String>) -> Value {
    reported::<Outcome>(scrcpy_engine::push_file(device, file_path, custom_path).await)
}

#[tauri::command]
pub async fn install_apk(device: String, file_path: String, custom_path: Option<String>) -> Value {
    reported::<Outcome>(scrcpy_engine::install_apk(device, file_path, custom_path).await)
}

#[tauri::command]
pub async fn kill_adb(engine: State<'_, Engine>, custom_path: Option<String>) -> Result<Outcome, String> {
    engine.kill_adb(custom_path).await
}

#[tauri::command]
pub async fn list_scrcpy_options(device: String, arg: String, custom_path: Option<String>) -> Value {
    reported::<ShellOutput>(scrcpy_engine::list_scrcpy_options(device, arg, custom_path).await)
}

#[tauri::command]
pub async fn get_render_drivers(custom_path: Option<String>) -> RenderDrivers {
    scrcpy_engine::get_render_drivers(custom_path).await
}

#[tauri::command]
pub fn recenter_scrcpy_window(engine: State<'_, Engine>, device: String) -> Result<(), String> {
    engine.recenter_device(&device);
    Ok(())
}

#[tauri::command]
pub fn set_active_device(engine: State<'_, Engine>, device: Option<String>) -> Result<(), String> {
    engine.set_active_device(device);
    Ok(())
}

#[tauri::command]
pub async fn run_scrcpy(engine: State<'_, Engine>, config: ScrcpyConfig) -> Result<(), String> {
    engine.run_scrcpy(config).await
}

#[tauri::command]
pub async fn stop_scrcpy(engine: State<'_, Engine>, device: String) -> Result<(), String> {
    engine.stop_scrcpy(device).await
}

#[tauri::command]
pub async fn check_gnirehtet(custom_path: Option<String>) -> ToolStatus {
    scrcpy_engine::check_gnirehtet(custom_path).await
}

#[tauri::command]
pub async fn start_reverse_tethering(engine: State<'_, Engine>, device: String, custom_path: Option<String>) -> Result<Outcome, String> {
    engine.start_reverse_tethering(device, custom_path).await
}

#[tauri::command]
pub async fn stop_reverse_tethering(engine: State<'_, Engine>, device: String, custom_path: Option<String>) -> Result<(), String> {
    engine.stop_reverse_tethering(device, custom_path).await
}

#[tauri::command]
pub async fn download_gnirehtet(engine: State<'_, Engine>) -> Result<(), String> {
    engine.download_gnirehtet().await
}

#[tauri::command]
pub async fn download_scrcpy(engine: State<'_, Engine>) -> Result<(), String> {
    engine.download_scrcpy().await
}

#[tauri::command]
pub async fn get_videos_dir() -> Result<String, String> {
    scrcpy_engine::get_videos_dir().await
}

#[tauri::command]
pub async fn save_report(content: String, name: String) -> Result<String, String> {
    scrcpy_engine::save_report(content, name).await
}

#[tauri::command]
pub async fn get_scrcpy_bin_dir() -> Result<String, String> {
    scrcpy_engine::get_scrcpy_bin_dir().await
}

#[tauri::command]
pub async fn check_scrcpy_update(custom_path: Option<String>) -> UpdateInfo {
    scrcpy_engine::check_scrcpy_update(custom_path).await
}

#[tauri::command]
pub fn get_app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}
