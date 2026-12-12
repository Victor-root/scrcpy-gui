//! Asking scrcpy what it supports (encoders, cameras, render drivers).

use crate::outcome::ShellOutput;
use crate::paths::get_binary_path;
use crate::process::create_command;
use serde::Serialize;

pub async fn list_scrcpy_options(
    device: String,
    arg: String,
    custom_path: Option<String>,
) -> Result<ShellOutput, String> {
    let exe_path = get_binary_path("scrcpy", custom_path);

    let mut command = create_command(&exe_path);
    command.arg("-s").arg(&device).arg(&arg);

    let output = command.output().await.map_err(|e| e.to_string())?;
    // scrcpy often prints its lists to stderr
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(ShellOutput {
        success: output.status.success(),
        output: combined,
    })
}

pub(crate) fn detect_host_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}

pub(crate) fn render_driver_label(driver: &str) -> &'static str {
    match driver {
        "direct3d" => "D3D11 (Direct3D)",
        "opengl" => "OpenGL",
        "opengles2" => "OpenGL ES 2",
        "opengles" => "OpenGL ES",
        "metal" => "Metal",
        "software" => "Software",
        "vulkan" => "Vulkan",
        _ => "Custom",
    }
}

pub(crate) fn is_driver_allowed_on_os(driver: &str, host_os: &str) -> bool {
    match host_os {
        "windows" => driver != "metal",
        "macos" => driver != "direct3d",
        "linux" => driver != "direct3d" && driver != "metal",
        _ => true,
    }
}

pub(crate) fn detect_render_drivers_from_help(help_output: &str) -> Vec<String> {
    let known = [
        "direct3d",
        "opengl",
        "opengles2",
        "opengles",
        "metal",
        "software",
        "vulkan",
    ];

    let lower = help_output.to_lowercase();
    let render_context = if let Some(start) = lower.find("--render-driver") {
        let end = (start + 1600).min(lower.len());
        lower[start..end].to_string()
    } else {
        String::new()
    };

    known
        .iter()
        .filter(|driver| {
            render_context.contains(&format!("\"{}\"", driver))
                || render_context.contains(&format!("'{}'", driver))
                || render_context.contains(*driver)
        })
        .map(|driver| (*driver).to_string())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderDriver {
    pub id: String,
    pub label: String,
}

/// Which `--render-driver` values this scrcpy build and host OS support.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderDrivers {
    pub success: bool,
    pub host_os: String,
    pub supports_render_driver: bool,
    pub detected_drivers: Vec<String>,
    pub supported_drivers: Vec<RenderDriver>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

pub async fn get_render_drivers(custom_path: Option<String>) -> RenderDrivers {
    let exe_path = get_binary_path("scrcpy", custom_path);
    let host_os = detect_host_os().to_string();
    let unsupported = |success: bool| RenderDrivers {
        success,
        host_os: host_os.clone(),
        supports_render_driver: false,
        detected_drivers: Vec::new(),
        supported_drivers: Vec::new(),
        diagnostics: None,
        message: None,
    };

    let output = match create_command(&exe_path).arg("--help").output().await {
        Ok(output) => output,
        Err(e) => {
            return RenderDrivers {
                message: Some(e.to_string()),
                ..unsupported(false)
            }
        }
    };

    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if !combined.to_lowercase().contains("--render-driver") {
        return RenderDrivers {
            diagnostics: Some(
                "scrcpy does not advertise --render-driver in --help output".to_string(),
            ),
            ..unsupported(true)
        };
    }

    let detected_drivers = detect_render_drivers_from_help(&combined);
    let supported_drivers = detected_drivers
        .iter()
        .filter(|driver| is_driver_allowed_on_os(driver, &host_os))
        .map(|driver| RenderDriver {
            id: driver.clone(),
            label: render_driver_label(driver).to_string(),
        })
        .collect();

    RenderDrivers {
        success: output.status.success(),
        host_os,
        supports_render_driver: true,
        detected_drivers,
        supported_drivers,
        diagnostics: Some("render drivers parsed from scrcpy --help".to_string()),
        message: None,
    }
}
