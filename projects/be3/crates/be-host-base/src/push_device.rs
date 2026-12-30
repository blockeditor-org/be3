//! Whether this device shows notifications pushed to it (projects/be3/guides/blocks/server.md,
//! "Notifications"): the state the settings show and the switch they turn. A host that can receive
//! pushes (the web build, and Android through UnifiedPush) installs a `Handler` and keeps the
//! state; every other host leaves it `Unsupported`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use be_lib_ui_types::PushDevice;

/// Turns pushes on or off and answers with the browser's refusal as text.
pub type Handler = Rc<dyn Fn(bool, Box<dyn FnOnce(Result<(), String>)>)>;

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
    static STATE: Cell<PushDevice> = const { Cell::new(PushDevice::Unsupported) };
}

pub fn install(handler: Handler) {
    HANDLER.with(|slot| *slot.borrow_mut() = Some(handler));
}

pub fn state() -> PushDevice {
    STATE.with(Cell::get)
}

/// Keeps the state, which the host says of the device in its next frame (`HostDevice::push`).
pub fn set_state(state: PushDevice) {
    if STATE.with(|held| held.replace(state)) != state {
        crate::host::wake();
    }
}

/// Turns pushes on or off; `reply` hears whether it worked.
pub fn set(on: bool, reply: Box<dyn FnOnce(Result<(), String>)>) {
    match HANDLER.with(|slot| slot.borrow().clone()) {
        Some(handler) => handler(on, reply),
        None => reply(Err("This device cannot show notifications.".to_owned())),
    }
}
