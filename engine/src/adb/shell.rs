//! Running commands on a device: shell, the terminal box, file push and APK install.

use crate::outcome::{Outcome, ShellOutput, TerminalOutput};
use crate::paths::get_binary_path;
use crate::process::create_command;

pub async fn adb_shell(
    device: String,
    command: String,
    custom_path: Option<String>,
) -> Result<ShellOutput, String> {
    let adb_path = get_binary_path("adb", custom_path);

    let output = create_command(&adb_path)
        .arg("-s")
        .arg(&device)
        .arg("shell")
        .arg(&command)
        .output()
        .await;

    let output = output.map_err(|e| e.to_string())?;
    Ok(ShellOutput {
        success: output.status.success(),
        output: String::from_utf8_lossy(&output.stdout).to_string(),
    })
}

pub async fn run_terminal_command(
    device: Option<String>,
    cmd: String,
    custom_path: Option<String>,
) -> Result<TerminalOutput, String> {
    let mut parts = split_args(&cmd)
        .unwrap_or_else(|_| cmd.split_whitespace().map(|s| s.to_string()).collect());
    if parts.is_empty() {
        return Err("No command provided".to_string());
    }

    let first_part = parts[0].to_lowercase();
    let is_scrcpy = first_part == "scrcpy";
    let is_adb = first_part == "adb";

    let binary_name = if is_scrcpy { "scrcpy" } else { "adb" };
    let exe_path = get_binary_path(binary_name, custom_path);

    // If they explicitly typed "adb" or "scrcpy", remove it from arguments
    if is_adb || is_scrcpy {
        parts.remove(0);
    }

    let mut args = Vec::new();

    // Auto-inject device ID for ADB/Scrcpy commands if a device is active and not already specified
    let has_serial_flag =
        parts.contains(&"-s".to_string()) || parts.contains(&"--serial".to_string());

    if !has_serial_flag {
        if let Some(ref d) = device {
            if !d.is_empty() {
                // For ADB, don't inject for certain global commands
                let is_global_adb = binary_name == "adb"
                    && !parts.is_empty()
                    && (parts[0] == "devices" || parts[0] == "connect" || parts[0] == "pair");

                if !is_global_adb {
                    args.push("-s".to_string());
                    args.push(d.clone());
                }
            }
        }
    }

    for part in parts {
        args.push(part);
    }

    let output = create_command(&exe_path)
        .args(&args)
        .output()
        .await
        .map_err(|e| e.to_string())?;
    Ok(TerminalOutput {
        success: output.status.success(),
        binary: binary_name.to_string(),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

pub(crate) fn split_args(s: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let chars = s.chars();

    for c in chars {
        if c == '"' {
            in_quotes = !in_quotes;
        } else if c.is_whitespace() && !in_quotes {
            if !current.is_empty() {
                args.push(current.clone());
                current.clear();
            }
        } else {
            current.push(c);
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    if in_quotes {
        return Err("Unclosed quotes".to_string());
    }
    Ok(args)
}

pub async fn push_file(
    device: String,
    file_path: String,
    custom_path: Option<String>,
) -> Result<Outcome, String> {
    let adb_path = get_binary_path("adb", custom_path);

    let output = create_command(&adb_path)
        .arg("-s")
        .arg(&device)
        .arg("push")
        .arg(&file_path)
        .arg("/sdcard/Download/")
        .output()
        .await;

    let output = output.map_err(|e| e.to_string())?;
    Ok(if output.status.success() {
        Outcome::ok("File pushed to Downloads")
    } else {
        Outcome::failed("Transfer failed")
    })
}

pub async fn install_apk(
    device: String,
    file_path: String,
    custom_path: Option<String>,
) -> Result<Outcome, String> {
    let adb_path = get_binary_path("adb", custom_path);

    let output = create_command(&adb_path)
        .arg("-s")
        .arg(&device)
        .arg("install")
        .arg(&file_path)
        .output()
        .await;

    let output = output.map_err(|e| e.to_string())?;
    Ok(if output.status.success() {
        Outcome::ok(String::from_utf8_lossy(&output.stdout).trim())
    } else {
        Outcome::failed(String::from_utf8_lossy(&output.stderr).trim())
    })
}
