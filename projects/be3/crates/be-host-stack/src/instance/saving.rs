use std::{cell::Cell, rc::Rc, time::Duration};

use be_wasm_stack_api::{SavingState, SyncState};

/// How long changes stay further on their way (`left`) before `saving` says so. A letter is with
/// the server a few milliseconds after it was typed: told of each, whoever shows it would go back
/// and forth with every letter, and the root be woken twice for each.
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

/// What `saving` tells of how saving goes: that more is left to do (`left`) at once, and that less
/// is, or another number of changes, once it has been for a moment (`SETTLED`), or at once to a
/// host that is closing.
#[derive(Default)]
pub(super) struct Telling {
    /// Since when as much is left as now and it is otherwise than was last told, on the stack's
    /// clock, and how much is.
    settled: Cell<Option<(Duration, u8)>>,
    /// Since when changes are unsaved with no save finished, and how many had by then.
    unsaved: Cell<Option<(Duration, u64)>>,
    slow: Cell<bool>,
    /// When a step is asked for to look again (`Self::wait`).
    waits: Rc<Cell<Option<Duration>>>,
    /// Whether that time came and nothing looked since (`Self::take_due`).
    due: Rc<Cell<bool>>,
}

impl Telling {
    /// What is told of `now` after `last`, with `saves` finished by `at`, and when to look again
    /// though nothing changes: that less is left `at_once` where whoever asked waits for it.
    pub(super) fn told(
        &self,
        now: SavingState,
        saves: u64,
        last: Option<&SavingState>,
        at: Duration,
        at_once: bool,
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
            let same = SavingState {
                generation: last.generation,
                ..now.clone()
            } == **last;
            let more = left(&now) > left(last) || now.slow;
            !same && !more && syncs(&now) && syncs(last) && !last.slow && !at_once
        }) else {
            self.settled.set(None);
            return (now, slow_at);
        };
        let since = match self.settled.get() {
            Some((since, held)) if held == left(&now) => since,
            _ => at,
        };
        self.settled.set(Some((since, left(&now))));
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
            _ => at,
        };
        self.unsaved.set(Some((since, saves)));
        if at >= since + SLOW {
            self.slow.set(true);
        }
        (!self.slow.get()).then_some(since + SLOW)
    }

    /// Has the instance step and look (`take_due`) at `due` on `clock`, unless it is to before,
    /// which then looks again.
    pub(super) fn wait(&self, clock: &be_block_client::Clock, due: Duration) {
        if self.waits.get().is_some_and(|waits| waits <= due) {
            return;
        }
        self.waits.set(Some(due));
        let (waits, came) = (Rc::clone(&self.waits), Rc::clone(&self.due));
        let slept = clock.sleep_until(due);
        be_wasm_ops::guest::spawn(be_wasm_ops::guest::waiting(async move {
            slept.await;
            if waits.get() == Some(due) {
                waits.set(None);
                came.set(true);
            }
        }));
    }

    /// Whether the time to look again came since this was last asked.
    pub(super) fn take_due(&self) -> bool {
        self.due.take()
    }
}

#[cfg(test)]
mod tests;
