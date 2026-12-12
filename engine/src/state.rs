//! Mutable state shared by the engine's operations.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use tokio::process::Child;

pub struct ScrcpyState {
    pub processes: Mutex<HashMap<String, Child>>,
    pub active_device: Mutex<Option<String>>,
    /// A raw window position captured by `stop_scrcpy` right before it kills
    /// the process (the window is still exactly where the user left it at
    /// that instant), handed off to the run_scrcpy monitor loop so it can
    /// apply its already-learned decoration offset instead of persisting its
    /// own periodic sample, which can be a few seconds stale. See
    /// `resolve_window_pos_to_persist` in window/position.rs.
    pub final_capture_hint: Mutex<HashMap<String, (i32, i32)>>,
}

#[derive(Default)]
pub struct GnirehtetState {
    pub relay: Mutex<Option<Child>>,
    pub active_devices: Mutex<HashSet<String>>,
}
