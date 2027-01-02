//! What several window systems (be-lib-window-system) ask of the OS alike, whichever draws their
//! windows: opening a link (`links`), what a command line opens the program with (`opened`), running
//! once (`instance`), the local time zone (`time_zone`) and hearing that the system
//! stops the program (`stopping`).

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub mod instance;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub mod links;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub mod opened;
#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub mod stopping;
#[cfg(not(target_arch = "wasm32"))]
pub mod time_zone;
