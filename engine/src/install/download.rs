//! Installing scrcpy (with adb) from its GitHub releases.

use crate::adb::connection::terminate_adb_server;
use crate::events::{Component, DownloadStage, Events};
use crate::install::release::{download_and_unpack, ReleaseSpec};

fn scrcpy_release() -> Result<ReleaseSpec, String> {
    let (platform, extension) = if cfg!(target_os = "windows") {
        (
            if cfg!(target_arch = "x86_64") {
                "win64"
            } else {
                "win32"
            },
            ".zip",
        )
    } else if cfg!(target_os = "linux") {
        ("linux-x86_64", ".tar.gz")
    } else if cfg!(target_os = "macos") {
        (
            if cfg!(target_arch = "aarch64") {
                "macos-aarch64"
            } else {
                "macos-x86_64"
            },
            ".tar.gz",
        )
    } else {
        return Err("Unsupported OS for auto-download".to_string());
    };

    Ok(ReleaseSpec {
        component: Component::Scrcpy,
        repo: "Genymobile/scrcpy",
        log_tag: "[SYSTEM]",
        platform: platform.to_string(),
        extension,
        matches_asset: Box::new(move |name| name.contains(platform) && name.ends_with(extension)),
        guess_asset_name: Box::new(move |tag| format!("scrcpy-{}-{}{}", platform, tag, extension)),
        verify_checksum: false,
    })
}

pub async fn download_scrcpy(events: &Events) -> Result<(), String> {
    let spec = scrcpy_release()?;
    let staged = download_and_unpack(events, &spec).await?;

    // Release the old adb so its files can be replaced and the next adb call
    // starts the new version.
    events.log("[SYSTEM] Stopping ADB to replace the binaries...");
    let _ = terminate_adb_server(None).await;

    // Merge over the existing scrcpy-bin folder: gnirehtet may live there too.
    events.log("[SYSTEM] Installing binaries...");
    let installed_in = staged.install()?.to_string_lossy().to_string();

    events.log(format!("[SYSTEM] scrcpy installed in {}", installed_in));
    events.download_stage(
        Component::Scrcpy,
        DownloadStage::Complete { path: installed_in },
    );
    Ok(())
}
