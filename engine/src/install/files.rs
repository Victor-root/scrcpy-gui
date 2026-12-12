//! File helpers for merging an unpacked release into the bin folder.

use std::path::Path;

pub(crate) fn copy_dir_all(src: impl AsRef<Path>, dst: impl AsRef<Path>) -> std::io::Result<()> {
    let src_ref = src.as_ref();
    let dst_ref = dst.as_ref();

    // Canonicalize dst path if it exists to get absolute base path
    let canonical_dst = if dst_ref.exists() {
        dst_ref.canonicalize()?
    } else {
        std::fs::create_dir_all(dst_ref)?;
        dst_ref.canonicalize()?
    };

    for entry in std::fs::read_dir(src_ref)? {
        let entry = entry?;
        let entry_path = entry.path();
        let file_name = entry.file_name();

        // Prevent directory traversal elements in entry name
        let file_name_str = file_name.to_string_lossy();
        if file_name_str.contains("..")
            || file_name_str.contains('/')
            || file_name_str.contains('\\')
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Directory entry contains directory traversal components",
            ));
        }

        let target_path = dst_ref.join(&file_name);

        // Ensure destination path is strictly within the target base directory
        if let Some(parent_dir) = target_path.parent() {
            if parent_dir.exists() {
                let canonical_parent = parent_dir.canonicalize()?;
                if !canonical_parent.starts_with(&canonical_dst)
                    && canonical_parent != canonical_dst
                {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::PermissionDenied,
                        "Path traversal attempt detected during directory copy",
                    ));
                }
            }
        }

        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(&entry_path, &target_path)?;
        } else {
            replace_file(&entry_path, &target_path).map_err(|e| {
                std::io::Error::new(e.kind(), format!("{}: {}", target_path.display(), e))
            })?;
        }
    }
    Ok(())
}

// Windows refuses to overwrite a running executable or a loaded DLL (adb,
// a mirror's scrcpy, gnirehtet's relay) but allows renaming it, so the old
// file is moved aside first and deleted once nothing holds it anymore.
pub(crate) fn replace_file(src: &Path, target: &Path) -> std::io::Result<()> {
    if !target.exists() {
        return std::fs::copy(src, target).map(|_| ());
    }
    let mut aside_name = target.file_name().unwrap_or_default().to_os_string();
    aside_name.push(".old");
    let aside = target.with_file_name(aside_name);
    if aside.exists() {
        std::fs::remove_file(&aside)?;
    }
    std::fs::rename(target, &aside)?;
    if let Err(e) = std::fs::copy(src, target) {
        let _ = std::fs::rename(&aside, target);
        return Err(e);
    }
    let _ = std::fs::remove_file(&aside);
    Ok(())
}

// Release archives usually wrap their files in a single root folder.
pub(crate) fn merge_extracted_into(
    temp_extract_dir: &Path,
    extract_path: &Path,
) -> Result<(), String> {
    let mut entries = std::fs::read_dir(temp_extract_dir).map_err(|e| e.to_string())?;
    if let Some(entry) = entries.next() {
        let path = entry.map_err(|e| e.to_string())?.path();
        let source = if path.is_dir() {
            path.as_path()
        } else {
            temp_extract_dir
        };
        copy_dir_all(source, extract_path).map_err(|e| e.to_string())?;
    }
    Ok(())
}
