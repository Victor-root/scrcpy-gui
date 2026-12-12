use std::sync::Arc;

use crate::devices::DeviceSnapshot;
use crate::settings::Settings;

/// A downloadable tool the engine installs next to the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Component {
    Scrcpy,
    Gnirehtet,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadStage {
    Fetching { platform: String },
    Extracting,
    Complete { path: String },
}

/// Everything the engine reports to whoever drives it.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Log(String),
    SessionStatus {
        device: String,
        running: bool,
    },
    WindowPos {
        device: String,
        x: i32,
        y: i32,
    },
    Download {
        component: Component,
        stage: DownloadStage,
    },
    DownloadProgress {
        component: Component,
        percent: u64,
    },
    /// Internet sharing was switched on or off for a device.
    InternetSharing {
        device: String,
        active: bool,
    },
    /// The shared relay died: every device lost internet sharing at once.
    RelayDown,
    DevicesChanged(DeviceSnapshot),
    DeviceAdded {
        serial: String,
    },
    DeviceRemoved {
        serial: String,
    },
    /// A refresh started or finished; true while one is under way.
    DevicesSyncing(bool),
    SettingsChanged(Box<Settings>),
}

/// Cheap-to-clone handle the engine uses to push [`Event`]s to its host.
#[derive(Clone)]
pub(crate) struct Events(Arc<dyn Fn(Event) + Send + Sync>);

impl Events {
    pub(crate) fn new(sink: impl Fn(Event) + Send + Sync + 'static) -> Self {
        Self(Arc::new(sink))
    }

    pub(crate) fn emit(&self, event: Event) {
        (self.0)(event);
    }

    pub(crate) fn log(&self, message: impl Into<String>) {
        self.emit(Event::Log(message.into()));
    }

    pub(crate) fn session(&self, device: &str, running: bool) {
        self.emit(Event::SessionStatus {
            device: device.to_string(),
            running,
        });
    }

    pub(crate) fn window_pos(&self, device: &str, x: i32, y: i32) {
        self.emit(Event::WindowPos {
            device: device.to_string(),
            x,
            y,
        });
    }

    pub(crate) fn download_stage(&self, component: Component, stage: DownloadStage) {
        self.emit(Event::Download { component, stage });
    }

    pub(crate) fn download_progress(&self, component: Component, percent: u64) {
        self.emit(Event::DownloadProgress { component, percent });
    }
}
