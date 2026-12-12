use serde::Serialize;

use crate::adb::devices::MdnsService;

/// A device adb reports as ready.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Device {
    pub serial: String,
    /// The model adb printed (`SM_S911B` shown as `SM S911B`).
    pub model: Option<String>,
    /// A nicer name (`Galaxy S23`) once it has been looked up on the device.
    pub friendly_name: Option<String>,
}

impl Device {
    /// What to show a person: the friendly name, else the model, else the serial.
    /// Never used to tell devices apart, the serial does that.
    pub fn label(&self) -> &str {
        self.friendly_name
            .as_deref()
            .or(self.model.as_deref())
            .unwrap_or(&self.serial)
    }
}

/// Everything the device list shows at one moment.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DeviceSnapshot {
    pub devices: Vec<Device>,
    /// Wireless-debugging endpoints seen on the network and not connected yet,
    /// either ready to connect or waiting on their pairing screen.
    pub discovered: Vec<MdnsService>,
    pub active: Option<String>,
}
