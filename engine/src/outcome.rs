//! Typed results shared by the engine's operations. Their serialized shape is
//! a stable shape, for front ends that read them as JSON.

use serde::Serialize;

/// The result of an operation that either worked or failed with a reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub success: bool,
    pub message: String,
}

impl Outcome {
    pub fn ok(message: impl Into<String>) -> Self {
        Self {
            success: true,
            message: message.into(),
        }
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self {
            success: false,
            message: message.into(),
        }
    }
}

/// Text captured from a command that ran to completion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShellOutput {
    pub success: bool,
    pub output: String,
}

/// What the terminal box gets back: both streams, and which tool ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TerminalOutput {
    pub success: bool,
    pub binary: String,
    pub stdout: String,
    pub stderr: String,
}

/// Whether a tool (scrcpy, Gnirehtet) is installed and runnable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolStatus {
    pub found: bool,
    pub message: String,
}
