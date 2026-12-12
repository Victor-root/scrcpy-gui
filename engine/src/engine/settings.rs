//! Reading and changing the saved settings.

use crate::events::Event;
use crate::settings::Settings;

use super::Engine;

impl Engine {
    pub fn settings(&self) -> Settings {
        self.0.settings.get()
    }

    /// Applies `change` to the settings and saves them. Raises
    /// [`Event::SettingsChanged`] when something actually changed.
    pub fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
        if self.0.settings.update(change)? {
            self.notify_settings_changed();
        }
        Ok(())
    }

    fn notify_settings_changed(&self) {
        self.0
            .events
            .emit(Event::SettingsChanged(Box::new(self.0.settings.get())));
    }

    /// The folder the user pointed scrcpy and adb at, if any.
    pub(crate) fn custom_path(&self) -> Option<String> {
        self.0.settings.get().config.scrcpy_path
    }
}
