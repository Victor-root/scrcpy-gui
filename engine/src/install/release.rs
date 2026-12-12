//! Download, verify, unpack and install a prebuilt tool published as a GitHub
//! release asset. Shared by the scrcpy and Gnirehtet installers.

use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use tar::Archive;

use crate::events::{Component, DownloadStage, Events};
use crate::install::files::merge_extracted_into;
use crate::paths::app_dir;

/// Everything that differs between the tools this module installs.
pub(crate) struct ReleaseSpec {
    pub component: Component,
    /// GitHub `owner/name`.
    pub repo: &'static str,
    /// Prefix of every log line, e.g. `[SYSTEM]`.
    pub log_tag: &'static str,
    /// Platform label used to pick the asset, e.g. `win64`.
    pub platform: String,
    pub extension: &'static str,
    pub matches_asset: Box<dyn Fn(&str) -> bool + Send + Sync>,
    /// Asset name guessed from a release tag when the GitHub API is unavailable.
    pub guess_asset_name: Box<dyn Fn(&str) -> String + Send + Sync>,
    /// Verify the archive against the release's `SHA256SUMS.txt`.
    pub verify_checksum: bool,
}

impl ReleaseSpec {
    fn work_name(&self) -> &'static str {
        match self.component {
            Component::Scrcpy => "scrcpy",
            Component::Gnirehtet => "gnirehtet",
        }
    }
}

struct ResolvedAsset {
    url: String,
    name: String,
    checksums_url: Option<String>,
}

/// An archive fetched and unpacked in a scratch area. Whatever happens next,
/// dropping it removes the scratch files.
pub(crate) struct Staged {
    archive: PathBuf,
    unpacked: PathBuf,
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.unpacked);
        let _ = std::fs::remove_file(&self.archive);
    }
}

impl Staged {
    /// Merges the unpacked files over the app's `scrcpy-bin` folder, which may
    /// already hold the other tools, and returns that folder.
    pub(crate) fn install(&self) -> Result<PathBuf, String> {
        let target = app_dir().join("scrcpy-bin");
        merge_extracted_into(&self.unpacked, &target)
            .map_err(|e| format!("Failed to install binaries: {}", e))?;
        Ok(target)
    }
}

pub(crate) async fn download_and_unpack(
    events: &Events,
    spec: &ReleaseSpec,
) -> Result<Staged, String> {
    let tag = spec.log_tag;
    events.log(format!("{} Detecting platform: {}", tag, spec.platform));
    events.download_stage(
        spec.component,
        DownloadStage::Fetching {
            platform: spec.platform.clone(),
        },
    );

    let client = reqwest::Client::builder()
        .user_agent("ScrcpyGui-Downloader")
        .build()
        .map_err(|e| e.to_string())?;

    let asset = resolve_asset(&client, events, spec).await?;
    events.log(format!("{} Found asset: {}", tag, asset.name));

    let work_dir = app_dir();
    let name = spec.work_name();
    let staged = Staged {
        archive: work_dir.join(format!("{}_temp{}", name, spec.extension)),
        unpacked: work_dir.join(format!("{}_temp_extract", name)),
    };

    download_file(&client, events, spec, &asset.url, &staged.archive).await?;

    if spec.verify_checksum {
        events.log(format!("{} Download finished. Verifying checksum...", tag));
        verify_checksum(&client, events, spec, &asset, &staged.archive).await?;
    } else {
        events.log(format!("{} Download finished. Starting extraction...", tag));
    }

    events.download_stage(spec.component, DownloadStage::Extracting);
    let _ = std::fs::remove_dir_all(&staged.unpacked);
    std::fs::create_dir_all(&staged.unpacked).map_err(|e| e.to_string())?;
    unpack(events, spec, &staged.archive, &staged.unpacked)?;

    Ok(staged)
}

async fn resolve_asset(
    client: &reqwest::Client,
    events: &Events,
    spec: &ReleaseSpec,
) -> Result<ResolvedAsset, String> {
    let tag = spec.log_tag;
    let mut found: Option<ResolvedAsset> = None;
    let mut rate_limited = false;

    match client
        .get(format!(
            "https://api.github.com/repos/{}/releases/latest",
            spec.repo
        ))
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            if let Ok(release) = resp.json::<serde_json::Value>().await {
                found = find_asset(&release, spec);
            }
        }
        Ok(resp) => {
            if resp.status() == reqwest::StatusCode::FORBIDDEN {
                events.log(format!(
                    "{} API rate limited, attempting fallback discovery...",
                    tag
                ));
            }
            rate_limited = true;
        }
        Err(_) => rate_limited = true,
    }

    if rate_limited || found.is_none() {
        // The /releases/latest page redirects to /releases/tag/<tag>.
        let redirect = client
            .get(format!("https://github.com/{}/releases/latest", spec.repo))
            .send()
            .await
            .map_err(|e| format!("Fallback failed: {}", e))?;
        if let Some(release_tag) = redirect.url().as_str().split('/').next_back() {
            if release_tag.starts_with('v') {
                let name = (spec.guess_asset_name)(release_tag);
                let base = format!(
                    "https://github.com/{}/releases/download/{}",
                    spec.repo, release_tag
                );
                found = Some(ResolvedAsset {
                    url: format!("{}/{}", base, name),
                    name,
                    checksums_url: spec
                        .verify_checksum
                        .then(|| format!("{}/SHA256SUMS.txt", base)),
                });
                events.log(format!(
                    "{} Discovered latest tag via fallback: {}",
                    tag, release_tag
                ));
            }
        }
    }

    found.ok_or_else(|| {
        format!(
            "Could not find {} binary. (API rate limit might be active)",
            spec.platform
        )
    })
}

fn find_asset(release: &serde_json::Value, spec: &ReleaseSpec) -> Option<ResolvedAsset> {
    let assets = release["assets"].as_array()?;
    let url_of = |asset: &serde_json::Value| {
        asset["browser_download_url"]
            .as_str()
            .unwrap_or("")
            .to_string()
    };

    let archive = assets
        .iter()
        .find(|a| (spec.matches_asset)(a["name"].as_str().unwrap_or("")))?;
    let checksums_url = if spec.verify_checksum {
        assets
            .iter()
            .find(|a| {
                a["name"]
                    .as_str()
                    .unwrap_or("")
                    .eq_ignore_ascii_case("SHA256SUMS.txt")
            })
            .map(url_of)
    } else {
        None
    };
    Some(ResolvedAsset {
        url: url_of(archive),
        name: archive["name"].as_str().unwrap_or("").to_string(),
        checksums_url,
    })
}

async fn download_file(
    client: &reqwest::Client,
    events: &Events,
    spec: &ReleaseSpec,
    url: &str,
    destination: &Path,
) -> Result<(), String> {
    let tag = spec.log_tag;
    let mut file = std::fs::File::create(destination)
        .map_err(|e| format!("Failed to create archive file: {}", e))?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Failed to connect to download URL: {}", e))?;
    let total_size = response.content_length().unwrap_or(0);

    // GitHub's redirect target does not always send a Content-Length
    // (chunked transfer encoding), in which case total_size is 0: say so
    // plainly instead of printing a misleading "Downloading: 0 MB".
    if total_size > 0 {
        events.log(format!(
            "{} Downloading: {} MB",
            tag,
            total_size / 1024 / 1024
        ));
    } else {
        events.log(format!("{} Downloading (size unknown)...", tag));
    }

    let mut downloaded: u64 = 0;
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        file.write_all(&chunk)
            .map_err(|e| format!("Failed to write chunk: {}", e))?;
        downloaded += chunk.len() as u64;
        if let Some(percent) = (downloaded * 100).checked_div(total_size) {
            events.download_progress(spec.component, percent);
        }
    }

    events.log(format!(
        "{} Downloaded {} MB.",
        tag,
        downloaded / 1024 / 1024
    ));
    Ok(())
}

/// A missing or unreadable checksum list only skips the check; a checksum that
/// is present and does not match aborts the install.
async fn verify_checksum(
    client: &reqwest::Client,
    events: &Events,
    spec: &ReleaseSpec,
    asset: &ResolvedAsset,
    archive: &Path,
) -> Result<(), String> {
    let tag = spec.log_tag;
    let Some(checksums_url) = &asset.checksums_url else {
        events.log(format!(
            "{} No checksum file found for this release, skipping verification.",
            tag
        ));
        return Ok(());
    };
    let Ok(response) = client.get(checksums_url).send().await else {
        events.log(format!(
            "{} Could not fetch checksum file, skipping verification.",
            tag
        ));
        return Ok(());
    };
    let Ok(text) = response.text().await else {
        events.log(format!(
            "{} Could not read checksum file, skipping verification.",
            tag
        ));
        return Ok(());
    };
    let Some(expected) = parse_sha256_for_file(&text, &asset.name) else {
        events.log(format!(
            "{} Checksum entry not found for this asset, skipping verification.",
            tag
        ));
        return Ok(());
    };
    match sha256_hex(archive) {
        Ok(actual) if actual.eq_ignore_ascii_case(expected) => {
            events.log(format!("{} Checksum verified.", tag));
            Ok(())
        }
        Ok(_) => Err("Checksum verification failed: the downloaded file does not match SHA256SUMS.txt. Aborting install.".to_string()),
        Err(e) => {
            events.log(format!("{} Could not compute checksum: {}", tag, e));
            Ok(())
        }
    }
}

fn unpack(
    events: &Events,
    spec: &ReleaseSpec,
    archive: &Path,
    destination: &Path,
) -> Result<(), String> {
    let tag = spec.log_tag;
    if spec.extension == ".zip" {
        events.log(format!("{} Decompressing ZIP archive...", tag));
        let file =
            std::fs::File::open(archive).map_err(|e| format!("Failed to open zip: {}", e))?;
        let mut zip =
            zip::ZipArchive::new(file).map_err(|e| format!("Failed to read zip archive: {}", e))?;
        zip.extract(destination)
            .map_err(|e| format!("Failed to extract: {}", e))
    } else {
        events.log(format!("{} Decompressing TAR.GZ archive...", tag));
        let file =
            std::fs::File::open(archive).map_err(|e| format!("Failed to open tar.gz: {}", e))?;
        Archive::new(GzDecoder::new(file))
            .unpack(destination)
            .map_err(|e| format!("Failed to extract tar: {}", e))
    }
}

fn sha256_hex(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).map_err(|e| e.to_string())?;
    Ok(format!("{:x}", hasher.finalize()))
}

// SHA256SUMS.txt lines look like "<hexhash>  <filename>" (sha256sum's default
// text-mode format), occasionally with a leading '*' before the name in
// binary mode.
fn parse_sha256_for_file<'a>(sums_text: &'a str, filename: &str) -> Option<&'a str> {
    sums_text.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        (name == filename).then_some(hash)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> ReleaseSpec {
        ReleaseSpec {
            component: Component::Gnirehtet,
            repo: "owner/tool",
            log_tag: "[TEST]",
            platform: "linux64".to_string(),
            extension: ".zip",
            matches_asset: Box::new(|name| {
                name.starts_with("tool-linux64-") && name.ends_with(".zip")
            }),
            guess_asset_name: Box::new(|tag| format!("tool-linux64-{}.zip", tag)),
            verify_checksum: true,
        }
    }

    #[test]
    fn test_parse_sha256_for_file_finds_the_entry() {
        let sums = "aaa111  tool-win64-v1.zip\nbbb222 *tool-linux64-v1.zip\n";
        assert_eq!(
            parse_sha256_for_file(sums, "tool-linux64-v1.zip"),
            Some("bbb222")
        );
        assert_eq!(
            parse_sha256_for_file(sums, "tool-win64-v1.zip"),
            Some("aaa111")
        );
        assert_eq!(parse_sha256_for_file(sums, "missing.zip"), None);
    }

    #[test]
    fn test_parse_sha256_for_file_skips_malformed_lines() {
        let sums = "\nnonsense\nccc333  tool-linux64-v1.zip\n";
        assert_eq!(
            parse_sha256_for_file(sums, "tool-linux64-v1.zip"),
            Some("ccc333")
        );
    }

    #[test]
    fn test_find_asset_picks_the_archive_and_the_checksums() {
        let release = serde_json::json!({ "assets": [
            { "name": "tool-win64-v1.zip", "browser_download_url": "https://x/win" },
            { "name": "tool-linux64-v1.zip", "browser_download_url": "https://x/linux" },
            { "name": "SHA256SUMS.txt", "browser_download_url": "https://x/sums" },
        ] });
        let asset = find_asset(&release, &spec()).expect("asset");
        assert_eq!(asset.name, "tool-linux64-v1.zip");
        assert_eq!(asset.url, "https://x/linux");
        assert_eq!(asset.checksums_url.as_deref(), Some("https://x/sums"));
    }

    #[test]
    fn test_find_asset_without_a_matching_archive_is_none() {
        let release = serde_json::json!({ "assets": [
            { "name": "tool-macos-v1.zip", "browser_download_url": "https://x/mac" },
        ] });
        assert!(find_asset(&release, &spec()).is_none());
    }
}
