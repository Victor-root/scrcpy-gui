//! Keeping the device list current, and connecting to wireless devices.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};
use std::time::Duration;

use crate::adb::devices::{get_devices, get_mdns_devices};
use crate::adb::shell::{adb_shell, run_terminal_command};
use crate::devices::{
    friendly_name_command, is_connection_failure, parse_friendly_name, ConnectResult,
    DeviceSnapshot, PairResult, ScanReport,
};
use crate::events::Event;
use crate::window;

use super::{Engine, Inner};

/// How often the background monitor looks at adb.
const SCAN_INTERVAL: Duration = Duration::from_secs(5);
/// How often recent wireless endpoints that dropped are tried again.
const RECONNECT_INTERVAL: Duration = Duration::from_secs(25);
/// Settling: how many extra looks, and how far apart.
const SETTLE_ATTEMPTS: u32 = 8;
const SETTLE_DELAY: Duration = Duration::from_secs(2);

/// Marks the device list as refreshing for as long as it lives.
struct SyncGuard(Arc<Inner>);

impl Drop for SyncGuard {
    fn drop(&mut self) {
        self.0.syncing.store(false, Ordering::SeqCst);
        self.0.events.emit(Event::DevicesSyncing(false));
    }
}

impl Engine {
    pub fn devices(&self) -> DeviceSnapshot {
        self.0.devices.lock().unwrap().snapshot()
    }

    /// Chooses the device the front end is working on. Global shortcuts act
    /// on it when no mirror window has the focus.
    pub fn select_device(&self, device: Option<String>) {
        let (before, after) = {
            let mut registry = self.0.devices.lock().unwrap();
            let before = registry.snapshot();
            registry.set_active(device);
            (before, registry.snapshot())
        };
        self.publish_devices(before, after);
    }

    /// Looks at adb once and updates the list. Returns what changed.
    pub async fn refresh_devices(&self) -> Result<ScanReport, String> {
        let Some(_sync) = self.begin_sync() else {
            return Ok(ScanReport {
                count: self.devices().devices.len(),
                ..ScanReport::default()
            });
        };
        self.scan_once().await
    }

    /// Keeps looking until two readings in a row agree. adb reconnects a
    /// known device on its own, but not instantly: right after startup or
    /// pairing a single look can miss it, even miss its mDNS record entirely.
    /// The list is shown as refreshing for the whole wait.
    pub async fn refresh_until_settled(&self) -> Result<(), String> {
        let Some(_sync) = self.begin_sync() else {
            return Ok(());
        };
        let mut previous: Option<DeviceSnapshot> = None;
        for attempt in 0..=SETTLE_ATTEMPTS {
            self.scan_once().await?;
            let current = self.devices();
            if previous.as_ref() == Some(&current) {
                break;
            }
            previous = Some(current);
            if attempt < SETTLE_ATTEMPTS {
                tokio::time::sleep(SETTLE_DELAY).await;
            }
        }
        Ok(())
    }

    /// Starts the background work that keeps the list current without being
    /// asked: a scan every few seconds, and a quiet retry of recent wireless
    /// endpoints that are no longer connected. Does nothing if already started.
    /// Must be called from inside a Tokio runtime.
    pub fn start_monitoring(&self) {
        if self.0.monitor_started.swap(true, Ordering::SeqCst) {
            return;
        }
        spawn_loop(
            Arc::downgrade(&self.0),
            SCAN_INTERVAL,
            |engine| async move {
                if !engine.0.syncing.load(Ordering::SeqCst) {
                    let _ = engine.scan_once().await;
                }
            },
        );
        spawn_loop(
            Arc::downgrade(&self.0),
            RECONNECT_INTERVAL,
            |engine| async move {
                engine.reconnect_recent().await;
            },
        );
    }

    /// Pauses or resumes the background work, e.g. while the window is hidden
    /// and there is nothing on screen to update.
    pub fn set_monitoring_paused(&self, paused: bool) {
        self.0.monitoring_paused.store(paused, Ordering::SeqCst);
    }

    /// Connects to `ip:port`. If adb cannot reach it, the stale entry is
    /// dropped and the connection tried once more. A success is remembered.
    pub async fn connect_device(&self, ip: &str) -> Result<ConnectResult, String> {
        let sync = self.begin_sync();
        let path = self.custom_path();

        let mut outcome = self.adb_connect(ip.to_string(), path.clone(), None).await?;
        let mut retried = false;
        if !outcome.success && is_connection_failure(&outcome.message) {
            retried = true;
            let _ =
                run_terminal_command(None, format!("adb disconnect {}", ip), path.clone()).await;
            tokio::time::sleep(Duration::from_millis(500)).await;
            outcome = self.adb_connect(ip.to_string(), path, None).await?;
        }

        if outcome.success {
            self.update_settings(|s| s.remember_connection(ip))?;
            // Let adb settle before reading its list again.
            tokio::time::sleep(Duration::from_secs(1)).await;
            drop(sync);
            self.refresh_devices().await?;
        }

        let stale_port_hint = !outcome.success && is_connection_failure(&outcome.message);
        Ok(ConnectResult {
            outcome,
            retried,
            stale_port_hint,
        })
    }

    /// Pairs with a device showing its pairing code, then waits for it to appear.
    pub async fn pair_device(&self, ip: &str, code: &str) -> Result<PairResult, String> {
        let outcome = self
            .adb_pair(ip.to_string(), code.to_string(), self.custom_path())
            .await?;
        if outcome.success {
            self.refresh_until_settled().await?;
        }
        let protocol_fault = !outcome.success && outcome.message.contains("protocol fault");
        Ok(PairResult {
            outcome,
            protocol_fault,
        })
    }

    pub fn internet_sharing_devices(&self) -> Vec<String> {
        let mut devices: Vec<String> = self
            .0
            .gnirehtet
            .active_devices
            .lock()
            .unwrap()
            .iter()
            .cloned()
            .collect();
        devices.sort();
        devices
    }

    fn begin_sync(&self) -> Option<SyncGuard> {
        self.0
            .syncing
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()?;
        self.0.events.emit(Event::DevicesSyncing(true));
        Some(SyncGuard(self.0.clone()))
    }

    async fn scan_once(&self) -> Result<ScanReport, String> {
        let path = self.custom_path();
        let listing = get_devices(path.clone()).await;
        // An unreadable mDNS list just means nothing is advertising.
        let discovered = get_mdns_devices(path).await.unwrap_or_default();

        let (before, after, change) = {
            let mut registry = self.0.devices.lock().unwrap();
            let before = registry.snapshot();
            registry.set_discovered(discovered);
            let change = listing
                .as_ref()
                .ok()
                .map(|l| registry.apply_listing(l.clone()));
            (before, registry.snapshot(), change)
        };
        let change = match (change, listing) {
            (Some(change), _) => change,
            (None, Err(message)) => return Err(message),
            (None, Ok(_)) => unreachable!("a readable listing is always applied"),
        };

        for serial in &change.added {
            self.0.events.emit(Event::DeviceAdded {
                serial: serial.clone(),
            });
        }
        for serial in &change.removed {
            self.0.events.emit(Event::DeviceRemoved {
                serial: serial.clone(),
            });
            // Internet sharing outlives mirroring, so a device vanishing is
            // the only signal left to clean it up.
            if self
                .0
                .gnirehtet
                .active_devices
                .lock()
                .unwrap()
                .contains(serial)
            {
                let _ = self
                    .stop_reverse_tethering(serial.clone(), self.custom_path())
                    .await;
            }
        }
        self.publish_devices(before, after.clone());
        self.look_up_friendly_names();

        Ok(ScanReport {
            added: change.added,
            removed: change.removed,
            count: after.devices.len(),
        })
    }

    /// Raises the change events and keeps the global shortcuts pointed at the
    /// selected device.
    fn publish_devices(&self, before: DeviceSnapshot, after: DeviceSnapshot) {
        if before.active != after.active {
            window::target::set_active_device(&self.0.scrcpy, after.active.clone());
        }
        if before != after {
            self.0.events.emit(Event::DevicesChanged(after));
        }
    }

    /// Asks each newly seen device for its friendly name, one adb call each.
    fn look_up_friendly_names(&self) {
        let fresh = self.0.devices.lock().unwrap().take_unnamed();
        for serial in fresh {
            let engine = self.clone();
            tokio::spawn(async move {
                let reply = adb_shell(
                    serial.clone(),
                    friendly_name_command(&serial).to_string(),
                    engine.custom_path(),
                )
                .await;
                let output = match reply {
                    Ok(reply) if reply.success => reply.output,
                    _ => String::new(),
                };
                let Some(name) = parse_friendly_name(&serial, &output) else {
                    return;
                };
                let (before, after) = {
                    let mut registry = engine.0.devices.lock().unwrap();
                    let before = registry.snapshot();
                    registry.set_friendly_name(&serial, name);
                    (before, registry.snapshot())
                };
                engine.publish_devices(before, after);
            });
        }
    }

    /// Legacy wireless connections (a plain `ip:port`, e.g. a set-top box
    /// switched to `adb tcpip`) are not remembered by adb once its server
    /// restarts or the link drops, so nothing reconnects them the way a paired
    /// phone reconnects on its own. Retry only addresses the user connected to
    /// themselves, never anything merely discovered, and say nothing about a
    /// device that is simply offline.
    async fn reconnect_recent(&self) {
        let recent = self.settings().recent_connections;
        let connected = self.0.devices.lock().unwrap().serials().to_vec();
        for endpoint in recent.into_iter().filter(|ip| !connected.contains(ip)) {
            let _ = self
                .adb_connect(endpoint, self.custom_path(), Some(true))
                .await;
        }
    }
}

/// Runs `tick` every `period` until the engine is dropped, skipping ticks
/// while monitoring is paused.
fn spawn_loop<F, Fut>(engine: Weak<Inner>, period: Duration, tick: F)
where
    F: Fn(Engine) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + Send,
{
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(period);
        loop {
            interval.tick().await;
            let Some(inner) = engine.upgrade() else {
                return;
            };
            if inner.monitoring_paused.load(Ordering::SeqCst) {
                continue;
            }
            tick(Engine(inner)).await;
        }
    });
}
