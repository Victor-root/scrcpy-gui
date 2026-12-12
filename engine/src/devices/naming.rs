//! Finding a human-friendly name for a device.

/// An Android Studio emulator, serial `emulator-<port>`.
fn is_emulator(serial: &str) -> bool {
    serial
        .strip_prefix("emulator-")
        .is_some_and(|port| !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()))
}

/// The `adb shell` command that prints what [`parse_friendly_name`] needs.
/// Emulators never have a meaningful marketing name and their model is a
/// generic SDK build string, so they are asked for the AVD's own name instead.
pub(crate) fn friendly_name_command(serial: &str) -> &'static str {
    if is_emulator(serial) {
        "getprop ro.boot.qemu.avd_name; getprop ro.kernel.qemu.avd_name"
    } else {
        "getprop ro.product.marketname; getprop ro.product.manufacturer; getprop ro.product.model"
    }
}

/// Turns the output of [`friendly_name_command`] into a name. An emulator
/// keeps its serial next to the AVD name so several instances of the same
/// image stay distinguishable, and falls back to the bare serial rather than
/// the ugly SDK model string.
pub(crate) fn parse_friendly_name(serial: &str, output: &str) -> Option<String> {
    let lines = || output.lines().map(str::trim);

    if is_emulator(serial) {
        let avd_name = lines().find(|line| !line.is_empty());
        return Some(match avd_name {
            Some(name) => format!("{} ({})", name.replace('_', " "), serial),
            None => serial.to_string(),
        });
    }

    let mut fields = lines();
    let marketname = fields.next().unwrap_or("");
    let manufacturer = fields.next().unwrap_or("");
    let model = fields.next().unwrap_or("");

    // Most devices never set a marketing name; scrcpy's own device log falls
    // back to manufacturer plus model for the same reason. Skip the
    // manufacturer when the model already starts with it.
    let name = if !marketname.is_empty() {
        marketname.to_string()
    } else if !manufacturer.is_empty()
        && !model.is_empty()
        && !model
            .to_lowercase()
            .starts_with(&manufacturer.to_lowercase())
    {
        format!("{} {}", manufacturer, model)
    } else {
        model.to_string()
    };
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_emulator_serials_are_recognised() {
        assert!(is_emulator("emulator-5554"));
        assert!(!is_emulator("emulator-"));
        assert!(!is_emulator("emulator-55x4"));
        assert!(!is_emulator("0123456789ABCDEF"));
        assert!(!is_emulator("192.168.1.20:5555"));
    }

    #[test]
    fn test_marketing_name_wins() {
        assert_eq!(
            parse_friendly_name("R58M123", "Galaxy S23\nsamsung\nSM-S911B\n").as_deref(),
            Some("Galaxy S23")
        );
    }

    #[test]
    fn test_manufacturer_is_added_to_the_model_when_there_is_no_marketing_name() {
        assert_eq!(
            parse_friendly_name("R58M123", "\nOPPO\nCPH2697\n").as_deref(),
            Some("OPPO CPH2697")
        );
    }

    #[test]
    fn test_manufacturer_is_not_repeated_when_the_model_already_has_it() {
        assert_eq!(
            parse_friendly_name("R58M123", "\nOPPO\nOPPO CPH2697\n").as_deref(),
            Some("OPPO CPH2697")
        );
    }

    #[test]
    fn test_model_alone_is_used_without_a_manufacturer() {
        assert_eq!(
            parse_friendly_name("R58M123", "\n\nPixel 8\n").as_deref(),
            Some("Pixel 8")
        );
    }

    #[test]
    fn test_no_properties_gives_no_name() {
        assert_eq!(parse_friendly_name("R58M123", "\n\n\n"), None);
    }

    #[test]
    fn test_emulator_uses_the_avd_name_and_keeps_the_serial() {
        assert_eq!(
            parse_friendly_name("emulator-5554", "Pixel_8_API_35\n\n").as_deref(),
            Some("Pixel 8 API 35 (emulator-5554)")
        );
    }

    #[test]
    fn test_emulator_without_an_avd_name_keeps_the_plain_serial() {
        assert_eq!(
            parse_friendly_name("emulator-5554", "\n\n").as_deref(),
            Some("emulator-5554")
        );
    }
}
