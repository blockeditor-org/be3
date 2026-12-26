use std::{cell::Cell, rc::Rc, time::Duration};

use be_wasm_stack_api::{SavingState, SyncState};

/// How long changes stay further on their way (`left`) before `saving` says so. A letter is with the server a few
/// milliseconds after it was typed: told of each, whoever shows it would go back and forth with
/// every letter, and the root be woken twice for each.
pub(super) const SETTLED: Duration = Duration::from_millis(500);

/// How long changes stay unsaved before saving is slow (`SavingState::slow`).
pub(super) const SLOW: Duration = Duration::from_secs(4);

/// How much of saving is left to do: this device's part and the server's, the server's, or none.
fn left(state: &SavingState) -> u8 {
    match state.sync {
        _ if state.unsaved => 2,
        SyncState::Syncing => 1,
        _ => 0,
    }
}

/// What `saving` tells of how saving goes: that more is left to do at once, and that less is once
/// it has been for a moment (`SETTLED`), or at once to a host that is closing.
#[derive(Default)]
pub(super) struct Telling {
    /// Since when less is left than was last told, on the stack's clock.
    settled: Cell<Option<Duration>>,
    /// Since when changes are unsaved with no save finished, and how many had by then.
    unsaved: Cell<Option<(Duration, u64)>>,
    slow: Cell<bool>,
    /// Whether that less is left is told at once (`Self::at_once`).
    at_once: Cell<bool>,
    /// When a step is asked for to look again (`Self::wait`).
    waits: Rc<Cell<Option<Duration>>>,
}

impl Telling {
    /// Has the changes under way told as saved as soon as they are: whoever asked waits for that
    /// (the host closing).
    pub(super) fn at_once(&self) {
        self.at_once.set(true);
    }

    /// What is told of `now` after `last`, with `saves` finished by `at`, and when to look again
    /// though nothing changes.
    pub(super) fn told(
        &self,
        now: SavingState,
        saves: u64,
        last: Option<&SavingState>,
        at: Duration,
    ) -> (SavingState, Option<Duration>) {
        let slow_at = self.slow_at(&now, saves, at);
        let now = SavingState {
            slow: self.slow.get(),
            ..now
        };
        let syncs = |state: &SavingState| {
            let sync = &state.sync;
            matches!(sync, SyncState::Saved | SyncState::Syncing)
        };
        let Some(last) = last.filter(|last| {
            let less = left(&now) < left(last) && syncs(&now) && syncs(last);
            less && !last.slow && !self.at_once.get()
        }) else {
            self.settled.set(None);
            return (now, slow_at);
        };
        let since = self.settled.get().unwrap_or(at);
        self.settled.set(Some(since));
        match at >= since + SETTLED {
            true => {
                self.settled.set(None);
                (now, slow_at)
            }
            false => (last.clone(), Some(since + SETTLED)),
        }
    }

    /// Takes in whether `now` is unsaved: slow once it has been for `SLOW` since a save last
    /// finished, until all is saved. When it will be, if not yet.
    fn slow_at(&self, now: &SavingState, saves: u64, at: Duration) -> Option<Duration> {
        if !now.unsaved {
            self.unsaved.set(None);
            self.slow.set(false);
            return None;
        }
        let since = match self.unsaved.get() {
            Some((since, counted)) if counted == saves => since,
            began => {
                if began.is_none() {
                    self.at_once.set(false);
                }
                at
            }
        };
        self.unsaved.set(Some((since, saves)));
        if at >= since + SLOW {
            self.slow.set(true);
        }
        (!self.slow.get()).then_some(since + SLOW)
    }

    /// Has the instance step at `due` on `clock`, unless it is to step before, which then looks
    /// again.
    pub(super) fn wait(&self, clock: &be_block_client::Clock, due: Duration) {
        if self.waits.get().is_some_and(|waits| waits <= due) {
            return;
        }
        self.waits.set(Some(due));
        let (waits, slept) = (Rc::clone(&self.waits), clock.sleep_until(due));
        be_wasm_ops::guest::spawn(async move {
            slept.await;
            if waits.get() == Some(due) {
                waits.set(None);
            }
        });
    }
}

#[cfg(test)]
mod tests;
