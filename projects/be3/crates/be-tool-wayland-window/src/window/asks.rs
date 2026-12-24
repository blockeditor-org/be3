//! What the window asks of the desktop beside its picture, each on its key while it has the
//! keyboard, and what it hears of it: a pointer lock, the desktop's shortcuts, a text field, the
//! clipboard, its window's menu, and to be moved or resized by a press on it.

use std::io::{Read as _, Write as _};

use wayland_client::protocol::wl_data_device_manager::DndAction;
use wayland_client::protocol::{
    wl_data_device, wl_data_device_manager, wl_data_offer, wl_data_source, wl_pointer, wl_registry,
    wl_seat, wl_surface,
};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1, zwp_keyboard_shortcuts_inhibitor_v1,
};
use wayland_protocols::wp::pointer_constraints::zv1::client::{
    zwp_confined_pointer_v1, zwp_locked_pointer_v1, zwp_pointer_constraints_v1,
};
use wayland_protocols::wp::relative_pointer::zv1::client::{
    zwp_relative_pointer_manager_v1, zwp_relative_pointer_v1,
};
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3, zwp_text_input_v3,
};

use wayland_protocols::xdg::shell::client::xdg_toplevel;

use super::{Heard, State};

/// The evdev code of L, which locks the pointer.
const KEY_L: u32 = 38;

/// The evdev code of O, which keeps the pointer within the window.
const KEY_O: u32 = 24;

/// The evdev code of K, which inhibits the desktop's shortcuts.
const KEY_K: u32 = 37;

/// The evdev code of T, which makes the window a text field.
const KEY_T: u32 = 20;

/// The evdev code of G, which has the next press move the window, as a title bar's does.
const KEY_G: u32 = 34;

/// The evdev code of R, which has the next press resize it from its bottom right corner.
const KEY_R: u32 = 19;

/// The evdev code of U, which asks for the window's menu at `MENU_AT`.
const KEY_U: u32 = 22;

const MENU_AT: (i32, i32) = (40, 12);

/// The evdev code of F, which takes files dropped on the window.
const KEY_F: u32 = 33;

const FILES: &str = "text/uri-list";

/// The evdev code of C, which copies a text.
const KEY_C: u32 = 46;

#[derive(Default)]
pub(super) struct Asks {
    /// The serial of the key pressed last, which a copy names.
    pub(super) serial: u32,
    copies: Option<wl_data_device_manager::WlDataDeviceManager>,
    pub(super) seat: Option<wl_seat::WlSeat>,
    pub(super) pointer: Option<wl_pointer::WlPointer>,
    constraints: Option<zwp_pointer_constraints_v1::ZwpPointerConstraintsV1>,
    relative: Option<zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1>,
    shortcuts:
        Option<zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1>,
    texts: Option<zwp_text_input_manager_v3::ZwpTextInputManagerV3>,
    text: Option<zwp_text_input_v3::ZwpTextInputV3>,
    /// The key that said what the next press on the window does (G or R), and the serial of that
    /// press once it came.
    grab: Option<(u32, Option<u32>)>,
    /// What is dragged over the window.
    dragged: Option<wl_data_offer::WlDataOffer>,
    /// The keys pressed since it last asked.
    pressed: Vec<u32>,
}

impl Asks {
    /// Binds `interface` if it is one it asks through.
    pub(super) fn offered(
        &mut self,
        interface: &str,
        registry: &wl_registry::WlRegistry,
        name: u32,
        handle: &QueueHandle<State>,
    ) {
        match interface {
            "zwp_pointer_constraints_v1" => {
                self.constraints = Some(registry.bind(name, 1, handle, ()));
            }
            "zwp_relative_pointer_manager_v1" => {
                self.relative = Some(registry.bind(name, 1, handle, ()));
            }
            "zwp_keyboard_shortcuts_inhibit_manager_v1" => {
                self.shortcuts = Some(registry.bind(name, 1, handle, ()));
            }
            "zwp_text_input_manager_v3" => {
                self.texts = Some(registry.bind(name, 1, handle, ()));
            }
            "wl_data_device_manager" => {
                self.copies = Some(registry.bind(name, 3, handle, ()));
            }
            _ => {}
        }
    }

    /// Whether `key` asks for something, which `ask` then does.
    pub(super) fn pressed(&mut self, key: u32) -> bool {
        let asks = matches!(key, KEY_L | KEY_O | KEY_K | KEY_T | KEY_C | KEY_F | KEY_U);
        if matches!(key, KEY_G | KEY_R) {
            self.grab = Some((key, None));
        }
        if asks {
            self.pressed.push(key);
        }
        asks
    }

    /// Enables its field again, as a tap on it does, if it is one.
    pub(super) fn tapped(&self) {
        if let Some(text) = &self.text {
            text.enable();
            text.commit();
        }
    }

    /// The window was pressed: `ask` then has the press move or resize it, if G or R asked.
    pub(super) fn grabs(&mut self, serial: u32) {
        if let Some((_, press)) = &mut self.grab {
            *press = Some(serial);
        }
    }

    /// Asks for what the keys and the press since last did, for `surface`, of `toplevel`.
    pub(super) fn ask(
        &mut self,
        surface: &wl_surface::WlSurface,
        toplevel: &xdg_toplevel::XdgToplevel,
        handle: &QueueHandle<State>,
    ) {
        if let Some((key, serial)) = self.grab.take_if(|(_, press)| press.is_some())
            && let (Some(serial), Some(seat)) = (serial, &self.seat)
        {
            match key {
                KEY_G => toplevel._move(seat, serial),
                _ => toplevel.resize(seat, serial, xdg_toplevel::ResizeEdge::BottomRight),
            }
        }
        for key in std::mem::take(&mut self.pressed) {
            match key {
                KEY_L => {
                    if let (Some(constraints), Some(relative), Some(pointer)) =
                        (&self.constraints, &self.relative, &self.pointer)
                    {
                        relative.get_relative_pointer(pointer, handle, ());
                        constraints.lock_pointer(
                            surface,
                            pointer,
                            None,
                            zwp_pointer_constraints_v1::Lifetime::Persistent,
                            handle,
                            (),
                        );
                    }
                }
                KEY_O => {
                    if let (Some(constraints), Some(pointer)) = (&self.constraints, &self.pointer) {
                        constraints.confine_pointer(
                            surface,
                            pointer,
                            None,
                            zwp_pointer_constraints_v1::Lifetime::Persistent,
                            handle,
                            (),
                        );
                    }
                }
                KEY_K => {
                    if let (Some(shortcuts), Some(seat)) = (&self.shortcuts, &self.seat) {
                        shortcuts.inhibit_shortcuts(surface, seat, handle, ());
                    }
                }
                KEY_U => {
                    if let Some(seat) = &self.seat {
                        toplevel.show_window_menu(seat, self.serial, MENU_AT.0, MENU_AT.1);
                    }
                }
                KEY_F => {
                    if let (Some(copies), Some(seat)) = (&self.copies, &self.seat) {
                        copies.get_data_device(seat, handle, ());
                    }
                }
                KEY_C => {
                    if let (Some(copies), Some(seat)) = (&self.copies, &self.seat) {
                        let source = copies.create_data_source(handle, ());
                        source.offer("text/plain;charset=utf-8".to_owned());
                        copies
                            .get_data_device(seat, handle, ())
                            .set_selection(Some(&source), self.serial);
                    }
                }
                _ => {
                    if let (Some(texts), Some(seat)) = (&self.texts, &self.seat) {
                        self.text = Some(texts.get_text_input(seat, handle, ()));
                    }
                }
            }
        }
    }
}

impl Dispatch<zwp_locked_pointer_v1::ZwpLockedPointerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &zwp_locked_pointer_v1::ZwpLockedPointerV1,
        event: zwp_locked_pointer_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_locked_pointer_v1::Event::Locked => state.hear(Heard::Locked),
            zwp_locked_pointer_v1::Event::Unlocked => state.hear(Heard::Unlocked),
            _ => {}
        }
    }
}

impl Dispatch<zwp_confined_pointer_v1::ZwpConfinedPointerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &zwp_confined_pointer_v1::ZwpConfinedPointerV1,
        event: zwp_confined_pointer_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_confined_pointer_v1::Event::Confined => state.hear(Heard::Locked),
            zwp_confined_pointer_v1::Event::Unconfined => state.hear(Heard::Unlocked),
            _ => {}
        }
    }
}

impl Dispatch<zwp_relative_pointer_v1::ZwpRelativePointerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &zwp_relative_pointer_v1::ZwpRelativePointerV1,
        _: zwp_relative_pointer_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.hear(Heard::Moved);
    }
}

impl Dispatch<zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1,
        event: zwp_keyboard_shortcuts_inhibitor_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_keyboard_shortcuts_inhibitor_v1::Event::Active => state.hear(Heard::Inhibiting),
            zwp_keyboard_shortcuts_inhibitor_v1::Event::Inactive => state.hear(Heard::Restored),
            _ => {}
        }
    }
}

impl Dispatch<zwp_text_input_v3::ZwpTextInputV3, ()> for State {
    fn event(
        _: &mut Self,
        text: &zwp_text_input_v3::ZwpTextInputV3,
        event: zwp_text_input_v3::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_text_input_v3::Event::Enter { .. } = event {
            text.enable();
            text.commit();
        }
    }
}

impl Dispatch<wl_data_source::WlDataSource, ()> for State {
    fn event(
        state: &mut Self,
        source: &wl_data_source::WlDataSource,
        event: wl_data_source::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { fd, .. } => {
                // A reader that went away wants no text.
                let _gone = std::fs::File::from(fd).write_all(b"copied in the program");
                state.hear(Heard::Copied);
            }
            wl_data_source::Event::Cancelled => {
                source.destroy();
                state.hear(Heard::Replaced);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_data_device::WlDataDevice, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_data_device::WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        connection: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::Enter { serial, id, .. } => {
                if let Some(offer) = &id {
                    offer.accept(serial, Some(FILES.to_owned()));
                    offer.set_actions(DndAction::Copy, DndAction::Copy);
                    state.hear(Heard::Over);
                }
                state.asks.dragged = id;
            }
            wl_data_device::Event::Leave if state.asks.dragged.take().is_some() => {
                state.hear(Heard::Out);
            }
            wl_data_device::Event::Drop => {
                if let Some(offer) = state.asks.dragged.take()
                    && dropped(&offer, connection).is_ok_and(|opened| opened)
                {
                    state.hear(Heard::Dropped);
                }
            }
            _ => {}
        }
    }

    wayland_client::event_created_child!(State, wl_data_device::WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, ()),
    ]);
}

/// Whether every file `offer` dropped is where it says.
fn dropped(offer: &wl_data_offer::WlDataOffer, connection: &Connection) -> std::io::Result<bool> {
    let (mut read, write) = std::io::pipe()?;
    offer.receive(FILES.to_owned(), std::os::fd::AsFd::as_fd(&write));
    drop(write);
    connection.flush().map_err(std::io::Error::other)?;
    let mut files = String::new();
    read.read_to_string(&mut files)?;
    offer.finish();
    Ok(!files.is_empty()
        && (files.lines()).all(|file| {
            (file.strip_prefix("file://")).is_some_and(|path| std::path::Path::new(path).exists())
        }))
}

delegate_noop!(State: ignore wl_data_offer::WlDataOffer);
delegate_noop!(State: ignore wl_data_device_manager::WlDataDeviceManager);
delegate_noop!(State: ignore zwp_pointer_constraints_v1::ZwpPointerConstraintsV1);
delegate_noop!(State: ignore zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1);
delegate_noop!(State: ignore zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1);
delegate_noop!(State: ignore zwp_text_input_manager_v3::ZwpTextInputManagerV3);
