//! The links the page itself opens: an invitation's, a share's or a contact's, whichever way it
//! comes. Links name the server they are for, which on a deployed page is at another address than
//! the page. Each is a bearer secret.

use std::cell::RefCell;

use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::JsFuture;
use web_sys::js_sys;

thread_local! {
    static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Reading the page's build, from the first link or the start on.
    static BUILD: RefCell<Option<js_sys::Promise>> = const { RefCell::new(None) };
}

/// Reads what the build says of itself, its server among it, which a link needs.
pub fn read_build() -> js_sys::Promise {
    let begin = || {
        wasm_bindgen_futures::future_to_promise(async {
            let window = web_sys::window().ok_or("no browser window is available")?;
            let answer = JsFuture::from(window.fetch_with_str(be_lib_build_id::FILE)).await?;
            let answer: web_sys::Response = answer.unchecked_into();
            let text = JsFuture::from(answer.text()?).await?;
            be_lib_build_id::install_metadata(&text.as_string().unwrap_or_default())
                .map_err(|why| JsValue::from_str(&why))?;
            Ok(JsValue::UNDEFINED)
        })
    };
    BUILD.with_borrow_mut(|build| build.get_or_insert_with(begin).clone())
}

/// The links opened since the root's shell last took them, for the root (`host.opened-links`):
/// each as its server's.
pub fn take() -> Vec<String> {
    OPENED.take()
}

/// What became of a link the page was asked to open.
#[derive(Clone, Copy, PartialEq)]
pub enum Opened {
    /// It opens in the page's next frame.
    Opens,
    /// It is the page's, which doesn't know its server: the person is told to reload.
    Refused,
    /// It is none of the page's.
    Elsewhere,
}

/// Opens `link` in this page if it is such a link.
pub fn open(link: &str) -> Opened {
    let Some(link) = ours(link).ok().flatten() else {
        return Opened::Elsewhere;
    };
    if be_lib_build_id::metadata().is_err() {
        be_host_base::notices::refuse("Reload to open the link.".to_owned());
        return Opened::Refused;
    }
    OPENED.with_borrow_mut(|opened| opened.push(as_the_servers(&link)));
    be_host_base::host::wake();
    Opened::Opens
}

/// `open`, once the build is read, of the page's address or as the system asks the installed app to
/// (host.js): whether it opens.
#[wasm_bindgen]
pub async fn link_opened(link: String) -> bool {
    // A page entry the host can call before beui_start: the page never waits.
    be_wasm_threads::initialize_page();
    if let Err(why) = JsFuture::from(read_build()).await {
        web_sys::console::warn_2(&"be-host: the page's build could not be read".into(), &why);
    }
    open(&link) == Opened::Opens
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
