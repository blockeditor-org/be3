//! What the account's settings have the device do, in the terms its host is told it in
//! (be3:stack's `device-settings`): the display and input settings made into the platform's
//! configurations, and a change the platform made to its displays written back to them.

use std::collections::BTreeSet;
use std::time::Duration;

use be_block::DisplaySettings;
use be_block::display_settings::{Arrangement, CanvasTouch, ScreenPlace, ThemeKind};
use be_block_content::SettingsLayer;
use be_block_input::InputSettings;
use be_lib_geometry::pos2;
use be_lib_ui_types::{
    DisplayConfig, DisplaySetup, DisplayUse, InputConfig, InputRemap, KeyboardConfig, PointerSetup,
};
use be_wasm_host_types::DisplayChange;
use be_wasm_stack_api::SessionSettings;

use crate::held_settings::HeldSettings;

pub fn session(settings: &DisplaySettings) -> SessionSettings {
    let seconds = |after: Option<Duration>| after.map(|after| after.as_secs());
    SessionSettings {
        displays: displays(settings),
        preferences: settings.preferences(),
        glass: settings.glass(),
        scale: settings.scale_percent(),
        keyboard_height: settings.keyboard_percent(),
        displays_off_after: seconds(settings.screen_off().after()),
        lock_after: seconds(settings.lock_time()),
    }
}

fn displays(settings: &DisplaySettings) -> DisplayConfig {
    let arrangement = settings.arrangement();
    let mut ids = settings.screen_ids();
    ids.extend(arrangement.places.iter().map(|place| place.id.clone()));
    DisplayConfig {
        displays: ids
            .into_iter()
            .map(|id| DisplaySetup {
                mode: settings.mode(&id),
                rotation: settings.rotation(&id),
                scale: settings.screen_scale(&id),
                used: settings.used(&id),
                position: arrangement
                    .place(&id)
                    .map(|(x, y)| pos2(x as f32, y as f32)),
                id,
            })
            .collect(),
        main: arrangement.main,
    }
}

pub fn input(settings: &InputSettings, remap: Option<InputRemap>) -> InputConfig {
    let mut devices = settings.pointer_devices();
    for (device, _) in settings.displays.iter() {
        if !devices.contains(device) {
            devices.push(device.clone());
        }
    }
    InputConfig {
        keyboard: KeyboardConfig {
            layout: settings.keyboard_layout.clone().unwrap_or_default(),
            variant: settings.keyboard_variant.clone().unwrap_or_default(),
            options: settings.keyboard_options.clone().unwrap_or_default(),
            repeat_delay: settings.repeat_delay(),
            repeat_rate: settings.repeat_rate(),
        },
        every_pointer: settings.every_pointer(),
        pointers: devices
            .into_iter()
            .map(|device| PointerSetup {
                settings: settings.device_pointer(&device),
                display: settings.display(&device).map(str::to_owned),
                device,
            })
            .collect(),
        middle_click_paste: settings.middle_click_paste(),
        remap,
    }
}

/// Writes what `change` changed of each display, each setting to the layer it is kept in; the
/// mode a display fell back to stays on this device.
pub fn change_displays(held: &mut HeldSettings<DisplaySettings>, change: &DisplayChange) {
    let DisplayChange {
        from,
        to,
        fallen_back,
    } = change;
    let ids: BTreeSet<&String> = from
        .displays
        .iter()
        .chain(&to.displays)
        .map(|display| &display.id)
        .collect();
    for id in ids {
        let (was, is) = (from.display(id), to.display(id));
        if was.mode != is.mode {
            let setting = DisplaySettings::mode_setting(id);
            let set = |own: &DisplaySettings| setting.set(own, is.mode);
            match fallen_back.contains(id) {
                true => held.keep(SettingsLayer::ThisDevice, set),
                false => held.write(setting.layer(&held.this_device()), set),
            }
        }
        if was.used != is.used {
            let setting = DisplaySettings::used_setting(id);
            let used = (is.used != DisplayUse::default()).then_some(is.used);
            held.write(setting.layer(&held.this_device()), |own| {
                setting.set(own, used)
            });
        }
    }
    let arranged = arrangement(to);
    if arrangement(from) != arranged {
        let setting = DisplaySettings::arrangement_setting();
        let arranged = (arranged != Arrangement::default()).then_some(arranged);
        held.write(setting.layer(&held.this_device()), |own| {
            setting.set(own, arranged)
        });
    }
}

fn arrangement(config: &DisplayConfig) -> Arrangement {
    Arrangement {
        main: config.main.clone(),
        places: config
            .displays
            .iter()
            .filter_map(|display| {
                let position = display.position?;
                Some(ScreenPlace {
                    id: display.id.clone(),
                    x: position.x.round() as i32,
                    y: position.y.round() as i32,
                })
            })
            .collect(),
    }
}

/// Writes the theme the person chose to the layer it is kept in.
pub fn set_theme(held: &mut HeldSettings<DisplaySettings>, theme: Option<ThemeKind>) {
    let setting = DisplaySettings::theme_setting();
    held.write(setting.layer(&held.this_device()), |own| {
        setting.set(own, theme)
    });
}

/// Writes whether fingers draw on canvases on this device.
pub fn set_canvas_touch(held: &mut HeldSettings<DisplaySettings>, touch: CanvasTouch) {
    let setting = DisplaySettings::canvas_touch_setting();
    held.write(setting.layer(&held.this_device()), |own| {
        setting.set(own, Some(touch))
    });
}

#[cfg(test)]
mod tests;
