//! Messages from the engine and from background work, queued for the interface thread.

use crate::platform;
use scrcpy_engine::{Camera, ConnectResult, Event, Outcome, PairResult, ScanReport, ScrcpyStatus, ToolStatus, UpdateInfo};
use std::sync::Mutex;

pub enum Msg {
    Event(Event),
    Connect(String, Result<ConnectResult, String>),
    Pair(String, Result<PairResult, String>),
    /// The state of scrcpy and the version installed.
    Scrcpy(ScrcpyStatus, Option<String>),
    Gnirehtet(ToolStatus),
    Update(UpdateInfo),
    Cameras(String, Result<Vec<Camera>, String>),
    /// Sharing was switched for a device, with the error if it failed.
    SharingSwitched(String, Option<String>),
    StartFailed(String, String),
    Refreshed(Result<ScanReport, String>),
    PickedFolder(Pick, Option<String>),
    /// What to do with the files picked, and the device they were picked for.
    PickedFiles(Pick, String, Vec<String>),
    /// A file finished its way to a device: sent or installed, its name, the result.
    FileDone(Pick, String, Result<Outcome, String>),
    AdbRestarted(Result<Outcome, String>),
    Failed(String),
    /// A console command failed without a word.
    CommandFailed,
    Download(DownloadKind, bool),
    Saved(Result<String, String>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    RecordFolder,
    ToolsFolder,
    PushFile,
    InstallApk,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DownloadKind {
    Scrcpy,
    Gnirehtet,
}

static QUEUE: Mutex<Vec<Msg>> = Mutex::new(Vec::new());

pub fn send(m: Msg) {
    if let Ok(mut q) = QUEUE.lock() {
        q.push(m);
    }
    platform::wake();
}

pub fn take() -> Vec<Msg> {
    QUEUE.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}
