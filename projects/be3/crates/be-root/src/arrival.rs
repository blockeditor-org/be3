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

/// How long an instance that loaded may say nothing while the session waits for its answer, before
/// it is judged not to respond. Said again as soon as it answers. A slow device's first start takes
/// 10 seconds for it.
const SILENT: Duration = Duration::from_secs(30);

/// How often what may be silent is looked at. A frame longer after the last counts as this long, so
/// a device that slept meanwhile judges nothing by its sleep.
pub const HEARKENS: Duration = Duration::from_secs(1);

/// Whose answer the session waits for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Awaited {
    /// The block stack's, by which it is of those the root asked for.
    Stack(u64),
    /// The first picture of the app of this instance.
    App(u64),
}

/// How long whoever the session waits for has been silent.
#[derive(Default)]
pub struct Silence {
    of: Cell<Option<Awaited>>,
    waited: Cell<Duration>,
    last: Cell<Duration>,
}

impl Silence {
    /// Notes in the frame for `now` which answer the session waits for, if one of an instance that
    /// loaded, and says whether it did not come for so long that the instance does not respond.
    pub fn judge(&self, of: Option<Awaited>, now: Duration) -> bool {
        let last = self.last.replace(now);
        if self.of.replace(of) != of {
            self.waited.set(Duration::ZERO);
        } else if of.is_some() {
            let since = now.saturating_sub(last).min(HEARKENS);
            self.waited.set(self.waited.get() + since);
        }
        self.waited.get() >= SILENT
    }

    /// When to look again.
    pub fn next(&self) -> Option<Duration> {
        self.of.get().map(|_| self.last.get() + HEARKENS)
    }
}

#[cfg(test)]
mod tests;
