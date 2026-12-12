//! The device list the engine keeps up to date, and the rules for updating it.

use std::collections::{HashMap, HashSet};

use crate::adb::devices::{DeviceListing, MdnsService};

use super::model::{Device, DeviceSnapshot};

/// What a scan changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ScanChange {
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

#[derive(Default)]
pub(crate) struct DeviceRegistry {
    serials: Vec<String>,
    models: HashMap<String, String>,
    friendly_names: HashMap<String, String>,
    /// Serials already asked for a friendly name, whether it worked or not, so
    /// the background scan never asks twice. A failed lookup is not retried
    /// until the app restarts; the label falls back to the model or serial.
    name_lookups_started: HashSet<String>,
    discovered: Vec<MdnsService>,
    active: Option<String>,
}

/// Whether an mDNS record is already among the connected devices. A device
/// connected with a plain `adb connect ip:port` is tracked under that
/// serial, but one connected through wireless debugging's own pairing is
/// tracked under its `adb-<name>._adb-tls-connect._tcp` serial, which never
/// matches the record's address. Checking both forms keeps a connected device
/// from being listed again as "discovered".
fn is_connected(record: &MdnsService, serials: &[String]) -> bool {
    serials.contains(&record.address) || serials.iter().any(|s| s.contains(&record.name))
}

/// Keeps the two record kinds the UI acts on: ready to connect, and waiting
/// on its "Pair device with pairing code" screen.
fn is_relevant(record: &MdnsService) -> bool {
    record.service.contains("_adb-tls-connect") || record.service.contains("_adb-tls-pairing")
}

impl DeviceRegistry {
    /// Replaces the device list with a fresh reading and reports the difference.
    pub(crate) fn apply_listing(&mut self, listing: DeviceListing) -> ScanChange {
        let added = listing
            .serials
            .iter()
            .filter(|s| !self.serials.contains(s))
            .cloned()
            .collect();
        let removed = self
            .serials
            .iter()
            .filter(|s| !listing.serials.contains(s))
            .cloned()
            .collect();

        self.serials = listing.serials;
        self.models = listing.models;
        if self.active.is_none() {
            self.active = self.serials.first().cloned();
        }
        ScanChange { added, removed }
    }

    pub(crate) fn set_discovered(&mut self, records: Vec<MdnsService>) {
        self.discovered = records.into_iter().filter(is_relevant).collect();
    }

    /// Serials that have never been asked for a friendly name. Marks them as
    /// asked, so each device is looked up once.
    pub(crate) fn take_unnamed(&mut self) -> Vec<String> {
        let fresh: Vec<String> = self
            .serials
            .iter()
            .filter(|s| !self.name_lookups_started.contains(*s))
            .cloned()
            .collect();
        self.name_lookups_started.extend(fresh.iter().cloned());
        fresh
    }

    pub(crate) fn set_friendly_name(&mut self, serial: &str, name: String) {
        self.friendly_names.insert(serial.to_string(), name);
    }

    pub(crate) fn serials(&self) -> &[String] {
        &self.serials
    }

    pub(crate) fn set_active(&mut self, device: Option<String>) {
        self.active = device;
    }

    /// Everything the UI needs to draw the list. Discovered endpoints that are
    /// already connected are left out.
    pub(crate) fn snapshot(&self) -> DeviceSnapshot {
        DeviceSnapshot {
            devices: self
                .serials
                .iter()
                .map(|serial| Device {
                    serial: serial.clone(),
                    model: self.models.get(serial).cloned(),
                    friendly_name: self.friendly_names.get(serial).cloned(),
                })
                .collect(),
            discovered: self
                .discovered
                .iter()
                .filter(|record| !is_connected(record, &self.serials))
                .cloned()
                .collect(),
            active: self.active.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(serials: &[&str]) -> DeviceListing {
        DeviceListing {
            serials: serials.iter().map(|s| s.to_string()).collect(),
            models: serials
                .iter()
                .map(|s| (s.to_string(), format!("model of {}", s)))
                .collect(),
        }
    }

    fn record(name: &str, service: &str, address: &str) -> MdnsService {
        MdnsService {
            name: name.to_string(),
            service: service.to_string(),
            address: address.to_string(),
        }
    }

    #[test]
    fn test_a_scan_reports_what_appeared_and_what_left() {
        let mut registry = DeviceRegistry::default();
        let first = registry.apply_listing(listing(&["a", "b"]));
        assert_eq!(
            first,
            ScanChange {
                added: vec!["a".into(), "b".into()],
                removed: vec![]
            }
        );

        let second = registry.apply_listing(listing(&["b", "c"]));
        assert_eq!(
            second,
            ScanChange {
                added: vec!["c".into()],
                removed: vec!["a".into()]
            }
        );

        let third = registry.apply_listing(listing(&["b", "c"]));
        assert_eq!(third, ScanChange::default());
    }

    #[test]
    fn test_the_first_device_becomes_active_and_stays_so() {
        let mut registry = DeviceRegistry::default();
        registry.apply_listing(listing(&[]));
        assert_eq!(registry.snapshot().active.as_deref(), None);

        registry.apply_listing(listing(&["a", "b"]));
        assert_eq!(registry.snapshot().active.as_deref(), Some("a"));

        registry.apply_listing(listing(&["b"]));
        assert_eq!(registry.snapshot().active.as_deref(), Some("a"));

        registry.set_active(Some("b".into()));
        registry.apply_listing(listing(&["a", "b"]));
        assert_eq!(registry.snapshot().active.as_deref(), Some("b"));
    }

    #[test]
    fn test_friendly_names_are_asked_once_per_device() {
        let mut registry = DeviceRegistry::default();
        registry.apply_listing(listing(&["a"]));
        assert_eq!(registry.take_unnamed(), vec!["a".to_string()]);
        assert!(registry.take_unnamed().is_empty());

        registry.apply_listing(listing(&["a", "b"]));
        assert_eq!(registry.take_unnamed(), vec!["b".to_string()]);
    }

    #[test]
    fn test_the_label_prefers_the_friendly_name_then_the_model() {
        let mut registry = DeviceRegistry::default();
        registry.apply_listing(listing(&["a"]));
        assert_eq!(registry.snapshot().devices[0].label(), "model of a");

        registry.set_friendly_name("a", "Galaxy S23".to_string());
        assert_eq!(registry.snapshot().devices[0].label(), "Galaxy S23");
    }

    #[test]
    fn test_only_connectable_and_pairing_records_are_kept() {
        let mut registry = DeviceRegistry::default();
        registry.set_discovered(vec![
            record("one", "_adb-tls-connect._tcp", "192.168.1.5:40000"),
            record("two", "_adb-tls-pairing._tcp", "192.168.1.6:41000"),
            record("three", "_adb._tcp", "192.168.1.7:5555"),
        ]);
        assert_eq!(discovered_names(&registry), vec!["one", "two"]);
    }

    #[test]
    fn test_a_connected_device_is_not_listed_again_as_discovered() {
        let mut registry = DeviceRegistry::default();
        registry.apply_listing(listing(&[
            "192.168.1.5:40000",
            "adb-ABC123-xyz._adb-tls-connect._tcp",
        ]));
        registry.set_discovered(vec![
            record("other", "_adb-tls-connect._tcp", "192.168.1.5:40000"),
            record(
                "adb-ABC123-xyz",
                "_adb-tls-connect._tcp",
                "192.168.1.9:37000",
            ),
            record("fresh", "_adb-tls-connect._tcp", "192.168.1.10:38000"),
        ]);
        assert_eq!(discovered_names(&registry), vec!["fresh"]);
    }

    #[test]
    fn test_discovered_records_are_replaced_as_a_whole() {
        let mut registry = DeviceRegistry::default();
        registry.set_discovered(vec![record("one", "_adb-tls-connect._tcp", "10.0.0.2:1")]);
        assert_eq!(discovered_names(&registry), vec!["one"]);

        registry.set_discovered(vec![]);
        assert!(discovered_names(&registry).is_empty());
    }

    fn discovered_names(registry: &DeviceRegistry) -> Vec<String> {
        registry
            .snapshot()
            .discovered
            .into_iter()
            .map(|r| r.name)
            .collect()
    }
}
