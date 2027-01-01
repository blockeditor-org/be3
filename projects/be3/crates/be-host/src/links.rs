//! The links the host opens itself: an invitation's, a share's or a contact's, whichever way it
//! comes. Each is a bearer secret.

use std::cell::RefCell;

#[cfg(target_arch = "wasm32")]
pub(crate) use page::{Opened, open, read_build};

const KINDS: [&str; 3] = ["#invite/", "#share/", "#contact/"];

thread_local! {
    static OPENED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The links opened since the root's shell last took them, for the root (`host.opened-links`).
pub(crate) fn take() -> Vec<String> {
    OPENED.take()
}

/// The host was opened with `link`.
pub(crate) fn opened(link: &str) {
    #[cfg(target_arch = "wasm32")]
    page::opened(link.to_owned());
    #[cfg(not(target_arch = "wasm32"))]
    match KINDS.iter().any(|kind| link.contains(kind)) {
        true => OPENED.with_borrow_mut(|opened| opened.push(link.to_owned())),
        false => be_host_base::notices::refuse(
            "That is not an invite, share or contact link.".to_owned(),
        ),
    }
}

/// Links name the server they are for, which on a deployed page is at another address than the page.
#[cfg(target_arch = "wasm32")]
mod page {
    use std::cell::RefCell;

    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::js_sys;

    thread_local! {
        /// Reading the page's build, from the first link or the start on.
        static BUILD: RefCell<Option<js_sys::Promise>> = const { RefCell::new(None) };
    }

    /// Reads what the build says of itself, its server among it, which a link needs.
    pub(crate) fn read_build() -> js_sys::Promise {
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

    /// What became of a link the page was asked to open.
    #[derive(Clone, Copy, PartialEq)]
    pub(crate) enum Opened {
        /// It opens in the page's next frame.
        Opens,
        /// It is the page's, which doesn't know its server: the person is told to reload.
        Refused,
        /// It is none of the page's.
        Elsewhere,
    }

    /// Opens `link` in this page if it is such a link.
    pub(crate) fn open(link: &str) -> Opened {
        let Some(link) = ours(link).ok().flatten() else {
            return Opened::Elsewhere;
        };
        if be_lib_build_id::metadata().is_err() {
            be_host_base::notices::refuse("Reload to open the link.".to_owned());
            return Opened::Refused;
        }
        super::OPENED.with_borrow_mut(|opened| opened.push(as_the_servers(&link)));
        be_host_base::host::wake();
        Opened::Opens
    }

    /// `open`, once the build is read. A link in the address is taken out of there as it opens, so
    /// that a reload doesn't open it again; one that couldn't is opened by a reload.
    pub(super) fn opened(link: String) {
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(why) = JsFuture::from(read_build()).await {
                let said = "be-host: the page's build could not be read";
                web_sys::console::warn_2(&said.into(), &why);
            }
            if open(&link) == Opened::Opens {
                let _ = leave_address(&link);
            }
        });
    }

    fn leave_address(link: &str) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("no browser window is available")?;
        let (location, history) = (window.location(), window.history()?);
        if location.href()? != link {
            return Ok(());
        }
        let address = location.pathname()? + &location.search()?;
        history.replace_state_with_url(&history.state()?, "", Some(&address))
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
        let place = place(&link);
        let ours = super::KINDS.iter().any(|kind| hash.starts_with(kind))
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
}
