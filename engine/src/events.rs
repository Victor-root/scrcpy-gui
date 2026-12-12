use std::sync::Arc;

use serde_json::{json, Value};

/// Everything the engine reports to whoever drives it.
#[derive(Debug, Clone)]
pub enum Event {
    Log(String),
    Status(Value),
    WindowPos { device: String, x: i32, y: i32 },
    DownloadProgress { percent: u64 },
    GnirehtetDownloadProgress { percent: u64 },
}

/// Cheap-to-clone handle the engine uses to push [`Event`]s to its host.
#[derive(Clone)]
pub struct Events(Arc<dyn Fn(Event) + Send + Sync>);

impl Events {
    pub fn new(sink: impl Fn(Event) + Send + Sync + 'static) -> Self {
        Self(Arc::new(sink))
    }

    pub(crate) fn emit(&self, event: Event) {
        (self.0)(event);
    }

    pub(crate) fn log(&self, message: impl Into<String>) {
        self.emit(Event::Log(message.into()));
    }

    pub(crate) fn status(&self, payload: Value) {
        self.emit(Event::Status(payload));
    }

    pub(crate) fn session(&self, device: &str, running: bool) {
        self.status(json!({ "device": device, "running": running }));
    }

    pub(crate) fn window_pos(&self, device: &str, x: i32, y: i32) {
        self.emit(Event::WindowPos { device: device.to_string(), x, y });
    }

    pub(crate) fn download_progress(&self, percent: u64) {
        self.emit(Event::DownloadProgress { percent });
    }

    pub(crate) fn gnirehtet_download_progress(&self, percent: u64) {
        self.emit(Event::GnirehtetDownloadProgress { percent });
    }
}
