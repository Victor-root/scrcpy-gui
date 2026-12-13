//! Fictional devices and log lines for screenshots and frame-time tests. Compiled only with the `demo` feature.

use crate::app::App;
use scrcpy_engine::{Device, MdnsService};

impl App {
    pub fn demo(&mut self) {
        let mode = std::env::var("SCRCPYGUI_DEMO").unwrap_or_default();
        if mode.is_empty() {
            return;
        }
        self.st.demo = true;
        let dev = |serial: &str, model: &str, name: &str| Device { serial: serial.into(), model: Some(model.into()), friendly_name: Some(name.into()) };
        self.st.devices.devices = vec![dev("7A2X0B4C", "Pixel 9", "Pixel 9"), dev("192.168.1.42:5555", "SM S911B", "Galaxy S23"), dev("192.168.1.58:5555", "AFTMM", "Fire TV Stick 4K")];
        self.st.devices.discovered = vec![
            MdnsService { name: "adb-R58M70ZK3QX".into(), service: "_adb-tls-connect._tcp".into(), address: "192.168.1.67:37215".into() },
            MdnsService { name: "adb-R58M70ZK3QX".into(), service: "_adb-tls-pairing._tcp".into(), address: "192.168.1.67:41233".into() },
            MdnsService { name: "adb-ZQ91KT2".into(), service: "_adb-tls-connect._tcp".into(), address: "192.168.1.73:44117".into() },
        ];
        self.st.devices.active = Some("7A2X0B4C".into());
        self.st.scrcpy.found = true;
        self.st.scrcpy.checked = true;
        self.st.scrcpy.version = "4.0".into();
        self.st.scrcpy.latest = Some("4.0.1".into());
        self.st.gn.found = true;
        self.st.gn.checked = true;
        for l in [
            "[SYSTEM] Using scrcpy: scrcpy-bin/scrcpy.exe",
            "[SYSTEM] Using adb: scrcpy-bin/adb.exe",
            "[ADB] connected to 192.168.1.42:5555",
            "[GNIREHTET] Relay server ready",
            "> scrcpy -s 7A2X0B4C --video-codec=h264 --video-bit-rate 8M",
        ] {
            self.log_line(l);
        }
        if mode == "run" {
            self.st.running.insert("7A2X0B4C".into(), "mirror".into());
            self.st.sharing.insert("7A2X0B4C".into());
            self.st.relay = true;
        }
    }
}
