//! Who runs be-root in an Android process: the activity, or a push that came while there was none
//! (`android_push`). Never both, as two block stacks on the same files would number edits under one
//! origin. The activity has a push's root end and waits for it; a push asks the activity's root
//! once there is an activity, and else whichever push's root runs already.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

/// `kind`, asked of a root that answers with an `A`.
pub(crate) struct Ask<K, A> {
    pub(crate) kind: K,
    /// Does what the answer says, on the thread of the root that answered: whichever root that is
    /// and however late, so nobody has to wait for it.
    pub(crate) answering: Box<dyn FnOnce(A) + Send>,
}

impl<K, A: 'static> Ask<K, A> {
    /// An ask, and what hears once `answering` did what the answer says.
    pub(crate) fn heard(
        kind: K,
        answering: impl FnOnce(A) + Send + 'static,
    ) -> (Self, mpsc::Receiver<()>) {
        let (answered, hears) = mpsc::channel();
        let answering = Box::new(move |answer| {
            answering(answer);
            // Whoever waited may have given up.
            let _ = answered.send(());
        });
        (Self { kind, answering }, hears)
    }
}

/// The turns, and the asks `T` that wait for a root.
pub(crate) struct RootTurns<T> {
    state: Mutex<State<T>>,
    changed: Condvar,
}

struct State<T> {
    /// There is an activity, whose root runs or is about to, until the process ends.
    activity: bool,
    /// A push's root runs, or is about to.
    push: bool,
    of_pushes: Vec<T>,
    /// Asked by the activity itself, which a push's root would answer to nobody.
    of_activity: Vec<T>,
}

impl<T> RootTurns<T> {
    pub(crate) const fn new() -> Self {
        Self {
            state: Mutex::new(State {
                activity: false,
                push: false,
                of_pushes: Vec::new(),
                of_activity: Vec::new(),
            }),
            changed: Condvar::new(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The activity takes over: a push's root ends (`ends`), and has as this returns.
    pub(crate) fn open_activity(&self) {
        let mut state = self.state();
        state.activity = true;
        while state.push {
            state = (self.changed.wait(state)).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Whether a push's root is to end at once, for the activity.
    pub(crate) fn ends(&self) -> bool {
        self.state().activity
    }

    /// Has `ask` wait for the activity's root.
    pub(crate) fn ask_activity(&self, ask: T) {
        self.state().of_activity.push(ask);
    }

    /// Has a push's `ask` wait for the root that runs. Whether none does, and the caller is to `run`
    /// one.
    pub(crate) fn ask(&self, ask: T) -> bool {
        let mut state = self.state();
        state.of_pushes.push(ask);
        !state.activity && !std::mem::replace(&mut state.push, true)
    }

    /// What was asked since, for the root that runs.
    pub(crate) fn take(&self) -> Vec<T> {
        let mut state = self.state();
        let mut asked = std::mem::take(&mut state.of_pushes);
        if !state.push {
            asked.append(&mut state.of_activity);
        }
        asked
    }

    /// Runs push's roots, each handed the asks it starts with, until no ask waits for one. Those it
    /// gives back unanswered, having ended for the activity, wait for the activity's.
    pub(crate) fn run(&self, mut root: impl FnMut(Vec<T>) -> Vec<T>) {
        let _ended = EndedAnyway(self);
        loop {
            let unanswered = root(self.take());
            let mut state = self.state();
            if state.activity {
                state.of_pushes.splice(0..0, unanswered);
            }
            if state.activity || state.of_pushes.is_empty() {
                state.push = false;
                self.changed.notify_all();
                return;
            }
        }
    }

    /// Waits until no push's root runs, for at most `within`.
    pub(crate) fn settle(&self, within: Duration) {
        let _ = (self.changed).wait_timeout_while(self.state(), within, |state| state.push);
    }
}

/// Ends the turn of a push's root that panicked, which the activity would wait for for ever.
struct EndedAnyway<'a, T>(&'a RootTurns<T>);

impl<T> Drop for EndedAnyway<'_, T> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.state().push = false;
            self.0.changed.notify_all();
        }
    }
}

#[cfg(test)]
mod tests;
