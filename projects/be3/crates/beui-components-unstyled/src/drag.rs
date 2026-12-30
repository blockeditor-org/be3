//! Dragging a node: the one recogniser of drags, over the presses the core hands the
//! `Interactive` that takes them (projects/be3/decisions/beui_drags_are_recognised_in_unstyled.md).

use be_lib_motion::Velocity;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use beui_view::reactive::*;
use beui_view::types::{
    DRAG_THRESHOLD, PointerButton, PointerId, PointerInput, PointerPress, PointerStage, Pos2,
    Presses, TOUCH_DRAG_THRESHOLD, Vec2,
};

use crate::Press;

/// How often a repeating drag held still hears its place again: every 16 ms of the frame clock,
/// about a frame at 60 Hz.
const REPEAT: Duration = Duration::from_millis(16);

/// How a drag ended: where, how fast the pointer was moving (points a second, a fling), and
/// whether it was called off (a cancel: another took the finger, or a second finger came).
#[derive(Clone, Copy, Debug)]
pub struct DragEnd {
    pub press: PointerPress,
    pub velocity: Vec2,
    pub cancelled: bool,
}

/// What a node does when it is dragged, handed to its `Interactive` as `presses` and
/// `on_pointer` (and `every_sample`, from `Drag::every_sample`):
///
/// ```ignore
/// let drag = Drag::new().on_drag(move |press: PointerPress| moved.set(press.pos));
/// view! { <Interactive presses={drag.presses()} on_pointer={drag.on_pointer()} /> }
/// ```
///
/// A press drags once it has moved `DRAG_THRESHOLD` from where it went down (a mouse or a pen)
/// or `TOUCH_DRAG_THRESHOLD` (a finger, which by then has settled on an axis: a node that does
/// not take it hears a cancel instead), first at the move that crossed it, then at every move;
/// with `every_sample` from the first move, so a short pen stroke keeps every point. A finger
/// held still on a node whose claim holds (`FingerClaim::held`) is its: `on_held` hears it, and
/// it drags once it has moved the same threshold on from there, whichever way. With `repeat`, a
/// drag held still hears its last place again each frame (autoscroll at an edge). `on_drag_end`
/// hears it end, with its velocity. The node's presses (a click, a secondary press) go to the
/// `Press` handed to `press`.
#[derive(Clone, Copy)]
pub struct Drag {
    pub(crate) on_drag: Callback<PointerPress>,
    pub(crate) on_drag_end: Callback<DragEnd>,
    pub(crate) on_held: Callback<PointerPress>,
    pub(crate) every_sample: Prop<bool>,
    pub(crate) repeat: Prop<bool>,
    pub(crate) press: Press,
}

/// The press being dragged.
struct Track {
    pointer: PointerId,
    origin: Pos2,
    last: PointerPress,
    dragging: bool,
    /// A finger held still as a secondary press: nothing more of it drags.
    stopped: bool,
    /// When, on the frame clock, the press last moved.
    moved_at: std::time::Instant,
    velocity: Velocity,
}

impl Default for Drag {
    fn default() -> Self {
        Self {
            on_drag: Callback::empty(),
            on_drag_end: Callback::empty(),
            on_held: Callback::empty(),
            every_sample: Prop::Static(false),
            repeat: Prop::Static(false),
            press: Press::default(),
        }
    }
}

impl Drag {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_drag<M>(self, on_drag: impl IntoPropValue<Callback<PointerPress>, M>) -> Self {
        Self {
            on_drag: on_drag.into_prop_value(),
            ..self
        }
    }

    pub fn on_drag_end<M>(self, on_drag_end: impl IntoPropValue<Callback<DragEnd>, M>) -> Self {
        Self {
            on_drag_end: on_drag_end.into_prop_value(),
            ..self
        }
    }

    /// Hears a finger held still on a node whose claim holds, after which it is the node's.
    pub fn on_held<M>(self, on_held: impl IntoPropValue<Callback<PointerPress>, M>) -> Self {
        Self {
            on_held: on_held.into_prop_value(),
            ..self
        }
    }

    /// Drags from the first move, short of the threshold: give the `Interactive` the same
    /// `every_sample`, so it hears every sample.
    pub fn every_sample<M>(self, every_sample: impl IntoPropValue<Prop<bool>, M>) -> Self {
        Self {
            every_sample: every_sample.into_prop_value(),
            ..self
        }
    }

    /// Hears a drag held still again each frame.
    pub fn repeat<M>(self, repeat: impl IntoPropValue<Prop<bool>, M>) -> Self {
        Self {
            repeat: repeat.into_prop_value(),
            ..self
        }
    }

    /// What the node does when it is pressed, beside dragging.
    pub fn press(self, press: Press) -> Self {
        Self { press, ..self }
    }

    /// The presses the node takes: primary ones, and those its `Press` takes.
    pub fn presses(&self) -> Presses {
        Presses::PRIMARY.and(self.press.presses())
    }

    /// Whether the node drags from the first sample, for its `Interactive`'s `every_sample`.
    pub fn samples_every_move(&self) -> Prop<bool> {
        self.every_sample
    }

    /// The node's `on_pointer`: recognises the drags of the presses it owns, and hands every
    /// input to its `Press` too, which recognises the presses and listens to the rest.
    pub fn on_pointer(self) -> Callback<PointerInput, bool> {
        let pressed = self.press.on_pointer();
        let track: Rc<RefCell<Option<Track>>> = Rc::default();
        let repeats = self.repeat;
        // Runs only while a drag is under way and `repeat` holds, so a drag that does not
        // repeat wakes nothing.
        let repeating = create_signal(false);
        let can_repeat = (!matches!(repeats, Prop::Static(false))).then(|| {
            let track = Rc::clone(&track);
            let timer = create_timer(move || {
                let press = {
                    let track = track.borrow();
                    let track = track.as_ref().filter(|track| track.dragging)?;
                    let still = now().saturating_duration_since(track.moved_at) >= REPEAT;
                    still.then_some(track.last)
                };
                if let Some(press) = press {
                    self.on_drag.call(PointerPress {
                        time: now(),
                        ..press
                    });
                }
                Some(REPEAT)
            });
            create_effect(move || match repeating.get() && repeats.get() {
                true => timer.start(REPEAT),
                false => timer.stop(),
            });
        });
        let drag_on = move |on: bool| {
            if can_repeat.is_some() && repeating.get_untracked() != on {
                repeating.set(on);
            }
        };
        Callback::new(move |input: PointerInput| {
            let Some(press) = input.press else {
                return pressed.call(input);
            };
            let primary = input.button == Some(PointerButton::Primary);
            match input.stage {
                PointerStage::Down if primary => {
                    *track.borrow_mut() = Some(Track {
                        pointer: input.pointer,
                        origin: input.pos,
                        last: press,
                        dragging: false,
                        stopped: false,
                        moved_at: input_time(),
                        velocity: Velocity::new(input.time, input.pos),
                    });
                    pressed.call(input)
                }
                PointerStage::Move => {
                    pressed.call(input);
                    let dragged = {
                        let mut held = track.borrow_mut();
                        let Some(track) = held
                            .as_mut()
                            .filter(|track| track.pointer == input.pointer && !track.stopped)
                        else {
                            return false;
                        };
                        track.velocity.sample(input.time, input.pos);
                        track.moved_at = input_time();
                        track.last = press;
                        let threshold = match input.pointer.is_touch() {
                            true => TOUCH_DRAG_THRESHOLD,
                            false => DRAG_THRESHOLD,
                        };
                        track.dragging |=
                            input.strayed || (input.pos - track.origin).length() >= threshold;
                        (
                            track.dragging,
                            track.dragging || self.every_sample.get_untracked(),
                        )
                    };
                    let (dragging, drags) = dragged;
                    if drags {
                        self.on_drag.call(press);
                        if dragging {
                            drag_on(true);
                        }
                    }
                    dragging
                }
                PointerStage::Held => {
                    let kept = input.button == Some(PointerButton::Primary);
                    if let Some(track) = track
                        .borrow_mut()
                        .as_mut()
                        .filter(|track| track.pointer == input.pointer)
                    {
                        // A hold taken as a secondary press ends the press with a cancel before
                        // it comes, on both cores; `stopped` keeps a core that does not from
                        // dragging on after it. One kept drags once it moves on from here.
                        track.origin = input.pos;
                        track.stopped = !kept;
                    }
                    if kept {
                        self.on_held.call(press);
                    }
                    pressed.call(input)
                }
                PointerStage::Up | PointerStage::Cancel => {
                    let ended = track
                        .borrow_mut()
                        .take_if(|track| track.pointer == input.pointer);
                    drag_on(false);
                    if let Some(mut ended) = ended.filter(|ended| ended.dragging && !ended.stopped)
                    {
                        let cancelled = input.stage == PointerStage::Cancel;
                        if !cancelled && ended.last.pos != press.pos {
                            ended.velocity.sample(input.time, input.pos);
                            self.on_drag.call(press);
                        }
                        self.on_drag_end.call(DragEnd {
                            press,
                            velocity: ended.velocity.at(input.time),
                            cancelled,
                        });
                    }
                    pressed.call(input)
                }
                PointerStage::Down => pressed.call(input),
            }
        })
    }
}
