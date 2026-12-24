use std::io;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetClassNameW, GetShellWindow, GetWindowThreadProcessId, IsHungAppWindow,
};
use windows::core::BOOL;

use super::{Owned, from_wide, hwnd, other};
use crate::Handle;
use crate::ending::program_process;

// unsafe(ffi)
/// Ends the program of `window`, which stopped responding, by ending its process; one that
/// answered since goes on. Fails where that process is not its alone, or may not be ended.
pub fn end_program(window: Handle) -> io::Result<()> {
    let window = hwnd(window);
    if !unsafe { IsHungAppWindow(window) }.as_bool() {
        return Ok(());
    }
    let id = program(window)?;
    let process = Owned(unsafe { OpenProcess(PROCESS_TERMINATE, false, id) }.map_err(other)?);
    // The process held is the window's only if it still is now: an id is reused once its process
    // goes.
    if program(window)? != id {
        return Ok(());
    }
    unsafe { TerminateProcess(process.0, 1) }.map_err(other)
}

// unsafe(ffi)
fn program(window: HWND) -> io::Result<u32> {
    let owner = process_of(window)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "its window closed"))?;
    let mut class = [0u16; 256];
    unsafe { GetClassNameW(window, &mut class) };
    let mut inside = Inside { owner, found: None };
    let _ = unsafe {
        EnumChildWindows(
            Some(window),
            Some(find_inside),
            LPARAM(&mut inside as *mut Inside as isize),
        )
    };
    let shell = process_of(unsafe { GetShellWindow() });
    program_process(&from_wide(&class), owner, shell, inside.found).map_err(io::Error::other)
}

/// A window's child of another process than its `owner`: a Store app's own, in its frame.
struct Inside {
    owner: u32,
    found: Option<u32>,
}

// unsafe(ffi)
unsafe extern "system" fn find_inside(child: HWND, inside: LPARAM) -> BOOL {
    let inside = unsafe { &mut *(inside.0 as *mut Inside) };
    inside.found = process_of(child).filter(|process| *process != inside.owner);
    BOOL::from(inside.found.is_none())
}

// unsafe(ffi)
fn process_of(window: HWND) -> Option<u32> {
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    (thread != 0).then_some(process)
}
