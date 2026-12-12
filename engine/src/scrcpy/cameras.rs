//! Reading the camera list scrcpy prints for `--list-cameras`.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Camera {
    pub id: String,
    /// What to show: the id followed by what scrcpy said about the camera.
    pub name: String,
}

/// Understands both layouts scrcpy has used:
/// `--camera-id=0    (back, 4080x3060, fps=[15, 30])` (3.x and later) and
/// `- [0] (3264x2448) back, macro` (older).
pub(crate) fn parse_cameras(output: &str) -> Vec<Camera> {
    output
        .lines()
        .filter_map(|line| parse_line(line.trim()))
        .collect()
}

fn parse_line(line: &str) -> Option<Camera> {
    if let Some(rest) = line.strip_prefix("--camera-id=") {
        let (id, details) = rest.split_once('(')?;
        let id = id.trim();
        let (details, _) = details.split_once(')').unwrap_or((details, ""));
        return is_id(id).then(|| Camera {
            id: id.to_string(),
            name: format!("{}: {}", id, details),
        });
    }

    let rest = line.strip_prefix('-').unwrap_or(line).trim_start();
    let rest = rest.strip_prefix('[')?;
    let (id, rest) = rest.split_once(']')?;
    let (resolution, metadata) = rest.trim_start().strip_prefix('(')?.split_once(')')?;
    let metadata = metadata.trim();
    is_id(id).then(|| Camera {
        id: id.to_string(),
        name: format!(
            "{}: {} ({})",
            id,
            if metadata.is_empty() {
                "Camera"
            } else {
                metadata
            },
            resolution
        ),
    })
}

fn is_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_current_layout() {
        let output = "[server] INFO: List of cameras:\n    --camera-id=0    (back, 4080x3060, fps=[15, 20, 24, 30])\n    --camera-id=1    (front, 3264x2448, fps=[15, 30])\n";
        assert_eq!(
            parse_cameras(output),
            vec![
                Camera {
                    id: "0".into(),
                    name: "0: back, 4080x3060, fps=[15, 20, 24, 30]".into()
                },
                Camera {
                    id: "1".into(),
                    name: "1: front, 3264x2448, fps=[15, 30]".into()
                },
            ]
        );
    }

    #[test]
    fn test_older_layout() {
        let output =
            "List of cameras:\n    - [0] (3264x2448) back, macro\r\n    - [1] (1920x1080)\n";
        assert_eq!(
            parse_cameras(output),
            vec![
                Camera {
                    id: "0".into(),
                    name: "0: back, macro (3264x2448)".into()
                },
                Camera {
                    id: "1".into(),
                    name: "1: Camera (1920x1080)".into()
                },
            ]
        );
    }

    #[test]
    fn test_other_lines_are_ignored() {
        assert!(parse_cameras("scrcpy 3.1\nERROR: no camera\n\n").is_empty());
    }
}
