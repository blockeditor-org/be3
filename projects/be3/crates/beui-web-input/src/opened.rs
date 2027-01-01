//! What the page is opened with: the address it is on, as it starts and as it changes, and what the
//! system asks the installed app to open. Both web cores hear it through the contract's inbox.

use std::cell::{Cell, RefCell};

use be_lib_ui_types::window::WindowId;
use be_lib_window_system::opened::{Opened, OpenedWith, send};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    type LaunchQueue;
    type LaunchParams;

    /// Chromium alone has one (`launch_handler` in the page's manifest).
    #[wasm_bindgen(js_name = launchQueue, thread_local_v2)]
    static LAUNCH_QUEUE: Option<LaunchQueue>;

    #[wasm_bindgen(method, js_name = setConsumer)]
    fn set_consumer(this: &LaunchQueue, consumer: &Closure<dyn FnMut(LaunchParams)>);

    #[wasm_bindgen(method, getter, js_name = targetURL)]
    fn target_url(this: &LaunchParams) -> Option<String>;
}

thread_local! {
    static WATCHED: Cell<bool> = const { Cell::new(false) };
    /// The address read as the page started, while the launch that opened the page may still come.
    static FIRST: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// How long the launch that opened the page may come after the page asks for launches: the browser
/// has it ready by then. A later one is the person opening a link again.
const FIRST_LAUNCH_WITHIN: i32 = 1000;

/// Sends the links the page is opened with from now on, and its own address if it has a fragment: a
/// page of none was opened at no more than itself.
pub fn watch() {
    if WATCHED.replace(true) {
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    FIRST.set(open_address());
    let changed = Closure::<dyn FnMut()>::new(|| {
        open_address();
    });
    let _ = window.add_event_listener_with_callback("hashchange", changed.as_ref().unchecked_ref());
    changed.forget();
    let launched = Closure::<dyn FnMut(LaunchParams)>::new(|launch: LaunchParams| {
        let link = launch.target_url().filter(|link| !link.is_empty());
        if let Some(link) = link
            && FIRST.take().as_ref() != Some(&link)
        {
            open(link);
        }
    });
    LAUNCH_QUEUE.with(|launches| {
        if let Some(launches) = launches {
            launches.set_consumer(&launched);
        }
    });
    launched.forget();
    let over = Closure::once_into_js(|| FIRST.set(None));
    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
        over.unchecked_ref(),
        FIRST_LAUNCH_WITHIN,
    );
}

fn open_address() -> Option<String> {
    let location = web_sys::window()?.location();
    location.hash().ok().filter(|hash| !hash.is_empty())?;
    let link = location.href().ok()?;
    open(link.clone());
    Some(link)
}

fn open(link: String) {
    send(Opened {
        window: Some(WindowId::MAIN),
        with: vec![OpenedWith::Link(link)],
    });
}
