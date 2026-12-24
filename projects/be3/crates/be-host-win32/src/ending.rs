//! Which process ending a program ends: the window's own, never one Windows runs other programs'
//! windows in, nor one with a window that still answers.

use crate::RawWindow;

/// The class of the frame a Store app's window shows in, which one process of Windows' own holds
/// for every Store app.
pub const STORE_FRAME: &str = "ApplicationFrameWindow";

/// Why a window's program is not ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shared {
    /// Its process shows the taskbar and the desktop.
    Shell,
    /// Its frame holds no window of the Store app's own process.
    Frame,
    /// Another window of it answers: a program stops answering a thread at a time.
    Answering,
}

impl std::fmt::Display for Shared {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Self::Shell => "it also runs the taskbar and the desktop",
            Self::Frame => "Windows does not say which app it is",
            Self::Answering => "another of its windows still answers",
        })
    }
}

impl std::error::Error for Shared {}

/// The process of the program whose window is of `class` and owned by `owner`: with the process
/// of Windows' shell, and that of the window `inside` a Store app's frame that is not the frame's.
pub fn program_process(
    class: &str,
    owner: u32,
    shell: Option<u32>,
    inside: Option<u32>,
) -> Result<u32, Shared> {
    if class == STORE_FRAME {
        return inside
            .filter(|inside| *inside != owner)
            .ok_or(Shared::Frame);
    }
    match shell == Some(owner) {
        true => Err(Shared::Shell),
        false => Ok(owner),
    }
}

/// Whether `process` has a window a person has open that answers, among `windows`, each with the
/// process of the program it shows.
pub fn answers(process: u32, windows: &[(u32, RawWindow)]) -> bool {
    windows.iter().any(|(of, window)| {
        let open = window.minimized || !window.frame.is_empty();
        *of == process && window.visible && open && window.responding
    })
}

#[cfg(test)]
mod tests;
