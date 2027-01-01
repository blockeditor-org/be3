//! Opening a link in a tab of its own, as both web cores do.

use be_lib_window_system::links::{Unopened, is_web};

/// Opens `url` in a new tab, which the browser allows only within the user gesture a press makes.
pub fn open(url: &str) -> Result<(), Unopened> {
    let failed = |error: &str| Unopened::Failed(error.to_owned());
    if !is_web(url) {
        return Err(failed("The link must use HTTP or HTTPS."));
    }
    web_sys::window()
        .ok_or_else(|| failed("No browser window is available."))?
        .open_with_url_and_target(url, "_blank")
        .map_err(|_| failed("Could not open a browser tab."))?
        .ok_or(Unopened::Blocked)?;
    Ok(())
}
