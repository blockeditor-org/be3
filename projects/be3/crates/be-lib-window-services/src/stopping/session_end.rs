use std::cell::RefCell;
use std::io;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, RegisterClassW,
    WM_ENDSESSION, WNDCLASSW, WS_POPUP,
};
use windows_sys::w;

thread_local! {
    static ENDED: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

// unsafe(ffi)
/// Calls `ended` as the Windows session ends (a shutdown, a log out), on this thread, which it
/// keeps. Windows ends the process once `ended` returns, or five seconds after it was called:
/// it holds the session's end until the process exits by itself.
///
/// A hidden window of its own hears it, so the threads of the others go on meanwhile. Asked
/// first (`WM_QUERYENDSESSION`), it agrees, as another program may still refuse.
pub fn hear_session_end(ended: impl Fn() + 'static) -> io::Result<()> {
    ENDED.set(Some(Box::new(ended)));
    let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    if instance.is_null() {
        return Err(io::Error::last_os_error());
    }
    let class = w!("be session listener");
    let mut description = unsafe { std::mem::zeroed::<WNDCLASSW>() };
    description.lpfnWndProc = Some(on_message);
    description.hInstance = instance;
    description.lpszClassName = class;
    let window = unsafe {
        RegisterClassW(&description);
        CreateWindowExW(
            0,
            class,
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    if window.is_null() {
        return Err(io::Error::last_os_error());
    }
    let mut message = unsafe { std::mem::zeroed::<MSG>() };
    while unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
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
    if message == WM_ENDSESSION && wparam != 0 {
        ENDED.with_borrow(|ended| {
            if let Some(ended) = ended {
                ended();
            }
        });
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
