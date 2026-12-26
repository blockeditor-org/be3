//! Whether the X server is still there. As its connection breaks (the session ended, the server
//! was killed) Xlib ends the process from inside whatever call noticed, with nothing saved. Told not
//! to, that call returns, and the event loop ends the app as anything else that ends it does.

use std::ffi::{c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};

use winit::raw_window_handle::RawDisplayHandle;

type OnError = unsafe extern "C" fn(display: *mut c_void) -> c_int;
type OnExit = unsafe extern "C" fn(display: *mut c_void, gone: *mut c_void);

/// Whether the server of a display went, which its process outlives.
pub(crate) struct Server(&'static AtomicBool);

impl Server {
    /// Keeps the process as `display`'s server goes. libX11 before 1.7 cannot, and ends it still.
    pub(crate) fn outlive(display: RawDisplayHandle) -> Option<Self> {
        let RawDisplayHandle::Xlib(display) = display else {
            return None;
        };
        let display = display.display?;
        let gone: &'static AtomicBool = Box::leak(Box::default());
        // SAFETY: the library is the one winit opened `display` with, still loaded for it, the
        // functions have these signatures in Xlib.h, and `gone` is never freed.
        // unsafe(ffi)
        unsafe {
            let library = libloading::Library::new("libX11.so.6").ok()?;
            let on_error = library
                .get::<unsafe extern "C" fn(OnError) -> Option<OnError>>(c"XSetIOErrorHandler")
                .ok()?;
            let on_exit = library
                .get::<unsafe extern "C" fn(*mut c_void, OnExit, *mut c_void)>(
                    c"XSetIOErrorExitHandler",
                )
                .ok()?;
            // Xlib's own of the first ends the process before the second is called.
            on_error(broke);
            on_exit(
                display.as_ptr(),
                went,
                std::ptr::from_ref(gone).cast_mut().cast(),
            );
        }
        Some(Self(gone))
    }

    pub(crate) fn is_gone(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

// unsafe(ffi)
unsafe extern "C" fn broke(_display: *mut c_void) -> c_int {
    0
}

// unsafe(ffi)
unsafe extern "C" fn went(_display: *mut c_void, gone: *mut c_void) {
    // SAFETY: `outlive` gave it, never freed.
    unsafe { &*gone.cast::<AtomicBool>() }.store(true, Ordering::Relaxed);
}
