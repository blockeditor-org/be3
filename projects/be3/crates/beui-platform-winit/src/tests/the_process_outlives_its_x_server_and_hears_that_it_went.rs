use std::ffi::{c_char, c_int, c_void};
use std::ptr::NonNull;

use super::*;
use crate::x_server;
use crate::xvfb::{Watchdog, Xvfb};
use winit::raw_window_handle::{RawDisplayHandle, XlibDisplayHandle};

/// Xlib by itself ends the process, here every test, in the first call after its server went.
#[test]
fn the_process_outlives_its_x_server_and_hears_that_it_went() {
    let Some(server) = Xvfb::start() else {
        return;
    };
    let _watchdog = Watchdog::start(&server);
    let name = std::ffi::CString::new(server.display.clone()).expect("a display's name");
    // SAFETY: the functions have these signatures in Xlib.h, and `display` is never closed.
    // unsafe(ffi)
    unsafe {
        let library = libloading::Library::new("libX11.so.6").expect("libX11 is installed");
        let open = library
            .get::<unsafe extern "C" fn(*const c_char) -> *mut c_void>(c"XOpenDisplay")
            .expect("XOpenDisplay");
        let sync = library
            .get::<unsafe extern "C" fn(*mut c_void, c_int) -> c_int>(c"XSync")
            .expect("XSync");
        let display = open(name.as_ptr());
        let watched = x_server::Server::outlive(RawDisplayHandle::Xlib(XlibDisplayHandle::new(
            NonNull::new(display),
            0,
        )))
        .expect("this libX11 lets it");
        sync(display, 0);
        assert!(!watched.is_gone());
        drop(server);
        sync(display, 0);
        assert!(watched.is_gone());
    }
}
