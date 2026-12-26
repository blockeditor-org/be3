use std::{cell::Cell, rc::Rc, time::Duration};

use be_wasm_stack_api::{SavingState, SyncState};

/// How long a sync goes on before `saving` says so. One letter typed is with the server and back
/// within a few frames, which would show "syncing" and then "saved" again with every letter.
pub(super) const SYNCING_AFTER: Duration = Duration::from_millis(500);

/// How `saving` tells of a sync: only of one that has gone on for a moment (`SYNCING_AFTER`).
#[derive(Default)]
pub(super) struct Syncing {
    /// When the sync under way that is not told yet began, on the stack's clock.
    since: Cell<Option<Duration>>,
    /// Whether a step is asked for once one has gone on for that long (`Self::wait`).
    waits: Rc<Cell<bool>>,
}

impl Syncing {
    /// `now` as it is told after `last` at `at`, and, while a sync is held back, when it is to be
    /// told. Held back with it is how many changes it would lose, which goes up and down with
    /// each; whether this device saved them (`unsaved`, `saves`) is told at once, with the count.
    pub(super) fn told(
        &self,
        now: SavingState,
        last: Option<&SavingState>,
        at: Duration,
    ) -> (SavingState, Option<Duration>) {
        let Some(last) =
            last.filter(|last| last.sync == SyncState::Saved && now.sync == SyncState::Syncing)
        else {
            self.since.set(None);
            return (now, None);
        };
        let since = self.since.get().unwrap_or(at);
        self.since.set(Some(since));
        let due = since + SYNCING_AFTER;
        if at >= due {
            return (now, None);
        }
        let same = (last.unsaved, last.saves, last.unsent) == (now.unsaved, now.saves, now.unsent);
        let told = SavingState {
            sync: SyncState::Saved,
            losing: if same { last.losing } else { now.losing },
            ..now
        };
        (told, Some(due))
    }

    /// Has the instance step at `due` on `clock`, unless it is to step for an earlier one, which
    /// then looks again.
    pub(super) fn wait(&self, clock: &be_block_client::Clock, due: Duration) {
        if self.waits.replace(true) {
            return;
        }
        let (waits, slept) = (Rc::clone(&self.waits), clock.sleep_until(due));
        be_wasm_ops::guest::spawn(async move {
            slept.await;
            waits.set(false);
        });
    }
}

#[cfg(test)]
mod tests;
