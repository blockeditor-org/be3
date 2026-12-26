#[cfg(not(be_guest))]
mod utc_offset;
#[cfg(not(be_guest))]
pub use utc_offset::utc_offset;

mod browser;
pub use browser::{forget_opened_pages, keep_opened_pages, open_link, opened_pages};
