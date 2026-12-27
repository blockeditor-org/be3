//! How a session comes to the window: all of it at once, once it has its whole first picture, over
//! nothing but the window's background until then, and a bar if that takes long. Every session
//! comes so: the one the app starts with, one signed in to or switched to, and one opened anew as
//! the block stack started again.

use std::cell::Cell;
use std::time::Duration;

use be_wasm_root_api::Shows;
use beui::styled::LOADING_GRACE;

/// How long after the root's first frame the first session's bar shows: a start is seldom longer,
/// and until then the system says that the app starts (its splash screen, or no window yet).
const START_GRACE: Duration = Duration::from_secs(1);

/// How long the rest is waited for once a session's main view drew something, before what there is
/// shows, so that a block this device cannot open without a network keeps nothing else from sight.
/// Counted from then, not from the start: a slow device takes long to come that far.
const PATIENCE: Duration = Duration::from_secs(2);

/// How long a session may be on its way before the root's menu shows beside its bar, to go
/// elsewhere from: something is wrong by then.
const STUCK: Duration = Duration::from_secs(5);

/// The session on its way to the window, if one is.
#[derive(Default)]
pub struct Arrival {
    /// The session last uncovered, by its round (`Session::round`): it stays so.
    shown: Cell<Option<u64>>,
    /// Whether a session, or what the root asks a person before it opens one, showed since the app
    /// started.
    started: Cell<bool>,
    /// The frame clock's time as what comes now began to.
    since: Cell<Option<Duration>>,
    /// The frame clock's time as the main view of the session that comes had first drawn something.
    drew: Cell<Option<Duration>>,
    /// The frame clock's time in the frame being drawn.
    pub(crate) now: Cell<Duration>,
}

impl Arrival {
    /// Notes in the frame for `now` whether a session is `on_its_way`, and answers whether to say
    /// that it loads.
    pub fn settle(&self, on_its_way: bool, now: Duration) -> bool {
        self.now.set(now);
        if !on_its_way {
            self.since.set(None);
            self.drew.set(None);
            self.started.set(true);
            return false;
        }
        self.since.set(Some(self.since.get().unwrap_or(now)));
        self.waited(self.grace())
    }

    fn grace(&self) -> Duration {
        match self.started.get() {
            true => LOADING_GRACE,
            false => START_GRACE,
        }
    }

    /// Whether what comes takes `long` already.
    fn waited(&self, long: Duration) -> bool {
        let since = self.since.get();
        since.is_some_and(|since| self.now.get().saturating_sub(since) >= long)
    }

    pub fn under_way(&self) -> bool {
        self.since.get().is_some()
    }

    /// Whether what comes takes so long that the root's menu shows beside its bar.
    pub fn stuck(&self) -> bool {
        self.waited(STUCK)
    }

    /// What the frame has to see of it.
    pub fn shows(&self) -> Shows {
        match self.under_way() {
            false => Shows::Opened,
            true if self.waited(self.grace()) => Shows::Loading,
            true => Shows::Nothing,
        }
    }

    /// When time alone next changes what it shows.
    pub fn next(&self) -> Option<Duration> {
        let since = self.since.get()?;
        let waits = [since + self.grace(), since + STUCK].into_iter();
        let waits = waits.chain(self.drew.get().map(|drew| drew + PATIENCE));
        waits.filter(|at| *at > self.now.get()).min()
    }

    /// Whether the rest is no longer waited for, now that the session's main view `drew`
    /// something or not.
    pub fn gives_up(&self, drew: bool) -> bool {
        let now = self.now.get();
        if drew && self.drew.get().is_none() {
            self.drew.set(Some(now));
        }
        let first = self.drew.get();
        first.is_some_and(|first| now.saturating_sub(first) >= PATIENCE)
    }

    /// Whether the session of `round` is still covered.
    pub fn covers(&self, round: u64) -> bool {
        self.shown.get() != Some(round)
    }

    /// Shows the session of `round` from now on.
    pub fn uncover(&self, round: u64) {
        self.shown.set(Some(round));
        self.settle(false, self.now.get());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Duration = Duration::from_secs(40);

    fn at(arrival: &Arrival, after: u64) -> (Shows, bool) {
        arrival.settle(true, START + Duration::from_millis(after));
        (arrival.shows(), arrival.stuck())
    }

    /// Its host's clock runs on as the root starts again on a new GPU.
    #[test]
    fn a_root_starting_long_after_its_host_has_a_second_before_it_says_that_it_loads() {
        let arrival = Arrival::default();
        assert_eq!(at(&arrival, 0), (Shows::Nothing, false));
        assert_eq!(at(&arrival, 999), (Shows::Nothing, false));
        assert_eq!(at(&arrival, 1_000), (Shows::Loading, false));
        assert_eq!(at(&arrival, 4_999), (Shows::Loading, false));
        assert_eq!(at(&arrival, 5_000), (Shows::Loading, true));
    }

    /// Something was on the screen before, so it says so as soon as any page does.
    #[test]
    fn a_session_signed_in_to_or_switched_to_has_the_ordinary_grace() {
        let arrival = Arrival::default();
        arrival.settle(true, START);
        arrival.uncover(1);
        assert_eq!(arrival.shows(), Shows::Opened);
        assert_eq!(at(&arrival, 2_000), (Shows::Nothing, false));
        assert_eq!(at(&arrival, 2_249), (Shows::Nothing, false));
        assert_eq!(at(&arrival, 2_250), (Shows::Loading, false));
    }
}
