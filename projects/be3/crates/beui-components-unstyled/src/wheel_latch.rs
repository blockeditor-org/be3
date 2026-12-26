//! The latch of a wheel gesture to the scroll that took it
//! (projects/be3/decisions/beui_wheel_latch_is_unstyled_scrolls.md): the next wheel goes to it, before
//! anything inside it, until `WHEEL_LATCH_TIMEOUT` passes without one, the pointer moves
//! `WHEEL_LATCH_SLOP` from where the last was, or it leaves the scroll. The core's part is
//! `Interactive`'s `takes_wheel`, which a latched scroll sets.

use std::cell::RefCell;
use std::time::Instant;

use beui_view::reactive::*;
use beui_view::types::{Pos2, WHEEL_LATCH_SLOP, WHEEL_LATCH_TIMEOUT};

thread_local! {
    /// The one latch held. One serves every window: a pointer is over one window at a time,
    /// and a scroll lets go once the pointer leaves it, so a latch left in one window never
    /// takes a wheel in another.
    static HELD: RefCell<Option<WheelLatch>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
pub(crate) struct WheelLatch {
    held: Signal<bool>,
    /// Where the pointer was at the last wheel, in the window's points, and when it lets go if no
    /// other comes: `None` while fingers rest.
    at: StoredCell<Option<(Pos2, Option<Instant>)>>,
    timer: Timer,
}

impl PartialEq for WheelLatch {
    fn eq(&self, other: &Self) -> bool {
        self.held == other.held
    }
}

impl WheelLatch {
    /// A scroll's latch, which lets go when the scroll goes.
    pub(crate) fn new() -> Self {
        let held = create_signal(false);
        let at = StoredCell::new(None);
        let timer = create_timer(move || {
            let_go(held, at);
            forget(held);
            None
        });
        let latch = Self { held, at, timer };
        on_cleanup(move || {
            latch.timer.stop();
            forget(latch.held);
        });
        latch
    }

    /// Whether a wheel gesture is latched to it, for its `Interactive`'s `takes_wheel`.
    pub(crate) fn takes_wheel(&self) -> ReadSignal<bool> {
        self.held.read_only()
    }

    pub(crate) fn held(&self) -> bool {
        self.held.get_untracked()
    }

    /// It took a wheel at `pos`: the gesture is latched to it, and to no other. While fingers
    /// rest on a touchpad (`held`) it stays latched, so their lift comes to it; from any other
    /// wheel it lets go once none comes for `WHEEL_LATCH_TIMEOUT`.
    pub(crate) fn latch(&self, pos: Pos2, held: bool) {
        let before = HELD.with(|held| held.borrow_mut().replace(*self));
        if let Some(before) = before.filter(|before| before != self) {
            before.let_go();
        }
        if !self.held.get_untracked() {
            self.held.set(true);
        }
        let lapses = (!held).then(|| input_time() + WHEEL_LATCH_TIMEOUT);
        self.at.set(Some((pos, lapses)));
        match held {
            true => self.timer.stop(),
            false => self.timer.restart(WHEEL_LATCH_TIMEOUT),
        }
    }

    /// The pointer moved to `pos` over the scroll: past the slop, or once no wheel came for long
    /// enough though no frame said so yet, the gesture is over.
    pub(crate) fn moved(&self, pos: Pos2) {
        if self.at.get().is_some_and(|(at, lapses)| {
            at.distance(pos) > WHEEL_LATCH_SLOP
                || lapses.is_some_and(|lapses| lapses <= input_time())
        }) {
            self.let_go();
        }
    }

    pub(crate) fn let_go(&self) {
        self.timer.stop();
        let_go(self.held, self.at);
        forget(self.held);
    }
}

/// The latch whose `held` this is holds no longer.
fn forget(latch: Signal<bool>) {
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        if held.as_ref().is_some_and(|held| held.held == latch) {
            *held = None;
        }
    });
}

fn let_go(held: Signal<bool>, at: StoredCell<Option<(Pos2, Option<Instant>)>>) {
    at.set(None);
    if held.get_untracked() {
        held.set(false);
    }
}
