//! Where the app looks for binaries and writes its files.

use std::path::{Path, PathBuf};

pub(crate) fn get_binary_path(binary_name: &str, custom_folder: Option<String>) -> String {
    let exe_ext = std::env::consts::EXE_EXTENSION;
    let binary_filename = if exe_ext.is_empty() {
        binary_name.to_string()
    } else {
        format!("{}.{}", binary_name, exe_ext)
    };

    // 1. Check custom folder if provided
    if let Some(folder) = custom_folder {
        if !folder.trim().is_empty() {
            let full_path = Path::new(&folder).join(&binary_filename);
            if full_path.exists() && full_path.is_file() {
                return full_path.to_string_lossy().to_string();
            }
        }
    }

    // 2. Check local scrcpy-bin folder (relative to executable for portable/production)
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let local_bin = exe_dir.join("scrcpy-bin").join(&binary_filename);
            if local_bin.exists() && local_bin.is_file() {
                return local_bin.to_string_lossy().to_string();
            }
        }
    }

    // 3. Fallback to current working directory scrcpy-bin
    if let Ok(current_dir) = std::env::current_dir() {
        let local_bin = current_dir.join("scrcpy-bin").join(&binary_filename);
        if local_bin.exists() && local_bin.is_file() {
            return local_bin.to_string_lossy().to_string();
        }
    }

    // 4. Return simple name to rely on system PATH
    binary_name.to_string()
}

/// The folder holding the app's executable, where `scrcpy-bin` lives.
pub(crate) fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap())
}

pub async fn get_scrcpy_bin_dir() -> Result<String, String> {
    let app_dir = app_dir();
    let bin_dir = app_dir.join("scrcpy-bin");
    let dir = if bin_dir.exists() { bin_dir } else { app_dir };
    Ok(dir.to_string_lossy().to_string())
}

pub async fn get_videos_dir() -> Result<String, String> {
    dirs::video_dir()
        .map(|p| p.to_string_lossy().to_string())
        .ok_or_else(|| "Videos folder not found".to_string())
}

pub async fn save_report(content: String, name: String) -> Result<String, String> {
    use std::fs;

    let downloads = dirs::download_dir().ok_or_else(|| "Downloads folder not found".to_string())?;

    let path = downloads.join(&name);
    fs::write(&path, content).map_err(|e| e.to_string())?;

    Ok(path.to_string_lossy().to_string())
}
