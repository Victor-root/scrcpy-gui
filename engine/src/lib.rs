//! ScrcpyGUI engine: everything that drives adb, scrcpy and Gnirehtet, with no
//! dependency on any UI toolkit. A front end owns an [`Engine`], listens to the
//! [`Event`]s it emits and calls its methods.

mod adb;
mod devices;
mod engine;
mod events;
mod gnirehtet;
mod install;
mod outcome;
mod paths;
mod process;
mod scrcpy;
mod settings;
mod state;
mod window;

pub use adb::devices::{get_devices, get_mdns_devices, DeviceListing, MdnsService};
pub use adb::shell::{adb_shell, install_apk, push_file, run_terminal_command};
pub use devices::{ConnectResult, Device, DeviceSnapshot, PairResult, ScanReport};
pub use engine::{Engine, EngineOptions, ScrcpyStatus};
pub use events::{Component, DownloadStage, Event};
pub use gnirehtet::relay::check_gnirehtet;
pub use install::version::{
    check_scrcpy, check_scrcpy_update, get_latest_scrcpy_version, get_local_scrcpy_version,
    UpdateInfo,
};
pub use outcome::{Outcome, ShellOutput, TerminalOutput, ToolStatus};
pub use paths::{get_scrcpy_bin_dir, get_videos_dir, save_report};
pub use scrcpy::cameras::Camera;
pub use scrcpy::config::ScrcpyConfig;
pub use scrcpy::options::{get_render_drivers, list_scrcpy_options, RenderDriver, RenderDrivers};
pub use settings::{Settings, SettingsStore, WindowPosition};
pub use state::{GnirehtetState, ScrcpyState};
#[cfg(target_os = "windows")]
pub use window::grab;
