//! Which window events the watcher hooks (`SetWinEventHook`): none until something is shown or
//! listed, then only the processes of what is shown, everything only while a picker lists what
//! can be picked, the foreground system-wide only while focus mode needs to see it leave, and
//! the cursor's moves system-wide while anything is shown, since Windows reports them from its
//! own input processing rather than from the process under the cursor.

use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    /// A picker is open, so every window's events keep its list current.
    pub everything: bool,
    /// Focus mode handed a window the cursor, so any window coming to the front ends it.
    pub foreground: bool,
    /// Something is shown, so the cursor's moves are followed (they name no window).
    pub cursor: bool,
    /// The processes whose windows are shown or awaited.
    pub processes: BTreeSet<u32>,
}

/// One hook the watcher holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hook {
    /// Every window event of every process.
    Everything,
    /// Only foreground changes, of every process.
    Foreground,
    /// Every window event of one process.
    Process(u32),
    /// Only the cursor's moves, of every process; their window is never read.
    Cursor,
}

impl Scope {
    /// The hooks that cover it: hooking everything covers the rest.
    pub fn hooks(&self) -> BTreeSet<Hook> {
        if self.everything {
            return BTreeSet::from([Hook::Everything]);
        }
        let mut hooks: BTreeSet<Hook> = self.processes.iter().map(|&p| Hook::Process(p)).collect();
        if self.foreground {
            hooks.insert(Hook::Foreground);
        }
        if self.cursor {
            hooks.insert(Hook::Cursor);
        }
        hooks
    }
}

/// What to unhook and what to hook to go from holding `held` to covering `scope`, unhooking first.
pub fn changes(held: &BTreeSet<Hook>, scope: &Scope) -> (Vec<Hook>, Vec<Hook>) {
    let wanted = scope.hooks();
    (
        held.difference(&wanted).copied().collect(),
        wanted.difference(held).copied().collect(),
    )
}
