use std::io;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetClassNameW, GetShellWindow, GetWindowThreadProcessId, IsHungAppWindow,
};
use windows::core::BOOL;

use super::desktop::top_windows;
use super::{Owned, from_wide, hwnd, other};
use crate::Handle;
use crate::ending::{STORE_FRAME, Shared, answers, program_process};

// unsafe(ffi)
/// Ends the program of `window`, which stopped responding, by ending its process; one that
/// answered since goes on. Fails where that process is not its alone, may not be ended, or has
/// another window that answers.
pub fn end_program(window: Handle) -> io::Result<()> {
    let window = hwnd(window);
    if responding(window, &class(window)) {
        return Ok(());
    }
    let id = program(window)?;
    let process = Owned(unsafe { OpenProcess(PROCESS_TERMINATE, false, id) }.map_err(other)?);
    // The process held is the window's only if it still is now: an id is reused once its process
    // goes.
    if program(window)? != id {
        return Ok(());
    }
    let windows = top_windows().into_iter();
    let windows = windows.filter_map(|shown| Some((program(hwnd(shown.handle)).ok()?, shown)));
    if answers(id, &windows.collect::<Vec<_>>()) {
        return Err(io::Error::other(Shared::Answering));
    }
    unsafe { TerminateProcess(process.0, 1) }.map_err(other)
}

// unsafe(ffi)
/// Whether what draws `window`, of `class`, takes its messages: of a Store app's frame, which
/// Windows' own process answers for, the app's own window inside it.
pub(super) fn responding(window: HWND, class: &str) -> bool {
    let drawn = inside(window, class).unwrap_or(window);
    !unsafe { IsHungAppWindow(drawn) }.as_bool()
}

// unsafe(ffi)
fn program(window: HWND) -> io::Result<u32> {
    let owner = process_of(window)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "its window closed"))?;
    let class = class(window);
    let shell = process_of(unsafe { GetShellWindow() });
    let inside = inside(window, &class).and_then(process_of);
    program_process(&class, owner, shell, inside).map_err(io::Error::other)
}

// unsafe(ffi)
fn class(window: HWND) -> String {
    let mut class = [0u16; 256];
    unsafe { GetClassNameW(window, &mut class) };
    from_wide(&class)
}

// unsafe(ffi)
/// A Store app's own window in its frame `window`, which is of another process than the frame.
fn inside(window: HWND, class: &str) -> Option<HWND> {
    if class != STORE_FRAME {
        return None;
    }
    let mut inside = Inside {
        owner: process_of(window)?,
        found: None,
    };
    let _ = unsafe {
        EnumChildWindows(
            Some(window),
            Some(find_inside),
            LPARAM(&mut inside as *mut Inside as isize),
        )
    };
    inside.found
}

struct Inside {
    owner: u32,
    found: Option<HWND>,
}

// unsafe(ffi)
unsafe extern "system" fn find_inside(child: HWND, inside: LPARAM) -> BOOL {
    let inside = unsafe { &mut *(inside.0 as *mut Inside) };
    let foreign = process_of(child).is_some_and(|process| process != inside.owner);
    inside.found = foreign.then_some(child);
    BOOL::from(!foreign)
}

// unsafe(ffi)
fn process_of(window: HWND) -> Option<u32> {
    let mut process = 0;
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    (thread != 0).then_some(process)
}
