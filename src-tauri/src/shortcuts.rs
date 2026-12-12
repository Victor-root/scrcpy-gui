//! Cross-platform global OS shortcuts. `tauri_plugin_global_shortcut` only
//! supports one plugin instance (and so one dispatch handler) per app, so this
//! module owns the shared plugin/handler and dispatches by shortcut identity,
//! rather than each feature registering its own plugin.
//!
//! Windows' borderless-window drag (Ctrl+Alt+Shift+W) is the other shortcut
//! sharing this plugin; the drag itself lives in the engine, this module only
//! owns the key chord.

use scrcpy_engine::Engine;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Ctrl+Alt+Shift+C: snap the active device's mirror window back to the
/// centre of the screen. A true OS-level global shortcut, so it works
/// regardless of which window (if any) currently has keyboard focus -- unlike
/// a webview `keydown` listener, which only fires while the app's own window
/// is focused.
fn recenter_shortcut() -> Shortcut {
    Shortcut::new(
        Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT),
        Code::KeyC,
    )
}

/// Ctrl+Alt+Shift+S: screenshot the active device's mirror window (client
/// area only, no window borders) straight to the clipboard, ready to paste
/// elsewhere. Same true OS-level global shortcut as the others in this file.
fn screenshot_shortcut() -> Shortcut {
    Shortcut::new(
        Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT),
        Code::KeyS,
    )
}

/// Ctrl+Alt+Shift+W (Windows only): drag the borderless mirror window with the
/// mouse. All four keys sit under the left hand, so it is a one-handed
/// shortcut; RegisterHotKey makes the combo global (consumed system-wide while
/// registered), so it is deliberately an uncommon four-key chord that steers
/// clear of scrcpy's own shortcuts (all MOD(Alt/Super)+key).
#[cfg(target_os = "windows")]
fn grab_shortcut() -> Shortcut {
    Shortcut::new(
        Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT),
        Code::KeyW,
    )
}

/// The global-shortcut plugin, wired to dispatch every registered shortcut by
/// identity. Add this on the Tauri builder (its setup wires the OS hotkey
/// manager on the main thread).
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            if shortcut == &recenter_shortcut() {
                app.state::<Engine>().recenter_active();
            }
            if shortcut == &screenshot_shortcut() {
                app.state::<Engine>().screenshot_active();
            }
            #[cfg(target_os = "windows")]
            if shortcut == &grab_shortcut() {
                scrcpy_engine::grab::toggle();
            }
        })
        .build()
}

/// Register every global shortcut. Call from the app's `setup` (main thread).
pub fn register<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    app.global_shortcut().register(recenter_shortcut())?;
    app.global_shortcut().register(screenshot_shortcut())?;
    #[cfg(target_os = "windows")]
    app.global_shortcut().register(grab_shortcut())?;
    Ok(())
}
