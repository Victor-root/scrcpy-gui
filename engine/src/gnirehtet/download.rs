//! Installing Gnirehtet from its GitHub releases.

use crate::events::{Component, DownloadStage, Events};
use crate::install::release::{download_and_unpack, ReleaseSpec};

fn gnirehtet_release() -> Result<ReleaseSpec, String> {
    // Only the Rust rewrite ships prebuilt binaries, and only for these two targets.
    let platform = if cfg!(target_os = "windows") && cfg!(target_arch = "x86_64") {
        "win64"
    } else if cfg!(target_os = "linux") && cfg!(target_arch = "x86_64") {
        "linux64"
    } else {
        return Err("Gnirehtet auto-download is only available for 64-bit Windows and Linux. Install it manually from the Gnirehtet GitHub releases page.".to_string());
    };

    Ok(ReleaseSpec {
        component: Component::Gnirehtet,
        repo: "Genymobile/gnirehtet",
        log_tag: "[GNIREHTET]",
        platform: platform.to_string(),
        extension: ".zip",
        matches_asset: Box::new(move |name| {
            name.starts_with(&format!("gnirehtet-rust-{}-", platform)) && name.ends_with(".zip")
        }),
        guess_asset_name: Box::new(move |tag| format!("gnirehtet-rust-{}-{}.zip", platform, tag)),
        verify_checksum: true,
    })
}

pub async fn download_gnirehtet(events: &Events) -> Result<(), String> {
    let spec = gnirehtet_release()?;
    let staged = download_and_unpack(events, &spec).await?;

    // Merged into the shared bin folder, which may already hold adb and scrcpy.
    let installed_in = staged.install()?.to_string_lossy().to_string();
    events.download_stage(
        Component::Gnirehtet,
        DownloadStage::Complete { path: installed_in },
    );
    Ok(())
}
