//! The window contract's conformance cases (be-lib-window-conformance) on beui-platform-web:
//! web/index.html starts a `Recorder` on the platform in its `#app` element, puts in each case's
//! steps as trusted input, and checks what came out of the contract.
#![cfg(target_arch = "wasm32")]

use be_lib_window_conformance::{CASES, Record, Recorder, Step};
use be_lib_window_system::platform::Platform;
use beui_platform_web::Web;
use wasm_bindgen::prelude::*;

thread_local! {
    static RECORD: Record = Record::default();
}

fn record() -> Record {
    RECORD.with(Record::clone)
}

/// Runs a recorder on the web platform in the element `element_id`.
#[wasm_bindgen]
pub fn start(element_id: String) {
    be_wasm_threads::initialize_page();
    let recorder = Recorder::new(record());
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(error) = Box::new(Web::new(element_id)).run(Box::new(recorder)).await {
            web_sys::console::error_1(&format!("the web platform stopped: {error}").into());
        }
    });
}

/// Whether the recorder's window exists yet.
#[wasm_bindgen]
pub fn ready() -> bool {
    record().is_ready()
}

#[wasm_bindgen]
pub fn cases() -> usize {
    CASES.len()
}

#[wasm_bindgen]
pub fn name(case: usize) -> String {
    CASES[case].name.to_owned()
}

/// The case's steps as page-test.mjs's putInput words, joined by `|`; `None` when a page
/// cannot do one of them, as no page can ask its tab to close or hears that its
/// browser stops.
#[wasm_bindgen]
pub fn steps(case: usize) -> Option<String> {
    let words = CASES[case]
        .steps
        .iter()
        .map(|step| {
            Some(match *step {
                Step::Key { code, .. } => format!("key {code}"),
                Step::Move(x, y) => format!("move {x} {y}"),
                Step::Press => "press".to_owned(),
                Step::Release => "release".to_owned(),
                Step::WheelDown => "wheel-down".to_owned(),
                Step::Resize(width, height) => format!("resize {width} {height}"),
                Step::OpenLink => "open-link".to_owned(),
                Step::TimeZone { name, .. } => format!("time-zone {name}"),
                Step::Open => "open".to_owned(),
                Step::Stop | Step::Close => return None,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(words.join("|"))
}

/// Has the recorder open the link its cases open.
#[wasm_bindgen]
pub fn open_link() {
    record().open_link();
}

/// The page was asked to open `url` in a tab.
#[wasm_bindgen]
pub fn opened(url: String) {
    record().opened(url);
}

/// `None` until as many came as the case expects; then `""` if they are what it expects, else
/// what differs.
#[wasm_bindgen]
pub fn check(case: usize) -> Option<String> {
    let checked = record().try_check(&CASES[case]);
    if checked.is_none() {
        // No event tells a page of its time zone: it hears that in its next frame.
        record().wake();
    }
    checked.map(|checked| checked.err().unwrap_or_default())
}

/// Forgets what was seen, and says it, when a case waited in vain.
#[wasm_bindgen]
pub fn forget() -> String {
    format!("{:?}", record().forget())
}
