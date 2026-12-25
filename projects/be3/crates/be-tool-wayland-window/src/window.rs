use std::io::Write as _;

use asks::Asks;
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool,
    wl_surface,
};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1, zwp_idle_inhibitor_v1,
};
use wayland_protocols::xdg::shell::client::{
    xdg_popup, xdg_positioner, xdg_surface, xdg_toplevel, xdg_wm_base,
};

mod asks;

/// The size it takes when the compositor lets it choose.
const CHOSEN: (i32, i32) = (320, 240);

/// The evdev code of I, which has it hold the session awake, as a video does, and let go of it
/// again.
const KEY_I: u32 = 23;

/// The evdev code of H, at which it stops answering for good, as a program that hangs.
const KEY_H: u32 = 35;

/// The evdev code of M, which asks it to be minimized.
const KEY_M: u32 = 50;

/// The evdev code of P, which opens a popup.
const KEY_P: u32 = 25;

/// The evdev codes of the left Alt and the left Super.
const KEY_LEFTALT: u32 = 56;
const KEY_LEFTMETA: u32 = 125;

/// Its popups' size. The first opens 10 pixels above its own bottom edge, 20 in from its left,
/// and each other as far right of the last: most of them reaches past the window.
const POPUP: (i32, i32) = (120, 80);

/// Its popups' color: a yellow.
const POPUP_COLOR: [u8; 4] = [0x30, 0xd0, 0xe0, 0xff];

/// Its app id, which names it in the desktop's windows bar.
const APP_ID: &str = "be-tool-wayland-window";

/// Its color, as `wl_shm`'s little-endian XRGB8888: a mid blue.
const COLOR: [u8; 4] = [0xd0, 0x80, 0x30, 0xff];

/// Its color once a pointer pressed it: a green.
const PRESSED_COLOR: [u8; 4] = [0x40, 0xb0, 0x40, 0xff];

/// Its color once a key was pressed while it had the keyboard: a red.
const TYPED_COLOR: [u8; 4] = [0x30, 0x40, 0xd0, 0xff];

/// Its color once it lost the keyboard it typed with: a grey.
const LEFT_COLOR: [u8; 4] = [0x80, 0x80, 0x80, 0xff];

/// What reached it last, which it shows in its color and says in its app id, so a test sees the
/// window hear its input under the root, which names windows by their app ids.
#[derive(Clone, Copy, Default, PartialEq)]
enum Heard {
    #[default]
    Nothing,
    Pressed,
    Typed,
    /// The keyboard left it after it was typed into.
    Left,
    /// A pointer pressed a popup of its.
    Popped,
    /// Alt or Super was pressed and let go alone, which shows a program's menu bar or launcher.
    Tapped,
    /// What it asked for (`asks`) was given, and taken back.
    Locked,
    Unlocked,
    /// The pointer it locked moved.
    Moved,
    Inhibiting,
    Restored,
    /// The text it copied was read, and then replaced by another.
    Copied,
    Replaced,
    /// Something was dragged over it, off it again, and dropped on it: files, each there.
    Over,
    Out,
    Dropped,
}

impl Heard {
    fn color(self) -> [u8; 4] {
        match self {
            Self::Nothing => COLOR,
            Self::Pressed => PRESSED_COLOR,
            Self::Typed => TYPED_COLOR,
            Self::Left => LEFT_COLOR,
            Self::Popped => PRESSED_COLOR,
            _ => TYPED_COLOR,
        }
    }

    fn app_id(self) -> String {
        match self {
            Self::Nothing => APP_ID.to_owned(),
            Self::Pressed => format!("{APP_ID}.pressed"),
            Self::Typed => format!("{APP_ID}.typed"),
            Self::Left => format!("{APP_ID}.left"),
            Self::Popped => format!("{APP_ID}.popped"),
            Self::Tapped => format!("{APP_ID}.tapped"),
            Self::Locked => format!("{APP_ID}.locked"),
            Self::Unlocked => format!("{APP_ID}.unlocked"),
            Self::Moved => format!("{APP_ID}.moved"),
            Self::Inhibiting => format!("{APP_ID}.inhibiting"),
            Self::Restored => format!("{APP_ID}.restored"),
            Self::Copied => format!("{APP_ID}.copied"),
            Self::Replaced => format!("{APP_ID}.replaced"),
            Self::Over => format!("{APP_ID}.over"),
            Self::Out => format!("{APP_ID}.out"),
            Self::Dropped => format!("{APP_ID}.dropped"),
        }
    }
}

#[derive(Default)]
struct State {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    idle: Option<zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1>,
    /// What holds the session awake, from one I to the next.
    inhibitor: Option<zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1>,
    /// Whether I asked for that to change.
    inhibits: bool,
    /// The size the last configure asked for, until it is acknowledged and drawn.
    asked: Option<(i32, i32)>,
    /// The serial of the configure to acknowledge.
    serial: Option<u32>,
    /// The size it drew last.
    size: Option<(i32, i32)>,
    heard: Heard,
    /// What it heard since it last drew.
    changed: bool,
    /// Whether M asked it to be minimized since it last asked.
    minimize: bool,
    /// Whether P asked for a popup.
    popup_asked: bool,
    /// Its popups, each with its xdg_surface and its surface, until a press on one closes it.
    popups: Vec<(
        xdg_popup::XdgPopup,
        xdg_surface::XdgSurface,
        wl_surface::WlSurface,
    )>,
    /// The popups' configures to acknowledge.
    popup_configures: Vec<(xdg_surface::XdgSurface, u32)>,
    /// The surface the pointer is over.
    pointer_on: Option<wl_surface::WlSurface>,
    asks: Asks,
    /// Alt or Super is held and nothing came since it was pressed.
    modifier_alone: bool,
    closed: bool,
}

impl State {
    fn hear(&mut self, heard: Heard) {
        self.heard = heard;
        self.changed = true;
    }
}

/// Opens the window and serves it until it is closed.
pub(super) fn run(title: &str) -> Result<(), String> {
    let connection = Connection::connect_to_env()
        .map_err(|error| format!("it found no Wayland compositor: {error}"))?;
    let mut queue = connection.new_event_queue();
    let handle = queue.handle();
    connection.display().get_registry(&handle, ());
    let mut state = State::default();
    queue
        .roundtrip(&mut state)
        .map_err(|error| format!("the compositor did not answer: {error}"))?;
    let (Some(compositor), Some(shm), Some(wm_base)) = (
        state.compositor.clone(),
        state.shm.clone(),
        state.wm_base.clone(),
    ) else {
        return Err("the compositor offers no wl_compositor, wl_shm or xdg_wm_base".to_owned());
    };
    let surface = compositor.create_surface(&handle, ());
    let xdg = wm_base.get_xdg_surface(&surface, &handle, ());
    let toplevel = xdg.get_toplevel(&handle, ());
    toplevel.set_title(title.to_owned());
    toplevel.set_app_id(APP_ID.to_owned());
    surface.commit();
    while !state.closed {
        queue
            .blocking_dispatch(&mut state)
            .map_err(|error| format!("the connection ended: {error}"))?;
        if let Some(serial) = state.serial.take() {
            xdg.ack_configure(serial);
            let (width, height) = match state.asked.take() {
                Some((width, height)) if width > 0 && height > 0 => (width, height),
                _ => state.size.unwrap_or(CHOSEN),
            };
            state.size = Some((width, height));
            draw(
                &surface,
                &shm,
                &handle,
                (width, height),
                state.heard.color(),
            )?;
        }
        if std::mem::take(&mut state.minimize) {
            toplevel.set_minimized();
        }
        if std::mem::take(&mut state.inhibits)
            && let Some(manager) = &state.idle
        {
            match state.inhibitor.take() {
                Some(inhibitor) => inhibitor.destroy(),
                None => {
                    state.inhibitor = Some(manager.create_inhibitor(&surface, &handle, ()));
                }
            }
        }
        state.asks.ask(&surface, &toplevel, &handle);
        if std::mem::take(&mut state.popup_asked)
            && let Some((_, height)) = state.size
        {
            let popup = compositor.create_surface(&handle, ());
            let popup_xdg = wm_base.get_xdg_surface(&popup, &handle, Popup);
            let positioner = wm_base.create_positioner(&handle, ());
            positioner.set_size(POPUP.0, POPUP.1);
            let beside = i32::try_from(state.popups.len()).unwrap_or(0) * (POPUP.0 + 20);
            positioner.set_anchor_rect(20 + beside, height - 10, 1, 1);
            positioner.set_anchor(xdg_positioner::Anchor::TopLeft);
            positioner.set_gravity(xdg_positioner::Gravity::BottomRight);
            let role = popup_xdg.get_popup(Some(&xdg), &positioner, &handle, ());
            positioner.destroy();
            popup.commit();
            state.popups.push((role, popup_xdg, popup));
        }
        for (popup_xdg, serial) in std::mem::take(&mut state.popup_configures) {
            if let Some((_, _, popup)) = state.popups.iter().find(|(_, xdg, _)| *xdg == popup_xdg) {
                popup_xdg.ack_configure(serial);
                draw(popup, &shm, &handle, POPUP, POPUP_COLOR)?;
            }
        }
        // What it heard says itself in its app id, and in its color unless the configure it
        // took in with it drew that already.
        if std::mem::take(&mut state.changed)
            && let Some(size) = state.size
        {
            toplevel.set_app_id(state.heard.app_id());
            draw(&surface, &shm, &handle, size, state.heard.color())?;
        }
    }
    Ok(())
}

/// Attaches a buffer `size` big filled with `color` and commits it.
fn draw(
    surface: &wl_surface::WlSurface,
    shm: &wl_shm::WlShm,
    handle: &QueueHandle<State>,
    (width, height): (i32, i32),
    color: [u8; 4],
) -> Result<(), String> {
    let stride = width * 4;
    let length = stride * height;
    let fd = rustix::fs::memfd_create("buffer", rustix::fs::MemfdFlags::CLOEXEC)
        .map_err(|error| format!("no memfd for its buffer: {error}"))?;
    let mut file = std::fs::File::from(fd);
    let pixels: Vec<u8> = color.repeat((width * height) as usize);
    file.write_all(&pixels)
        .map_err(|error| format!("its buffer was not written: {error}"))?;
    let pool = shm.create_pool(std::os::fd::AsFd::as_fd(&file), length, handle, ());
    let buffer = pool.create_buffer(
        0,
        width,
        height,
        stride,
        wl_shm::Format::Xrgb8888,
        handle,
        (),
    );
    pool.destroy();
    surface.attach(Some(&buffer), 0, 0);
    surface.damage_buffer(0, 0, width, height);
    surface.commit();
    Ok(())
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        let wl_registry::Event::Global {
            name, interface, ..
        } = event
        else {
            return;
        };
        match interface.as_str() {
            "wl_compositor" => state.compositor = Some(registry.bind(name, 4, handle, ())),
            "wl_shm" => state.shm = Some(registry.bind(name, 1, handle, ())),
            "xdg_wm_base" => state.wm_base = Some(registry.bind(name, 1, handle, ())),
            "zwp_idle_inhibit_manager_v1" => {
                state.idle = Some(registry.bind(name, 1, handle, ()));
            }
            "wl_seat" => {
                registry.bind::<wl_seat::WlSeat, _, _>(name, 1, handle, ());
            }
            other => state.asks.offered(other, registry, name, handle),
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        wm_base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for State {
    fn event(
        state: &mut Self,
        _: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            state.serial = Some(serial);
        }
    }
}

/// Marks a popup's xdg_surface, whose configures are the popup's.
struct Popup;

impl Dispatch<xdg_surface::XdgSurface, Popup> for State {
    fn event(
        state: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &Popup,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            state.popup_configures.push((surface.clone(), serial));
        }
    }
}

delegate_noop!(State: ignore xdg_popup::XdgPopup);
delegate_noop!(State: ignore xdg_positioner::XdgPositioner);

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for State {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => {
                state.asked = Some((width, height));
            }
            xdg_toplevel::Event::Close => state.closed = true,
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            if capabilities.contains(wl_seat::Capability::Pointer) {
                state.asks.pointer = Some(seat.get_pointer(handle, ()));
            }
            if capabilities.contains(wl_seat::Capability::Keyboard) {
                seat.get_keyboard(handle, ());
            }
            state.asks.seat = Some(seat.clone());
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter { surface, .. } => state.pointer_on = Some(surface),
            wl_pointer::Event::Leave { .. } => state.pointer_on = None,
            wl_pointer::Event::Button {
                serial,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } => {
                state.asks.grabs(serial);
                state.asks.tapped();
                let on = state.pointer_on.as_ref();
                let popup = (state.popups.iter()).position(|(_, _, popup)| on == Some(popup));
                state.heard = match popup {
                    Some(at) => {
                        let (role, xdg, popup) = state.popups.remove(at);
                        role.destroy();
                        xdg.destroy();
                        popup.destroy();
                        Heard::Popped
                    }
                    None => Heard::Pressed,
                };
                state.changed = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key { serial, .. } = event {
            state.asks.serial = serial;
        }
        if let wl_keyboard::Event::Key {
            key: KEY_LEFTALT | KEY_LEFTMETA,
            state: WEnum::Value(pressed),
            ..
        } = event
        {
            let pressed = pressed == wl_keyboard::KeyState::Pressed;
            if !pressed && state.modifier_alone {
                state.hear(Heard::Tapped);
            }
            state.modifier_alone = pressed;
            return;
        }
        if !matches!(event, wl_keyboard::Event::Modifiers { .. }) {
            state.modifier_alone = false;
        }
        // The keymap's file closes as the event drops: it types nothing, so it needs none.
        match event {
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } if state.asks.pressed(key) => {}
            // M asks to be minimized, which hides it while it has the keyboard.
            wl_keyboard::Event::Key {
                key: KEY_M,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => state.minimize = true,
            wl_keyboard::Event::Key {
                key: KEY_H,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => loop {
                std::thread::park();
            },
            // P opens a popup, reaching past its bottom edge.
            wl_keyboard::Event::Key {
                key: KEY_P,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => state.popup_asked = true,
            // I holds the session awake, or lets go of it, and says it was typed as any key does.
            wl_keyboard::Event::Key {
                key: KEY_I,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => {
                state.inhibits = true;
                state.heard = Heard::Typed;
                state.changed = true;
            }
            wl_keyboard::Event::Key {
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => {
                state.heard = Heard::Typed;
                state.changed = true;
            }
            wl_keyboard::Event::Leave { .. } if state.heard == Heard::Typed => {
                state.heard = Heard::Left;
                state.changed = true;
            }
            _ => {}
        }
    }
}

delegate_noop!(State: ignore zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1);
delegate_noop!(State: ignore zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1);
delegate_noop!(State: ignore wl_compositor::WlCompositor);
delegate_noop!(State: ignore wl_surface::WlSurface);
delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wl_shm_pool::WlShmPool);
impl Dispatch<wl_buffer::WlBuffer, ()> for State {
    fn event(
        _: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Each configure draws a buffer of its own: one the compositor let go of is done with.
        if let wl_buffer::Event::Release = event {
            buffer.destroy();
        }
    }
}
