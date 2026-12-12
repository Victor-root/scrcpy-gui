//! Choosing which device a global action applies to.

use crate::state::ScrcpyState;
use crate::window::position::focused_window_pid;

/// Picks which device a global shortcut (recentre, screenshot) should act on:
/// whichever tracked mirror window currently has OS keyboard focus, if any --
/// this is what makes the shortcut follow the mirror the user is actually
/// looking at when several are running at once, rather than always acting on
/// whichever device happens to still be selected in the sidebar. Falls back
/// to `active_device` (the sidebar selection) when no tracked mirror window
/// has focus, e.g. the shortcut was pressed from an unrelated app -- the
/// original reason `active_device` exists at all.
pub fn resolve_target_device(state: &ScrcpyState) -> Option<String> {
    if let Some(focused_pid) = focused_window_pid() {
        let processes = state.processes.lock().unwrap();
        let focused_device = processes
            .iter()
            .find(|(_, child)| child.id() == Some(focused_pid))
            .map(|(device, _)| device.clone());
        if focused_device.is_some() {
            return focused_device;
        }
    }
    state.active_device.lock().unwrap().clone()
}

/// Records which device the GUI currently considers selected, so the global
/// recentre shortcut (which fires with no window necessarily focused) knows
/// which mirror window to act on.
pub fn set_active_device(state: &ScrcpyState, device: Option<String>) {
    *state.active_device.lock().unwrap() = device;
}
