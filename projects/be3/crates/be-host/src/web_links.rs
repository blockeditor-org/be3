//! The links the page itself opens: an invitation's, a share's or a contact's at its own address,
//! whichever way it comes. Each is a bearer secret.

use std::cell::RefCell;

use wasm_bindgen::{JsValue, prelude::wasm_bindgen};

thread_local! {
    static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Those opened since the root's shell last took them, for the root (`host.opened-links`).
pub fn take() -> Vec<String> {
    OPENED.take()
}

/// Opens `link` in this page if it is such a link, in its next frame.
pub fn open(link: &str) -> bool {
    let link = ours(link).ok().flatten();
    let opens = link.is_some();
    if let Some(link) = link {
        OPENED.with_borrow_mut(|opened| opened.push(link));
        be_host_base::host::wake();
    }
    opens
}

/// `open`, of the page's address or as the system asks the installed app to (host.js).
#[wasm_bindgen]
pub fn link_opened(link: &str) -> bool {
    // A page entry the host can call before beui_start: the page never waits.
    be_wasm_threads::initialize_page();
    open(link)
}

/// `link` without the page's query, if it is such a link.
fn ours(link: &str) -> Result<Option<String>, JsValue> {
    let here = web_sys::window()
        .ok_or("no browser window is available")?
        .location();
    let link = web_sys::Url::new(link)?;
    let hash = link.hash();
    let ours = link.origin() == here.origin()?
        && link.pathname() == here.pathname()?
        && ["#invite/", "#share/", "#contact/"]
            .iter()
            .any(|kind| hash.starts_with(kind));
    Ok(ours.then(|| {
        link.set_search("");
        link.href()
    }))
}
