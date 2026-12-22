use std::cell::{Cell, RefCell};

use be_host_desktop::desktop_host::{DesktopHost, Host};
use be_host_wayland::NamedLayout;
use be_lib_ui_types::{InputConfig, KeyboardConfig};
use be_sdk_api::{KeyboardLayout, KeyboardLayouts, KeyboardLayoutsWatch};
use beui_platform_drm::InputControl;

thread_local! {
    static CONTROL: RefCell<Option<InputControl>> = const { RefCell::new(None) };
    static KEYBOARD_REACHED: Cell<bool> = const { Cell::new(false) };
    static LAYOUTS: RefCell<Layouts> = RefCell::default();
}

#[derive(Default)]
struct Layouts {
    named: Vec<NamedLayout>,
    active: u32,
    keymap: Option<KeyboardConfig>,
}

pub(crate) fn start(setup: &be_lib_window_system::app::Setup) {
    let control = setup.get::<InputControl>().cloned();
    if let Some(control) = &control {
        control.on_devices(|devices| {
            be_host_base::watches::publish::<be_sdk_api::InputDevicesWatch>(&devices.to_vec());
        });
    }
    let reach = be_sdk_api::InputReach {
        keyboard: control.is_some() || Host::running(),
        middle_click_paste: Host::running(),
    };
    KEYBOARD_REACHED.set(reach.keyboard);
    if reach.keyboard || reach.middle_click_paste {
        be_host_base::watches::publish::<be_sdk_api::InputReachWatch>(&reach);
    }
    be_host_desktop::remap::start(control.clone());
    CONTROL.with(|slot| *slot.borrow_mut() = control);
}

/// Reads the platform's input devices as `config` says, if any of them is the host's to set.
pub(super) fn apply(config: InputConfig) -> bool {
    if !KEYBOARD_REACHED.get() {
        return false;
    }
    let keyboard = config.keyboard.clone();
    let tried = LAYOUTS.with_borrow(|layouts| {
        layouts
            .keymap
            .as_ref()
            .is_none_or(|tried| !tried.same_keymap(&keyboard))
    });
    let named = tried.then(|| be_host_wayland::named_layouts(&keyboard));
    let active = LAYOUTS.with_borrow_mut(|layouts| {
        match named {
            Some(Some(named)) => {
                if layouts.active as usize >= named.len() {
                    layouts.active = 0;
                }
                layouts.named = named;
            }
            Some(None) => {
                let drm_reports = CONTROL.with_borrow(Option::is_some);
                if !drm_reports {
                    be_host_base::notices::report(unusable(&keyboard));
                }
            }
            None => {}
        }
        layouts.keymap = Some(keyboard.clone());
        layouts.active
    });
    be_host_desktop::desktop_host::configure(|desktop| {
        desktop.primary_selection = config.middle_click_paste;
    });
    be_host_desktop::remap::apply(config.remap.clone());
    CONTROL.with(|control| {
        if let Some(control) = control.borrow().as_ref() {
            control.set(config);
            control.set_layout(active);
        }
    });
    be_host_desktop::desktop_host::set_keyboard(&keyboard);
    be_host_desktop::desktop_host::set_layout(active);
    publish_layouts();
    true
}

pub(crate) fn run_layout_requests() {
    for index in be_host_base::watches::take_calls(be_sdk_api::requested::switch_layout) {
        switch_layout(index);
    }
}

fn switch_layout(index: u32) {
    let switched = LAYOUTS.with_borrow_mut(|layouts| {
        let switched = (index as usize) < layouts.named.len() && index != layouts.active;
        if switched {
            layouts.active = index;
        }
        switched
    });
    if !switched {
        return;
    }
    CONTROL.with(|control| {
        if let Some(control) = control.borrow().as_ref() {
            control.set_layout(index);
        }
    });
    be_host_desktop::desktop_host::set_layout(index);
    publish_layouts();
}

fn publish_layouts() {
    if !KEYBOARD_REACHED.get() {
        return;
    }
    let value = LAYOUTS.with_borrow(|layouts| KeyboardLayouts {
        layouts: layouts
            .named
            .iter()
            .map(|named| KeyboardLayout {
                name: named.name.clone(),
                label: named.label.clone(),
            })
            .collect(),
        active: layouts.active,
    });
    be_host_base::watches::publish::<KeyboardLayoutsWatch>(&value);
}

fn unusable(keyboard: &KeyboardConfig) -> String {
    format!(
        "The keyboard layout {:?} ({:?}, {:?}) could not be compiled, so the last one stays.",
        keyboard.layout, keyboard.variant, keyboard.options
    )
}
