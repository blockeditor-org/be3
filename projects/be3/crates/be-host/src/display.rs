use std::cell::RefCell;
use std::time::Duration;

use be_host_base::host_state::{HostStateStore, Kept};
use be_lib_ui_types::{DisplayConfig, DisplayMode};
use be_wasm_host_types::DisplayChange;

mod guard;

use guard::Guard;
pub(crate) use guard::{Prompt, Screen};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::apply;
#[cfg(target_os = "linux")]
pub(crate) use linux::{epaper, run_epaper, run_screen_input, start, stop, zoom};

#[cfg(not(target_os = "linux"))]
pub(crate) fn start(_setup: &be_lib_window_system::app::Setup) {}

#[cfg(not(target_os = "linux"))]
pub(crate) fn epaper() -> bool {
    false
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn stop() {}

/// No other platform sets up its displays.
#[cfg(not(target_os = "linux"))]
fn apply(_config: &DisplayConfig) -> bool {
    false
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn zoom(_zoom: f32) -> bool {
    false
}

thread_local! {
    static GUARD: RefCell<Guard> = RefCell::new(Guard::default());
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn set_screens(screens: Vec<Screen>) {
    GUARD.with(|guard| guard.borrow_mut().set_screens(screens));
}

pub(crate) fn prompt(now: Duration) -> Prompt {
    GUARD.with(|guard| guard.borrow_mut().prompt(now))
}

/// Sets the displays up as this device last kept.
pub(crate) fn boot(store: &HostStateStore) {
    let tried = match store.tried_display_modes() {
        Ok(Some(text)) => serde_json::from_str::<Vec<(String, DisplayMode)>>(&text)
            .map(|tried| tried.into_iter().collect())
            .unwrap_or_default(),
        Ok(None) => Default::default(),
        Err(error) => {
            eprintln!("be-host: the display modes tried here were not read: {error}");
            Default::default()
        }
    };
    GUARD.with(|guard| guard.borrow_mut().remember(tried));
    let config = store
        .kept(Kept::Displays)
        .map(|kept| be_wasm_schema::decode::<DisplayConfig>(&kept))
        .transpose()
        .unwrap_or_else(|error| {
            eprintln!("be-host: the displays' setup kept here could not be read: {error}");
            None
        })
        .unwrap_or_default();
    GUARD.with(|guard| guard.borrow_mut().boot(config.clone()));
    apply(&config);
}

/// Sets the displays up as `config` says, and keeps it on the device once nothing in
/// it waits for the person to keep. Answers whether the platform sets up displays.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn configure(store: &HostStateStore, config: DisplayConfig) -> bool {
    if !apply(&config) {
        return false;
    }
    if GUARD.with(|guard| guard.borrow_mut().take(config.clone())) {
        save(store, &config);
    }
    true
}

/// Keeps what the displays show, answering what of their setup that changed.
pub(crate) fn keep(store: &HostStateStore) -> Option<DisplayChange> {
    settle(store, Guard::keep)
}

/// Puts the displays back as they were before what waits to be kept, as the person asked,
/// answering what of their setup that changed.
pub(crate) fn revert(store: &HostStateStore) -> Option<DisplayChange> {
    settle(store, Guard::revert)
}

/// Puts them back so since nobody answered, which changes them on this device alone.
pub(crate) fn expire(store: &HostStateStore) -> Option<DisplayChange> {
    settle(store, Guard::expire)
}

fn settle(
    store: &HostStateStore,
    answer: impl FnOnce(&mut Guard) -> Option<DisplayChange>,
) -> Option<DisplayChange> {
    let (change, applied, tried) = GUARD.with(|guard| {
        let mut guard = guard.borrow_mut();
        let change = answer(&mut guard);
        (change, guard.applied().clone(), guard.tried().clone())
    });
    apply(&applied);
    save(store, &applied);
    let tried: Vec<(String, DisplayMode)> = tried.into_iter().collect();
    match serde_json::to_string(&tried) {
        Ok(text) => {
            if let Err(error) = store.set_tried_display_modes(&text) {
                eprintln!("be-host: the display modes tried here were not saved: {error}");
            }
        }
        Err(error) => eprintln!("be-host: the display modes tried here were not saved: {error}"),
    }
    change
}

fn save(store: &HostStateStore, config: &DisplayConfig) {
    let kept = be_wasm_schema::encode(config).expect("a configuration always encodes");
    if let Err(error) = store.keep(Kept::Displays, kept) {
        eprintln!("be-host: the displays' setup was not kept on this device: {error}");
    }
}
