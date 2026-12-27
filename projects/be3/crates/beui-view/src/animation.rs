use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::core::reactive::{Timer, create_timer, now};
use crate::reactive::{
    Get, HandedOn, Memo, Stored, before_handed_on, create_effect, on_cleanup, store,
};

pub use crate::types::{Easing, Fling, Motion, tween};

/// The motion preference. `Motion::Instant` finishes running animations and completes
/// new ones without scheduling frames, and turns off inertia and rubber-banding; timers
/// that do work (expiry, key repeat, media, clocks) still run, so a delay kept separate
/// from the fade after it still waits.
pub fn motion() -> Motion {
    crate::core::animation::motion()
}

#[derive(Clone, Copy, Debug)]
pub struct AnimationFrame {
    pub now: Instant,
    pub elapsed: Duration,
    pub delta: Duration,
}

struct State {
    active: Cell<bool>,
    running: Rc<Cell<usize>>,
    paused: Option<Memo<bool>>,
    row: Option<HandedOn>,
    generation: Cell<u64>,
    started: Cell<Instant>,
    stepped: Cell<Instant>,
    timer: Cell<Option<Timer>>,
    step: Box<dyn Fn(AnimationFrame) -> bool>,
    finish: Box<dyn Fn()>,
}

/// Owned by the scope that created it, which cancels it (without finishing) when
/// disposed. Starting a running animation keeps its clock; `stop` cancels without
/// completion; `finish` applies the terminal state exactly once.
#[derive(Clone, Copy)]
pub struct Animation(Stored<State>);

impl Animation {
    pub fn start(self) {
        let Some(state) = self.0.try_value() else {
            return;
        };
        if state.active.replace(true) {
            return;
        }
        state.running.set(state.running.get() + 1);
        state.generation.set(state.generation.get().wrapping_add(1));
        state.started.set(now());
        state.stepped.set(now());
        if !motion().animates()
            || state.paused.is_some_and(|paused| paused.get_untracked())
            || state.row.as_ref().is_some_and(HandedOn::under_way)
        {
            self.finish();
            return;
        }
        state.timer.get().unwrap().start(Duration::ZERO);
    }

    pub fn stop(self) {
        self.0.try_with(|state| {
            if state.active.replace(false) {
                state.running.set(state.running.get() - 1);
            }
            state.generation.set(state.generation.get().wrapping_add(1));
            if let Some(timer) = state.timer.get() {
                timer.stop();
            }
        });
    }

    pub fn finish(self) {
        let Some(state) = self.0.try_value() else {
            return;
        };
        if !state.active.get() {
            return;
        }
        self.stop();
        (state.finish)();
    }

    pub fn running(self) -> bool {
        self.0.try_with(|state| state.active.get()).unwrap_or(false)
    }
}

/// The tool for UI motion: `step` runs each frame with an `AnimationFrame` and returns
/// whether another frame is needed; returning false finishes it. It asks for the very next
/// frame, so never use it for motion that never ends (see `create_timer`). Publish
/// animated values through signals. In a row of a `VirtualList` it finishes, as its
/// item's, before the row is handed another, and what that one starts by coming finishes at once.
pub fn create_animation(
    step: impl Fn(AnimationFrame) -> bool + 'static,
    finish: impl Fn() + 'static,
) -> Animation {
    let paused = crate::reactive::paused();
    let state = store(State {
        active: Cell::new(false),
        running: crate::core::animation::running(),
        paused,
        row: HandedOn::around(),
        generation: Cell::new(0),
        started: Cell::new(now()),
        stepped: Cell::new(now()),
        timer: Cell::new(None),
        step: Box::new(step),
        finish: Box::new(finish),
    });
    let animation = Animation(state);
    let timer = create_timer(move || {
        let state = state.value();
        if !state.active.get() {
            return None;
        }
        let generation = state.generation.get();
        let now = now();
        let frame = AnimationFrame {
            now,
            elapsed: now.saturating_duration_since(state.started.get()),
            delta: now.saturating_duration_since(state.stepped.replace(now)),
        };
        let again = (state.step)(frame);
        if state.generation.get() == generation {
            if again {
                state.timer.get().unwrap().start(Duration::ZERO);
            } else {
                animation.finish();
            }
        }
        None
    });
    state.with(|state| state.timer.set(Some(timer)));
    let preference = crate::core::animation::watch_motion();
    create_effect(move || {
        if !preference.get().animates() || paused.is_some_and(|paused| paused.get()) {
            animation.finish();
        }
    });
    before_handed_on(move || animation.finish());
    on_cleanup(move || animation.stop());
    animation
}
