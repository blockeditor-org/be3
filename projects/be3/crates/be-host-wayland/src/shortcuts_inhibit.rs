use smithay::delegate_keyboard_shortcuts_inhibit;
use smithay::reexports::wayland_server::{DisplayHandle, Resource};
use smithay::wayland::keyboard_shortcuts_inhibit::{
    KeyboardShortcutsInhibitHandler, KeyboardShortcutsInhibitState, KeyboardShortcutsInhibitor,
};

use crate::state::{State, WindowId};

pub(crate) struct Shortcuts {
    state: KeyboardShortcutsInhibitState,
    inhibitors: Vec<KeyboardShortcutsInhibitor>,
}

impl Shortcuts {
    pub(crate) fn new(handle: &DisplayHandle) -> Self {
        Self {
            state: KeyboardShortcutsInhibitState::new::<State>(handle),
            inhibitors: Vec::new(),
        }
    }
}

impl State {
    fn inhibitor_window(&self, inhibitor: &KeyboardShortcutsInhibitor) -> Option<WindowId> {
        let surface = inhibitor.wl_surface();
        if !surface.is_alive() {
            return None;
        }
        self.window_of_surface(surface)
    }

    pub fn inhibits_shortcuts(&self, id: WindowId) -> bool {
        self.taken_back != Some(id)
            && (self.shortcuts.inhibitors.iter())
                .any(|inhibitor| self.inhibitor_window(inhibitor) == Some(id))
    }

    pub(crate) fn settle_inhibitors(&mut self) {
        let focused = self.keyboard_window();
        for inhibitor in self.shortcuts.inhibitors.clone() {
            let window = self.inhibitor_window(&inhibitor);
            let active = window.is_some() && window == focused && window != self.taken_back;
            match (active, inhibitor.is_active()) {
                (true, false) => inhibitor.activate(),
                (false, true) => inhibitor.inactivate(),
                _ => {}
            }
        }
    }
}

impl KeyboardShortcutsInhibitHandler for State {
    fn keyboard_shortcuts_inhibit_state(&mut self) -> &mut KeyboardShortcutsInhibitState {
        &mut self.shortcuts.state
    }

    fn new_inhibitor(&mut self, inhibitor: KeyboardShortcutsInhibitor) {
        if let Some(id) = self.inhibitor_window(&inhibitor) {
            self.changed(id);
        }
        self.shortcuts.inhibitors.push(inhibitor);
        self.settle_inhibitors();
    }

    fn inhibitor_destroyed(&mut self, inhibitor: KeyboardShortcutsInhibitor) {
        if let Some(id) = self.inhibitor_window(&inhibitor) {
            self.changed(id);
        }
        self.shortcuts.inhibitors.retain(|held| *held != inhibitor);
    }
}

delegate_keyboard_shortcuts_inhibit!(State);
