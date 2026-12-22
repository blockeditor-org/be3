//! How the platform's displays and input devices are set up, which the app hands its platform and
//! the platform hands back where it had to change it.

use crate::{InputDevice, PointerSettings};

pub use crate::types::{
    DisplayConfig, DisplaySetup, InputConfig, InputRemap, KeyboardConfig, PointerDevice,
    PointerSetup, Pointing,
};

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            layout: String::new(),
            variant: String::new(),
            options: String::new(),
            repeat_delay: 600,
            repeat_rate: 25,
        }
    }
}

impl KeyboardConfig {
    /// Whether it names the keymap `other` does, whatever their repeats.
    pub fn same_keymap(&self, other: &Self) -> bool {
        let keymap = |config: &Self| {
            (
                config.layout.clone(),
                config.variant.clone(),
                config.options.clone(),
            )
        };
        keymap(self) == keymap(other)
    }
}

impl DisplayConfig {
    /// How the display `id` is set up.
    pub fn display(&self, id: &str) -> DisplaySetup {
        self.displays
            .iter()
            .find(|display| display.id == id)
            .cloned()
            .unwrap_or_else(|| DisplaySetup {
                id: id.to_owned(),
                ..DisplaySetup::default()
            })
    }

    /// Changes how the display `id` is set up.
    pub fn change(&mut self, id: &str, change: impl FnOnce(&mut DisplaySetup)) {
        let mut display = self.display(id);
        change(&mut display);
        match self.displays.iter_mut().find(|held| held.id == id) {
            Some(held) => *held = display,
            None => self.displays.push(display),
        }
    }
}

impl InputConfig {
    /// The settings `device` has, its own over every device's.
    pub fn pointer(&self, device: &InputDevice) -> PointerSettings {
        self.setup(device)
            .map(|setup| setup.settings)
            .unwrap_or_default()
            .or(self.every_pointer)
    }

    /// The display chosen for `device`'s touches.
    pub fn display(&self, device: &InputDevice) -> Option<&str> {
        self.setup(device)?.display.as_deref()
    }

    fn setup(&self, device: &InputDevice) -> Option<&PointerSetup> {
        self.pointers.iter().find(|setup| setup.device == *device)
    }
}
