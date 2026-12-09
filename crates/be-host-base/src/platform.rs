#[cfg(be_guest)]
mod guest;
pub mod http;
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod utc_offset;
#[cfg(all(target_arch = "wasm32", not(be_guest)))]
mod web;

#[cfg(be_guest)]
pub use guest::{Request, spawn_request};
#[cfg(not(target_arch = "wasm32"))]
pub use native::{Request, spawn_request};
#[cfg(be_guest)]
pub use utc_offset::set_utc_offset;
pub use utc_offset::utc_offset;
#[cfg(all(target_arch = "wasm32", not(be_guest)))]
pub use web::{Request, keep_storage, spawn_request};

/// Whether a request may carry any header, the proxy's credential among them: everywhere but in
/// the browser, which refuses those a page may not send. A guest's network is its host's.
pub const SENDS_HEADERS: bool = cfg!(any(not(target_arch = "wasm32"), be_guest));

pub fn default_account_server() -> Option<be_lib_build_id::DefaultServer> {
    be_lib_build_id::metadata().ok()?.default_server.clone()
}

mod browser;
pub use browser::{
    forget_opened_pages, keep_opened_pages, open_browser, open_link, opened_pages,
};
