//! What apps stopped on: each thing shown (`Child::thing`) that an app may have stopped on is
//! opened again in an instance of its own (`apart`), so what stops there again is known to be it,
//! and the app's other editors run on. That is what the app was opening as it stopped, else all it
//! showed (`Embedded::may_have_stopped`): an instance takes some 75 MB, so what is known not to be
//! at fault shares one still. One that stopped too often (`STOPS`) stays closed, its placer showing
//! why (`given_up`), until the person asks for it again (`try_again`). So does what they ended the
//! app of (`ended`). Either is forgotten `WITHIN` after once no place shows it: a tab not in front
//! has none, so one that goes may be back.

use std::{cell::RefCell, rc::Rc, time::Duration};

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
    /// When an app stopped on it last, or the person ended one or asked for it again.
    last: Duration,
    /// The instance that stopped on it last, if one did: each place showing the thing in it hears
    /// that, and it is one stop.
    instance: Option<u64>,
    /// Why it is opened no more, which every place showing it holds too.
    given_up: Option<Rc<str>>,
}

impl Stopped {
    /// Whether it still counts at the frame clock's `now`: lately, or as long as a place shows
    /// that it is opened no more.
    fn counts(&self, now: Duration) -> bool {
        (self.given_up.as_ref()).is_some_and(|why| Rc::strong_count(why) > 1)
            || now.saturating_sub(self.last) < WITHIN
    }
}

impl Default for Stopped {
    fn default() -> Self {
        Self {
            budget: FailureBudget::new(STOPS, WITHIN),
            last: Duration::ZERO,
            instance: None,
            given_up: None,
        }
    }
}

thread_local! {
    static STOPPED: RefCell<HashMap<Thing, Stopped>> = RefCell::default();
    /// What is opened no more that no place says, for the root to (`take_unsaid`).
    static UNSAID: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The app called `name` in `instance` stopped for `why` as it ran `thing`, at the frame clock's
/// `now`. Answers why `thing` is opened no more, once that happened too often.
pub(super) fn stopped(
    thing: Thing,
    instance: u64,
    name: &str,
    why: &str,
    now: Duration,
) -> Option<Rc<str>> {
    STOPPED.with_borrow_mut(|stopped| {
        let stopped = stopped.entry(thing).or_default();
        if stopped.instance.replace(instance) == Some(instance) {
            return stopped.given_up.clone();
        }
        stopped.last = now;
        stopped.given_up = match stopped.budget.fail(now) {
            Failed::Again => None,
            // A panic says where it was in the lines after its first.
            Failed::Stop => {
                let why = why.lines().next().unwrap_or_default();
                Some(format!("{name} stopped {STOPS} times showing this: {why}").into())
            }
        };
        stopped.given_up.clone()
    })
}

/// What `read` answers of `thing`, if that still counts at the frame clock's `now`: what no longer
/// does is forgotten.
fn recorded<T>(
    thing: &Thing,
    now: Duration,
    read: impl FnOnce(&Stopped) -> Option<T>,
) -> Option<T> {
    STOPPED.with_borrow_mut(|stopped| {
        stopped.retain(|_, stopped| stopped.counts(now));
        read(stopped.get(thing)?)
    })
}

/// Why `thing` is opened no more as of the frame clock's `now`, if it is not.
pub(super) fn given_up(thing: &Thing, now: Duration) -> Option<Rc<str>> {
    recorded(thing, now, |stopped| stopped.given_up.clone())
}

/// `thing`, if an app stopped on it lately as of the frame clock's `now`: the instance it opens
/// in is its alone.
pub(super) fn apart(thing: Thing, now: Duration) -> Option<Thing> {
    recorded(&thing, now, |stopped| stopped.instance)?;
    Some(thing)
}

/// The person asked for `thing` again at the frame clock's `now`: it may stop an app as often as
/// before, alone in its instance still if one stopped on it.
pub(super) fn try_again(thing: &Thing, now: Duration) {
    STOPPED.with_borrow_mut(|stopped| {
        if let Some(stopped) = stopped.get_mut(thing) {
            stopped.budget.reset();
            stopped.given_up = None;
            stopped.last = now;
        }
    });
}

/// The person ended the app called `name` showing `thing`, as of the frame clock's `now`: why it
/// stays closed.
pub(super) fn ended(thing: Thing, name: &str, now: Duration) -> Rc<str> {
    STOPPED.with_borrow_mut(|stopped| {
        let stopped = stopped.entry(thing).or_default();
        stopped.last = now;
        let why = || format!("{name} was ended").into();
        Rc::clone(stopped.given_up.get_or_insert_with(why))
    })
}

/// Has the root say `why`, which no place does.
pub(super) fn tell(why: &str) {
    UNSAID.with_borrow_mut(|unsaid| {
        if !unsaid.iter().any(|said| said == why) {
            unsaid.push(why.to_owned());
        }
    });
    crate::embedded::apps_changed();
}

/// What is opened no more since this was last asked that no place says: a preview, whose place
/// shows its block's label, and a dialog, which closes.
pub fn take_unsaid() -> Vec<String> {
    UNSAID.take()
}
