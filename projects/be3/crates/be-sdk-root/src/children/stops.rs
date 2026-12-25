//! What apps stopped on: each thing shown (`Child::thing`) that an app ran as it stopped is
//! opened again in an instance of its own (`apart`), so what stops there again is known to be it,
//! and the app's other editors run on. One that stopped too often (`STOPS`) stays closed, its
//! placer showing why (`given_up`), until the person asks for it again (`try_again`).

use std::{cell::RefCell, time::Duration};

use be_lib_failure_budget::{Failed, FailureBudget};
use be_lib_stable_hash::HashMap;

/// What names a thing shown, wherever it is placed (`super::thing`).
pub(crate) type Thing = Vec<u8>;

/// How often an app may stop on one thing before it is opened no more, and within how long: long
/// enough for one that takes a minute to run out of memory.
const STOPS: usize = 3;
const WITHIN: Duration = Duration::from_secs(10 * 60);

struct Stopped {
    budget: FailureBudget,
    last: Duration,
    /// The instance that stopped last: each place showing the thing in it hears that, and it is
    /// one stop.
    instance: Option<u64>,
    given_up: Option<String>,
}

thread_local! {
    static STOPPED: RefCell<HashMap<Thing, Stopped>> = RefCell::default();
}

/// The app called `name` in `instance` stopped for `why` as it ran `thing`, at the frame clock's
/// `now`. Answers why `thing` is opened no more, once that happened too often.
pub(super) fn stopped(
    thing: Thing,
    instance: u64,
    name: &str,
    why: &str,
    now: Duration,
) -> Option<String> {
    STOPPED.with_borrow_mut(|stopped| {
        let stopped = stopped.entry(thing).or_insert_with(|| Stopped {
            budget: FailureBudget::new(STOPS, WITHIN),
            last: now,
            instance: None,
            given_up: None,
        });
        if stopped.instance.replace(instance) == Some(instance) {
            return stopped.given_up.clone();
        }
        stopped.last = now;
        stopped.given_up = match stopped.budget.fail(now) {
            Failed::Again => None,
            // A panic says where it was in the lines after its first.
            Failed::Stop => Some(format!(
                "{name} stopped {STOPS} times showing this: {}",
                why.lines().next().unwrap_or_default()
            )),
        };
        stopped.given_up.clone()
    })
}

/// Why `thing` is opened no more, if it is not.
pub(super) fn given_up(thing: &Thing) -> Option<String> {
    STOPPED.with_borrow(|stopped| stopped.get(thing)?.given_up.clone())
}

/// `thing`, if an app stopped on it lately as of the frame clock's `now`: the instance it opens
/// in is its alone.
pub(super) fn apart(thing: Thing, now: Duration) -> Option<Thing> {
    STOPPED.with_borrow_mut(|stopped| {
        stopped.retain(|_, stopped| {
            stopped.given_up.is_some() || now.saturating_sub(stopped.last) < WITHIN
        });
        stopped.contains_key(&thing).then_some(thing)
    })
}

/// The person asked for `thing` again: it may stop an app as often as before.
pub(super) fn try_again(thing: &Thing) {
    STOPPED.with_borrow_mut(|stopped| {
        if let Some(stopped) = stopped.get_mut(thing) {
            stopped.budget.reset();
            stopped.given_up = None;
        }
    });
}
