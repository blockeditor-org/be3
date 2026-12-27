use be_block_model::{Change, Document, Edit, Map, Model, ObjectId};
use be_wasm_schema::{Decode, Encode, Schema};
use uuid::Uuid;

use be_block_content::Root;
use be_block_content::layered::Layered;
use be_block_content::setting::Setting;
pub use be_lib_ui_preferences::{
    InputDevice, MAX_POINTER_SPEED, MIN_POINTER_SPEED, PointerSetting, PointerSettings,
    PointerSpeed,
};

pub const MIN_REPEAT_DELAY: u32 = 150;
pub const MAX_REPEAT_DELAY: u32 = 2000;
pub const DEFAULT_REPEAT_DELAY: u32 = 600;
pub const MIN_REPEAT_RATE: u32 = 1;
pub const MAX_REPEAT_RATE: u32 = 100;
pub const DEFAULT_REPEAT_RATE: u32 = 25;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct RepeatDelay(u32);

impl RepeatDelay {
    pub fn new(milliseconds: u32) -> Self {
        Self(milliseconds.clamp(MIN_REPEAT_DELAY, MAX_REPEAT_DELAY))
    }

    pub fn milliseconds(self) -> u32 {
        Self::new(self.0).0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct RepeatRate(u32);

impl RepeatRate {
    pub fn new(per_second: u32) -> Self {
        Self(per_second.clamp(MIN_REPEAT_RATE, MAX_REPEAT_RATE))
    }

    pub fn per_second(self) -> u32 {
        Self::new(self.0).0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct RemapperChoice {
    pub block: Uuid,
    pub editor: Uuid,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct InputSettings {
    pub keyboard_layout: Option<String>,
    pub keyboard_variant: Option<String>,
    pub keyboard_options: Option<String>,
    pub repeat_delay: Option<RepeatDelay>,
    pub repeat_rate: Option<RepeatRate>,
    /// Every pointer's speed, tapping and scrolling, a field apiece, and each device's own in a
    /// map apiece keyed by the device: an edit of one never puts back another written
    /// meanwhile.
    pub every_pointer_speed: Option<PointerSpeed>,
    pub every_tap_to_click: Option<bool>,
    pub every_natural_scroll: Option<bool>,
    pub pointer_speeds: Map<InputDevice, PointerSpeed>,
    pub pointer_taps_to_click: Map<InputDevice, bool>,
    pub pointer_natural_scrolls: Map<InputDevice, bool>,
    pub displays: Map<InputDevice, String>,
    pub middle_click_paste: Option<bool>,
    pub remapper: Option<RemapperChoice>,
}

impl InputSettings {
    pub fn repeat_delay(&self) -> u32 {
        self.repeat_delay
            .map_or(DEFAULT_REPEAT_DELAY, RepeatDelay::milliseconds)
    }

    pub fn repeat_rate(&self) -> u32 {
        self.repeat_rate
            .map_or(DEFAULT_REPEAT_RATE, RepeatRate::per_second)
    }

    pub fn middle_click_paste(&self) -> bool {
        self.middle_click_paste.unwrap_or(false)
    }

    pub fn set_remapper(choice: Option<RemapperChoice>) -> Edit {
        Self::REMAPPER.set(ObjectId::ROOT, &choice).into()
    }

    /// What every pointer is set to, unless a device's own says otherwise.
    pub fn every_pointer(&self) -> PointerSettings {
        PointerSettings {
            speed: self.every_pointer_speed,
            tap_to_click: self.every_tap_to_click,
            natural_scroll: self.every_natural_scroll,
        }
    }

    pub fn device_pointer(&self, device: &InputDevice) -> PointerSettings {
        PointerSettings {
            speed: self.pointer_speeds.get(device).copied(),
            tap_to_click: self.pointer_taps_to_click.get(device).copied(),
            natural_scroll: self.pointer_natural_scrolls.get(device).copied(),
        }
    }

    pub fn pointer(&self, device: &InputDevice) -> PointerSettings {
        self.device_pointer(device).or(self.every_pointer())
    }

    /// The devices any of their own pointer settings names, each once.
    pub fn pointer_devices(&self) -> Vec<InputDevice> {
        let mut devices: Vec<InputDevice> = Vec::new();
        let speeds = self.pointer_speeds.iter().map(|(device, _)| device);
        let taps = self.pointer_taps_to_click.iter().map(|(device, _)| device);
        let scrolls = self
            .pointer_natural_scrolls
            .iter()
            .map(|(device, _)| device);
        for device in speeds.chain(taps).chain(scrolls) {
            if !devices.contains(device) {
                devices.push(device.clone());
            }
        }
        devices
    }

    pub fn set_keyboard_layout(layout: Option<&str>) -> Edit {
        Self::KEYBOARD_LAYOUT
            .set(ObjectId::ROOT, &keyboard_name(layout))
            .into()
    }

    pub fn set_keyboard_variant(variant: Option<&str>) -> Edit {
        Self::KEYBOARD_VARIANT
            .set(ObjectId::ROOT, &keyboard_name(variant))
            .into()
    }

    pub fn set_keyboard_options(options: Option<&str>) -> Edit {
        Self::KEYBOARD_OPTIONS
            .set(ObjectId::ROOT, &keyboard_name(options))
            .into()
    }

    pub fn set_repeat_delay(milliseconds: Option<u32>) -> Edit {
        Self::REPEAT_DELAY
            .set(ObjectId::ROOT, &milliseconds.map(RepeatDelay::new))
            .into()
    }

    pub fn set_repeat_rate(per_second: Option<u32>) -> Edit {
        Self::REPEAT_RATE
            .set(ObjectId::ROOT, &per_second.map(RepeatRate::new))
            .into()
    }

    /// Sets `setting` for every pointer, letting go of what each device set of it.
    pub fn set_every_pointer(&self, setting: PointerSetting) -> Edit {
        let every = match setting {
            PointerSetting::Speed(speed) => {
                Self::EVERY_POINTER_SPEED.set(ObjectId::ROOT, &in_bounds(speed))
            }
            PointerSetting::TapToClick(on) => Self::EVERY_TAP_TO_CLICK.set(ObjectId::ROOT, &on),
            PointerSetting::NaturalScroll(on) => {
                Self::EVERY_NATURAL_SCROLL.set(ObjectId::ROOT, &on)
            }
        };
        let cleared = self
            .pointer_devices()
            .into_iter()
            .filter(|device| {
                self.device_pointer(device).with(setting.cleared()) != self.device_pointer(device)
            })
            .map(|device| Self::put_pointer(&device, setting.cleared()));
        std::iter::once(every).chain(cleared).collect()
    }

    pub fn set_device_pointer(&self, device: &InputDevice, setting: PointerSetting) -> Edit {
        Self::put_pointer(device, setting).into()
    }

    pub fn display(&self, device: &InputDevice) -> Option<&str> {
        self.displays.get(device).map(String::as_str)
    }

    pub fn set_display(device: &InputDevice, display: Option<&str>) -> Edit {
        Self::DISPLAYS
            .put(ObjectId::ROOT, device, display.map(str::to_owned).as_ref())
            .into()
    }

    /// `device`'s own `setting`, in the map it is kept in.
    fn put_pointer(device: &InputDevice, setting: PointerSetting) -> Change {
        match setting {
            PointerSetting::Speed(speed) => {
                Self::POINTER_SPEEDS.put(ObjectId::ROOT, device, in_bounds(speed).as_ref())
            }
            PointerSetting::TapToClick(on) => {
                Self::POINTER_TAPS_TO_CLICK.put(ObjectId::ROOT, device, on.as_ref())
            }
            PointerSetting::NaturalScroll(on) => {
                Self::POINTER_NATURAL_SCROLLS.put(ObjectId::ROOT, device, on.as_ref())
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerField {
    Speed,
    TapToClick,
    NaturalScroll,
}

impl PointerField {
    fn name(self) -> &'static str {
        match self {
            Self::Speed => "Pointer speed",
            Self::TapToClick => "Tap to click",
            Self::NaturalScroll => "Natural scrolling",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Speed => "speed",
            Self::TapToClick => "tap-to-click",
            Self::NaturalScroll => "natural-scroll",
        }
    }

    pub fn read(self, pointer: &PointerSettings) -> Option<PointerSetting> {
        match self {
            Self::Speed => pointer
                .speed
                .map(|speed| PointerSetting::Speed(Some(speed))),
            Self::TapToClick => pointer
                .tap_to_click
                .map(|on| PointerSetting::TapToClick(Some(on))),
            Self::NaturalScroll => pointer
                .natural_scroll
                .map(|on| PointerSetting::NaturalScroll(Some(on))),
        }
    }

    fn unset(self) -> PointerSetting {
        match self {
            Self::Speed => PointerSetting::Speed(None),
            Self::TapToClick => PointerSetting::TapToClick(None),
            Self::NaturalScroll => PointerSetting::NaturalScroll(None),
        }
    }
}

impl InputSettings {
    fn text_setting(
        key: &'static str,
        name: &'static str,
        get: fn(&Self) -> Option<String>,
        set: fn(Option<&str>) -> Edit,
    ) -> Setting<Self, String> {
        Setting::new(key, name, get, move |_, value: Option<String>| {
            set(value.as_deref())
        })
    }

    pub fn layout_setting() -> Setting<Self, String> {
        Self::text_setting(
            "keyboard-layout",
            "Keyboard layout",
            |settings| settings.keyboard_layout.clone(),
            Self::set_keyboard_layout,
        )
    }

    pub fn variant_setting() -> Setting<Self, String> {
        Self::text_setting(
            "keyboard-variant",
            "Keyboard variant",
            |settings| settings.keyboard_variant.clone(),
            Self::set_keyboard_variant,
        )
    }

    pub fn options_setting() -> Setting<Self, String> {
        Self::text_setting(
            "keyboard-options",
            "Keyboard options",
            |settings| settings.keyboard_options.clone(),
            Self::set_keyboard_options,
        )
    }

    pub fn repeat_delay_setting() -> Setting<Self, u32> {
        Setting::new(
            "repeat-delay",
            "Repeat delay",
            |settings: &Self| settings.repeat_delay.map(RepeatDelay::milliseconds),
            |_, delay| Self::set_repeat_delay(delay),
        )
        .with_default(Some(DEFAULT_REPEAT_DELAY))
    }

    pub fn repeat_rate_setting() -> Setting<Self, u32> {
        Setting::new(
            "repeat-rate",
            "Repeat rate",
            |settings: &Self| settings.repeat_rate.map(RepeatRate::per_second),
            |_, rate| Self::set_repeat_rate(rate),
        )
        .with_default(Some(DEFAULT_REPEAT_RATE))
    }

    pub fn middle_click_paste_setting() -> Setting<Self, bool> {
        Setting::field(
            "middle-click-paste",
            "Middle-click paste",
            Self::MIDDLE_CLICK_PASTE,
            |settings| settings.middle_click_paste,
        )
        .with_default(Some(false))
    }

    pub fn remapper_setting() -> Setting<Self, RemapperChoice> {
        Setting::field("remapper", "Remaps", Self::REMAPPER, |settings| {
            settings.remapper
        })
    }

    pub fn display_setting(device: InputDevice) -> Setting<Self, String> {
        let read = device.clone();
        Setting::new(
            format!(
                "pointer.{}.{}.{}.display",
                device.name, device.vendor, device.product
            ),
            "Display",
            move |settings: &Self| settings.display(&read).map(str::to_owned),
            move |_, display: Option<String>| Self::set_display(&device, display.as_deref()),
        )
    }

    pub fn pointer_setting(
        device: Option<InputDevice>,
        field: PointerField,
    ) -> Setting<Self, PointerSetting> {
        let key = match &device {
            Some(device) => format!(
                "pointer.{}.{}.{}.{}",
                device.name,
                device.vendor,
                device.product,
                field.key()
            ),
            None => format!("pointer.{}", field.key()),
        };
        let read = device.clone();
        Setting::new(
            key,
            field.name(),
            move |settings: &Self| match &read {
                Some(device) => field.read(&settings.pointer(device)),
                None => field.read(&settings.every_pointer()),
            },
            move |own: &Self, value| {
                let setting = value.unwrap_or(field.unset());
                match &device {
                    Some(device) => own.set_device_pointer(device, setting),
                    None => own.set_every_pointer(setting),
                }
            },
        )
    }
}

/// A pointer speed brought within its bounds, as one decoded from elsewhere may not be.
fn in_bounds(speed: Option<PointerSpeed>) -> Option<PointerSpeed> {
    speed.map(|speed| PointerSpeed::new(speed.get()))
}

fn keyboard_name(name: Option<&str>) -> Option<String> {
    name.map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

impl Layered for InputSettings {
    const NAME: &'static str = "Input";

    fn over(&self, lower: &Self) -> Self {
        // Each of a device's own settings over what is under it, and over every device's of
        // the layer above too; one the lower layer does not name is the upper's own.
        fn over<T: Copy + Encode + for<'a> Decode<'a>>(
            upper: &Map<InputDevice, T>,
            upper_every: Option<T>,
            lower: &Map<InputDevice, T>,
        ) -> Map<InputDevice, T> {
            lower
                .iter()
                .map(|(device, held)| {
                    let value = upper.get(device).copied().or(upper_every).unwrap_or(*held);
                    (device.clone(), value)
                })
                .chain(
                    upper
                        .iter()
                        .filter(|(device, _)| !lower.contains_key(*device))
                        .map(|(device, value)| (device.clone(), *value)),
                )
                .collect()
        }
        Self {
            keyboard_layout: self
                .keyboard_layout
                .clone()
                .or(lower.keyboard_layout.clone()),
            keyboard_variant: self
                .keyboard_variant
                .clone()
                .or(lower.keyboard_variant.clone()),
            keyboard_options: self
                .keyboard_options
                .clone()
                .or(lower.keyboard_options.clone()),
            repeat_delay: self.repeat_delay.or(lower.repeat_delay),
            repeat_rate: self.repeat_rate.or(lower.repeat_rate),
            every_pointer_speed: self.every_pointer_speed.or(lower.every_pointer_speed),
            every_tap_to_click: self.every_tap_to_click.or(lower.every_tap_to_click),
            every_natural_scroll: self.every_natural_scroll.or(lower.every_natural_scroll),
            pointer_speeds: over(
                &self.pointer_speeds,
                self.every_pointer_speed,
                &lower.pointer_speeds,
            ),
            pointer_taps_to_click: over(
                &self.pointer_taps_to_click,
                self.every_tap_to_click,
                &lower.pointer_taps_to_click,
            ),
            pointer_natural_scrolls: over(
                &self.pointer_natural_scrolls,
                self.every_natural_scroll,
                &lower.pointer_natural_scrolls,
            ),
            displays: lower
                .displays
                .iter()
                .filter(|(device, _)| !self.displays.contains_key(*device))
                .chain(self.displays.iter())
                .map(|(device, display)| (device.clone(), display.clone()))
                .collect(),
            middle_click_paste: self.middle_click_paste.or(lower.middle_click_paste),
            remapper: self.remapper.or(lower.remapper),
        }
    }
}

impl Root for InputSettings {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x696e_7075_742d_7365_7474_696e_6773_2d31);

    fn references(document: &Document<Self>, _: Option<Uuid>) -> Vec<Uuid> {
        let held = document.root();
        held.remapper.iter().map(|choice| choice.block).collect()
    }
}

pub type InputSettingsContent = Document<InputSettings>;
