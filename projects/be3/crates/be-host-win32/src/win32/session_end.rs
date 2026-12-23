use std::cell::RefCell;
use std::io;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, RegisterClassW,
    WINDOW_EX_STYLE, WM_ENDSESSION, WNDCLASSW, WS_POPUP,
};
use windows::core::w;

thread_local! {
    static ENDED: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Calls `ended` as the Windows session ends (a shutdown, a log out), on this thread, which it
/// keeps. Windows ends the process once `ended` returns, or five seconds after it was called:
/// it holds the session's end until the process exits by itself.
///
/// A hidden window of its own hears it, so the threads of the others go on meanwhile. Asked
/// first (`WM_QUERYENDSESSION`), it agrees, as another program may still refuse.
// unsafe(ffi)
pub fn hear_session_end(ended: impl Fn() + 'static) -> io::Result<()> {
    ENDED.set(Some(Box::new(ended)));
    let instance = unsafe { GetModuleHandleW(None) }.map_err(super::other)?;
    let class = w!("be-win32 session listener");
    let description = WNDCLASSW {
        lpfnWndProc: Some(on_message),
        hInstance: instance.into(),
        lpszClassName: class,
        ..Default::default()
    };
    unsafe { RegisterClassW(&description) };
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
    .map_err(super::other)?;
    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        unsafe { DispatchMessageW(&message) };
    }
    Ok(())
}

// unsafe(ffi)
unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Zero says the session goes on after all.
    if message == WM_ENDSESSION && wparam.0 != 0 {
        ENDED.with_borrow(|ended| {
            if let Some(ended) = ended {
                ended();
            }
        });
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
