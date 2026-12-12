//! The device workflow, run against a stand-in `adb` script.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use scrcpy_engine::{Engine, EngineOptions, Event};

const FAKE_ADB: &str = r#"#!/bin/sh
case "$1" in
  devices)
    echo "List of devices attached"
    echo "ABC123 device usb:1-1 product:p model:Pixel_8 device:d transport_id:1"
    echo "emulator-5554 device product:sdk model:sdk_gphone transport_id:2"
    ;;
  mdns)
    echo "List of discovered mdns services"
    printf 'adbname\t_adb-tls-connect._tcp\t192.168.1.9:37000\n'
    ;;
  connect)
    echo "connected to $2"
    ;;
  -s)
    serial="$2"; shift 2
    if [ "$1" = shell ]; then
      case "$serial" in
        emulator-*) echo "Pixel_8_API_35" ;;
        *) printf 'Galaxy S23\nsamsung\nSM-S911B\n' ;;
      esac
    fi
    ;;
esac
"#;

struct Bench {
    engine: Engine,
    events: Arc<Mutex<Vec<Event>>>,
    dir: PathBuf,
}

fn bench(name: &str) -> Bench {
    let dir =
        std::env::temp_dir().join(format!("scrcpy-engine-it-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let adb = dir.join("adb");
    fs::write(&adb, FAKE_ADB).unwrap();
    fs::set_permissions(&adb, fs::Permissions::from_mode(0o755)).unwrap();

    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let engine = Engine::new(
        EngineOptions {
            settings_path: Some(dir.join("settings.json")),
        },
        move |event| sink.lock().unwrap().push(event),
    );
    let folder = dir.to_string_lossy().to_string();
    engine
        .update_settings(|s| s.config.scrcpy_path = Some(folder))
        .unwrap();
    Bench {
        engine,
        events,
        dir,
    }
}

async fn wait_for(what: &str, condition: impl Fn() -> bool) {
    for _ in 0..100 {
        if condition() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("timed out waiting for {}", what);
}

#[tokio::test]
async fn test_a_refresh_lists_devices_and_selects_the_first() {
    let b = bench("refresh");
    let report = b.engine.refresh_devices().await.unwrap();
    assert_eq!(report.added, vec!["ABC123", "emulator-5554"]);
    assert!(report.removed.is_empty());
    assert_eq!(report.count, 2);

    let snapshot = b.engine.devices();
    assert_eq!(snapshot.active.as_deref(), Some("ABC123"));
    assert_eq!(snapshot.devices[0].model.as_deref(), Some("Pixel 8"));

    let events = b.events.lock().unwrap();
    assert!(events.contains(&Event::DeviceAdded {
        serial: "ABC123".to_string()
    }));
    assert!(events.contains(&Event::DevicesSyncing(true)));
    assert_eq!(
        events
            .last()
            .map(|e| matches!(e, Event::DevicesSyncing(false))
                || matches!(e, Event::DevicesChanged(_))),
        Some(true)
    );
    fs::remove_dir_all(&b.dir).unwrap();
}

#[tokio::test]
async fn test_friendly_names_are_looked_up_once_per_device() {
    let b = bench("names");
    b.engine.refresh_devices().await.unwrap();
    let engine = b.engine.clone();
    wait_for("friendly names", move || {
        let devices = engine.devices().devices;
        devices[0].friendly_name.as_deref() == Some("Galaxy S23")
            && devices[1].friendly_name.as_deref() == Some("Pixel 8 API 35 (emulator-5554)")
    })
    .await;
    assert_eq!(
        b.engine.devices().devices[1].label(),
        "Pixel 8 API 35 (emulator-5554)"
    );
    fs::remove_dir_all(&b.dir).unwrap();
}

#[tokio::test]
async fn test_discovered_endpoints_are_listed() {
    let b = bench("mdns");
    b.engine.refresh_devices().await.unwrap();
    let discovered = b.engine.devices().discovered;
    assert_eq!(discovered.len(), 1);
    assert_eq!(discovered[0].address, "192.168.1.9:37000");
    fs::remove_dir_all(&b.dir).unwrap();
}

#[tokio::test]
async fn test_selecting_a_device_is_reported() {
    let b = bench("select");
    b.engine.refresh_devices().await.unwrap();
    b.engine.select_device(Some("emulator-5554".to_string()));
    assert_eq!(b.engine.devices().active.as_deref(), Some("emulator-5554"));
    let events = b.events.lock().unwrap();
    let last_snapshot = events.iter().rev().find_map(|e| match e {
        Event::DevicesChanged(s) => Some(s.clone()),
        _ => None,
    });
    assert_eq!(
        last_snapshot.unwrap().active.as_deref(),
        Some("emulator-5554")
    );
    fs::remove_dir_all(&b.dir).unwrap();
}

#[tokio::test]
async fn test_a_successful_connection_is_remembered() {
    let b = bench("connect");
    let result = b.engine.connect_device("192.168.1.50:5555").await.unwrap();
    assert!(result.outcome.success);
    assert!(!result.retried);
    assert_eq!(
        b.engine.settings().recent_connections,
        vec!["192.168.1.50:5555"]
    );
    fs::remove_dir_all(&b.dir).unwrap();
}

#[tokio::test]
async fn test_the_terminal_targets_the_selected_device_and_logs() {
    let b = bench("terminal");
    b.engine.refresh_devices().await.unwrap();
    b.engine.select_device(Some("emulator-5554".to_string()));
    let output = b.engine.run_terminal("shell getprop").await.unwrap();
    assert!(output.success);
    assert_eq!(output.stdout.trim(), "Pixel_8_API_35");

    let logs: Vec<String> = b
        .events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            Event::Log(line) => Some(line.clone()),
            _ => None,
        })
        .collect();
    assert!(logs.contains(&"> adb shell getprop".to_string()));
    assert!(logs.contains(&"Pixel_8_API_35".to_string()));
    fs::remove_dir_all(&b.dir).unwrap();
}
