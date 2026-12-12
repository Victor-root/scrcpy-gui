//! Wireless pairing and connection, and stopping the adb server.

use crate::events::Events;
use crate::outcome::Outcome;
use crate::paths::get_binary_path;
use crate::process::create_command;
#[cfg(target_os = "windows")]
use crate::process::CREATE_NO_WINDOW;
use std::process::Stdio;
use tokio::process::Command as TokioCommand;
use tokio::time::{timeout, Duration};

pub async fn adb_connect(
    events: &Events,
    ip: String,
    custom_path: Option<String>,
    silent: Option<bool>,
) -> Result<Outcome, String> {
    let silent = silent.unwrap_or(false);
    let adb_path = get_binary_path("adb", custom_path);
    if !silent {
        events.log(format!(
            "[SYSTEM] Attempting wireless connection to {}...",
            ip
        ));
    }

    let child = create_command(&adb_path)
        .arg("connect")
        .arg(&ip)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start adb connect: {}", e))?;

    // Implement 5s timeout
    let output_res = timeout(Duration::from_secs(5), child.wait_with_output()).await;

    match output_res {
        Ok(Ok(output)) => {
            let out_text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let err_text = String::from_utf8_lossy(&output.stderr).trim().to_string();

            if !silent {
                // Log everything to terminal for visibility
                if !out_text.is_empty() {
                    events.log(format!("[ADB] {}", out_text));
                }
                if !err_text.is_empty() {
                    events.log(format!("[ADB ERROR] {}", err_text));
                }
            }

            let success = output.status.success()
                && !out_text.contains("cannot connect")
                && !out_text.contains("failed");
            Ok(Outcome {
                success,
                message: if out_text.is_empty() {
                    err_text
                } else {
                    out_text
                },
            })
        }
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => {
            if !silent {
                events.log(format!("[SYSTEM] Connection to {} timed out after 5s.", ip));
            }
            Ok(Outcome::failed("connection timed out"))
        }
    }
}

pub async fn adb_pair(
    events: &Events,
    ip: String,
    code: String,
    custom_path: Option<String>,
) -> Result<Outcome, String> {
    let adb_path = get_binary_path("adb", custom_path);
    events.log(format!("[SYSTEM] Pairing with {}...", ip));

    let output = create_command(&adb_path)
        .arg("pair")
        .arg(&ip)
        .arg(&code)
        .output()
        .await
        .map_err(|e| e.to_string())?;

    let out_text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let err_text = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !out_text.is_empty() {
        events.log(format!("[ADB] {}", out_text));
    }
    if !err_text.is_empty() {
        events.log(format!("[ADB ERROR] {}", err_text));
    }

    let success = output.status.success()
        && (out_text.contains("Successfully paired") || err_text.contains("Successfully paired"));

    Ok(Outcome {
        success,
        message: if out_text.is_empty() {
            err_text
        } else {
            out_text
        },
    })
}

pub async fn kill_adb(events: &Events, custom_path: Option<String>) -> Result<Outcome, String> {
    events.log("[SYSTEM] Terminating ADB stack...".to_string());
    terminate_adb_server(custom_path).await?;
    events.log("[SYSTEM] ADB Stack Terminated.".to_string());
    Ok(Outcome::ok("ADB Stack Terminated"))
}

pub(crate) async fn terminate_adb_server(custom_path: Option<String>) -> Result<(), String> {
    let adb_path = get_binary_path("adb", custom_path);
    let mut child = create_command(&adb_path)
        .arg("kill-server")
        .spawn()
        .map_err(|e| e.to_string())?;

    let _ = child.wait().await;

    // Force kill adb process via OS specifics
    #[cfg(target_os = "windows")]
    {
        let _ = TokioCommand::new("taskkill")
            .args(&["/F", "/IM", "adb.exe", "/T"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .await;
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = TokioCommand::new("pkill").arg("adb").output().await;
    }

    Ok(())
}
