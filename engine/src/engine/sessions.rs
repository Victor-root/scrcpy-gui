//! Mirror sessions, and the small tools around them.

use crate::adb::shell::run_terminal_command;
use crate::gnirehtet::relay::check_gnirehtet;
use crate::install::version::check_scrcpy;
use crate::outcome::{TerminalOutput, ToolStatus};
use crate::scrcpy::cameras::{parse_cameras, Camera};
use crate::scrcpy::options::{get_render_drivers, list_scrcpy_options, RenderDrivers};

use super::Engine;

/// Whether scrcpy is installed, and what it can do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrcpyStatus {
    pub tool: ToolStatus,
    /// Only asked of a scrcpy that runs.
    pub render_drivers: Option<RenderDrivers>,
}

impl Engine {
    /// Starts a mirror session on `device` with the saved options, reopening
    /// its window where it was last left.
    pub async fn start_session(&self, device: &str) -> Result<(), String> {
        self.run_scrcpy(self.settings().session_config(device))
            .await
    }

    pub fn running_devices(&self) -> Vec<String> {
        let mut devices: Vec<String> = self
            .0
            .scrcpy
            .processes
            .lock()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        devices.sort();
        devices
    }

    pub async fn list_cameras(&self, device: &str) -> Result<Vec<Camera>, String> {
        let listing = list_scrcpy_options(
            device.to_string(),
            "--list-cameras".to_string(),
            self.custom_path(),
        )
        .await?;
        Ok(parse_cameras(&listing.output))
    }

    pub async fn check_scrcpy(&self) -> ScrcpyStatus {
        let path = self.custom_path();
        let tool = check_scrcpy(path.clone()).await;
        let render_drivers = if tool.found {
            Some(get_render_drivers(path).await)
        } else {
            None
        };
        ScrcpyStatus {
            tool,
            render_drivers,
        }
    }

    pub async fn check_gnirehtet(&self) -> ToolStatus {
        check_gnirehtet(self.custom_path()).await
    }

    /// Runs what was typed in the terminal box against the selected device,
    /// echoing the command and its output to the log. A command that starts
    /// with neither `adb` nor `scrcpy` is an adb command.
    pub async fn run_terminal(&self, command: &str) -> Result<TerminalOutput, String> {
        let lower = command.trim().to_lowercase();
        let prefix = if lower.starts_with("scrcpy") || lower.starts_with("adb") {
            ""
        } else {
            "adb "
        };
        self.0.events.log(format!("> {}{}", prefix, command));

        let output = run_terminal_command(
            self.devices().active,
            command.to_string(),
            self.custom_path(),
        )
        .await?;

        if !output.stdout.trim().is_empty() {
            self.0.events.log(output.stdout.trim());
        }
        if !output.stderr.trim().is_empty() {
            let tag = output.binary.to_uppercase();
            let lines: Vec<String> = output
                .stderr
                .trim()
                .lines()
                .map(|line| format!("[{}] {}", tag, line))
                .collect();
            self.0.events.log(lines.join("\n"));
        }
        Ok(output)
    }

    /// Marks the first-run tour as seen.
    pub fn complete_onboarding(&self) -> Result<(), String> {
        self.update_settings(|s| s.onboarding_done = true)
    }
}
