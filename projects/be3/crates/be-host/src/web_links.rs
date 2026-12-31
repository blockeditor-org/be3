//! The links the page itself opens: an invitation's, a share's or a contact's, whichever way it
//! comes. Links name the server they are for, which on a deployed page is at another address than
//! the page. Each is a bearer secret.

use std::cell::{Cell, RefCell};

use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::JsFuture;

thread_local! {
    static OPENED: RefCell<Vec<web_sys::Url>> = const { RefCell::new(Vec::new()) };
    /// Whether the page knows its build's server (`read_build`), or that it can't.
    static BUILD_READ: Cell<bool> = const { Cell::new(false) };
}

/// Reads what the build says of itself, its server among it, which the links wait for.
pub fn read_build() {
    wasm_bindgen_futures::spawn_local(async {
        let read = async {
            let window = web_sys::window().ok_or("no browser window is available")?;
            let answer = JsFuture::from(window.fetch_with_str(be_lib_build_id::FILE)).await?;
            let answer: web_sys::Response = answer.unchecked_into();
            let text = JsFuture::from(answer.text()?).await?;
            be_lib_build_id::install_metadata(&text.as_string().unwrap_or_default())
                .map_err(|why| JsValue::from_str(&why))
        };
        if let Err(why) = read.await {
            web_sys::console::warn_2(&"be-host: the page's build could not be read".into(), &why);
        }
        BUILD_READ.set(true);
        be_host_base::host::wake();
    });
}

/// The links opened since the root's shell last took them, for the root (`host.opened-links`):
/// each as its server's.
pub fn take() -> Vec<String> {
    if !BUILD_READ.get() {
        return Vec::new();
    }
    let opened = OPENED.take();
    opened.iter().map(as_the_servers).collect()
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

/// The address of the server the build names, if it does and the page has read it.
fn server() -> Option<&'static str> {
    let build = be_lib_build_id::metadata().ok()?;
    let server = build.default_server.as_ref()?;
    Some(server.api_url.trim_end_matches('/'))
}

/// What of `link` is before its query and its fragment.
fn place(link: &web_sys::Url) -> String {
    format!("{}{}", link.origin(), link.pathname())
}

/// `link`, if it is such a link at the page's address or its server's.
fn ours(link: &str) -> Result<Option<web_sys::Url>, JsValue> {
    let here = web_sys::window()
        .ok_or("no browser window is available")?
        .location();
    let link = web_sys::Url::new(link)?;
    let hash = link.hash();
    let kinds = ["#invite/", "#share/", "#contact/"];
    let place = place(&link);
    let ours = kinds.iter().any(|kind| hash.starts_with(kind))
        && (place == format!("{}{}", here.origin()?, here.pathname()?)
            || server().is_some_and(|server| place.trim_end_matches('/') == server));
    Ok(ours.then_some(link))
}

/// `link` at the address of the build's server, or without the page's query where it names none.
fn as_the_servers(link: &web_sys::Url) -> String {
    match server() {
        Some(server) => format!("{server}/{}", link.hash()),
        None => format!("{}{}", place(link), link.hash()),
    }
}
