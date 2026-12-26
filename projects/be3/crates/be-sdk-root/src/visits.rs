//! How much of what the root shows its frames look at: what each costs beside what its apps draw.

use std::cell::Cell;

/// What the root looked at since it started, each time it did (`visits`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Visits {
    /// Children followed by a settle: where each is placed, what it is asked for and what its
    /// placer hears of it.
    pub settled: u64,
    /// Layers made for the list the window shows.
    pub layered: u64,
    /// Accessibility trees looked at for what changed of them.
    pub described: u64,
}

thread_local! {
    static VISITS: Cell<Visits> = const { Cell::new(Visits { settled: 0, layered: 0, described: 0 }) };
}

/// What the root looked at so far.
pub(crate) fn visits() -> Visits {
    VISITS.get()
}

pub(crate) fn note(change: impl FnOnce(&mut Visits)) {
    let mut visits = VISITS.get();
    change(&mut visits);
    VISITS.set(visits);
}
