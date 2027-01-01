//! Pressing a node: the one recogniser of taps, clicks, secondary and middle presses, over the
//! presses the core hands an `Interactive` that takes them
//! (projects/be3/decisions/beui_presses_are_declared_and_press_recognises_them.md).

use beui_view::reactive::*;
use beui_view::types::{
    DRAG_THRESHOLD, PointerButton, PointerId, PointerInput, PointerPress, PointerStage, Pos2,
    Presses, TOUCH_DRAG_THRESHOLD,
};

/// What a node does when it is pressed, handed to its `Interactive` as `presses` and
/// `on_pointer`:
///
/// ```ignore
/// let press = Press::new().on_click(move || opened.set(true));
/// view! { <Interactive presses={press.presses()} on_pointer={press.on_pointer()} /> }
/// ```
///
/// The node takes the presses something here hears. `on_press` hears a primary press go down
/// (after `on_active_change(true)`), `on_click` and `on_click_at` its release over the node (for
/// a finger, one that has not moved past `TOUCH_DRAG_THRESHOLD`), `on_secondary_press` a
/// secondary button or a finger held still, innermost node first until one answers that it
/// took it (a menu opens), and `on_middle_click` a middle button released over
/// it. A node that also listens to pointers hands its listener to `listening`, which hears what
/// the node does not own.
#[derive(Clone, Copy, Default)]
pub struct Press {
    on_press: Callback<PointerPress>,
    on_click: Callback<()>,
    on_click_at: Callback<PointerPress>,
    on_secondary_press: Callback<PointerPress, bool>,
    on_middle_click: Callback<()>,
    on_pressed_change: Callback<bool>,
    on_cancel: Callback<()>,
    listener: Callback<PointerInput, bool>,
    unless_dragged: bool,
}

/// A primary press the node owns, while it is held.
struct Held {
    pointer: PointerId,
    origin: Pos2,
    /// Whether it has moved past the slop, after which a finger's release is no tap.
    moved: bool,
    /// Whether the finger was held still past the long-press delay: its release is no tap.
    held: bool,
}

impl Press {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_press<M>(self, on_press: impl IntoPropValue<Callback<PointerPress>, M>) -> Self {
        Self {
            on_press: on_press.into_prop_value(),
            ..self
        }
    }

    pub fn on_click<M>(self, on_click: impl IntoPropValue<Callback<()>, M>) -> Self {
        Self {
            on_click: on_click.into_prop_value(),
            ..self
        }
    }

    pub fn on_click_at<M>(
        self,
        on_click_at: impl IntoPropValue<Callback<PointerPress>, M>,
    ) -> Self {
        Self {
            on_click_at: on_click_at.into_prop_value(),
            ..self
        }
    }

    pub fn on_secondary_press<M>(
        self,
        on_secondary_press: impl IntoPropValue<Callback<PointerPress, bool>, M>,
    ) -> Self {
        Self {
            on_secondary_press: on_secondary_press.into_prop_value(),
            ..self
        }
    }

    pub fn on_middle_click<M>(self, on_middle_click: impl IntoPropValue<Callback<()>, M>) -> Self {
        Self {
            on_middle_click: on_middle_click.into_prop_value(),
            ..self
        }
    }

    /// Hears whether a primary press holds the node down: `true` as one goes down, before
    /// `on_press`, and `false` as it ends, after its click, or as it is called off.
    pub fn on_pressed_change<M>(
        self,
        on_pressed_change: impl IntoPropValue<Callback<bool>, M>,
    ) -> Self {
        Self {
            on_pressed_change: on_pressed_change.into_prop_value(),
            ..self
        }
    }

    /// Hears a primary press called off before it ended: another took the finger, a second
    /// finger came, the node lost the press to a hold.
    pub fn on_cancel<M>(self, on_cancel: impl IntoPropValue<Callback<()>, M>) -> Self {
        Self {
            on_cancel: on_cancel.into_prop_value(),
            ..self
        }
    }

    /// Makes a mouse or a pen that has moved `DRAG_THRESHOLD` no click, as a finger that moved is
    /// no tap: for what lies in a text that a drag over it selects.
    pub fn unless_dragged(self) -> Self {
        Self {
            unless_dragged: true,
            ..self
        }
    }

    /// What the node hears as a listener, the pointers it does not own (`PointerInput::press`
    /// is none), as `Interactive`'s `on_pointer` would.
    pub fn listening<M>(
        self,
        listener: impl IntoPropValue<Callback<PointerInput, bool>, M>,
    ) -> Self {
        Self {
            listener: listener.into_prop_value(),
            ..self
        }
    }

    fn clicks(&self) -> bool {
        !self.on_click.is_empty() || !self.on_click_at.is_empty()
    }

    /// The presses the node takes: those something here hears.
    pub fn presses(&self) -> Presses {
        Presses {
            primary: !self.on_press.is_empty()
                || self.clicks()
                || !self.on_pressed_change.is_empty()
                || !self.on_cancel.is_empty(),
            secondary: !self.on_secondary_press.is_empty(),
            middle: !self.on_middle_click.is_empty(),
        }
    }

    /// The node's `on_pointer`: recognises the presses it owns and hands the rest to
    /// `listening`.
    pub fn on_pointer(self) -> Callback<PointerInput, bool> {
        let mut held: Vec<Held> = Vec::new();
        Callback::new(move |input: PointerInput| {
            let Some(press) = input.press else {
                return self.listener.call(input);
            };
            match (input.button, input.stage) {
                (Some(PointerButton::Secondary), PointerStage::Down) => {
                    self.on_secondary_press.call(press)
                }
                // A finger held still: a secondary press where the core says so (the secondary
                // button), and in any case no tap when it lifts.
                (Some(button), PointerStage::Held) => {
                    if let Some(held) = held.iter_mut().find(|held| held.pointer == input.pointer) {
                        held.held = true;
                    }
                    button == PointerButton::Secondary && self.on_secondary_press.call(press)
                }
                (Some(PointerButton::Middle), PointerStage::Up) => {
                    if input.inside {
                        self.on_middle_click.call(());
                    }
                    true
                }
                (Some(PointerButton::Primary), PointerStage::Down) => {
                    held.retain(|held| held.pointer != input.pointer);
                    held.push(Held {
                        pointer: input.pointer,
                        origin: input.pos,
                        moved: false,
                        held: false,
                    });
                    self.on_pressed_change.call(true);
                    self.on_press.call(press);
                    // Answering says the release is a click here, so a node around it that
                    // drags leaves the pointer to it (the HTML core).
                    self.clicks()
                }
                (Some(PointerButton::Primary), PointerStage::Move) => {
                    if let Some(held) = held.iter_mut().find(|held| held.pointer == input.pointer) {
                        held.moved |= moved_far(held, input);
                    }
                    false
                }
                (Some(PointerButton::Primary), PointerStage::Up) => {
                    let index = held.iter().position(|held| held.pointer == input.pointer);
                    let moved = index.is_some_and(|index| {
                        let held = held.remove(index);
                        held.moved || held.held || moved_far(&held, input)
                    });
                    // A finger the touch reach brought here taps wherever it lands.
                    let clicked = match input.pointer.is_touch() {
                        true => !moved,
                        false => input.inside && !(self.unless_dragged && moved),
                    };
                    // Clicked before it is let go of, as the core armed it before its press.
                    if clicked {
                        self.on_click.call(());
                        self.on_click_at.call(press);
                    }
                    if index.is_some() {
                        self.on_pressed_change.call(false);
                    }
                    self.clicks()
                }
                (_, PointerStage::Cancel) => {
                    let ended = held.iter().any(|held| held.pointer == input.pointer);
                    held.retain(|held| held.pointer != input.pointer);
                    if ended {
                        self.on_cancel.call(());
                        self.on_pressed_change.call(false);
                    }
                    false
                }
                // No core hands an owner anything else.
                _ => false,
            }
        })
    }
}

/// Whether a pointer has moved far enough from where it went down that a finger's release is no
/// tap; the mouse and a pen click wherever they are released over the node, but where a drag over
/// it does something else (`Press::unless_dragged`).
fn moved_far(held: &Held, input: PointerInput) -> bool {
    let moved = (input.pos - held.origin).length();
    match input.pointer.is_touch() {
        true => input.strayed || moved >= TOUCH_DRAG_THRESHOLD,
        false => moved >= DRAG_THRESHOLD,
    }
}

/// The pressed state of a control a pointer and the keyboard both press: `active` while either
/// holds it down. Answers what each reports to: `Press::on_pressed_change`, and the
/// `Interactive`'s `on_activate_change`.
pub fn pressed_by_either(active: Signal<bool>) -> (Callback<bool>, Callback<bool>) {
    let (pointer, key) = (create_signal(false), create_signal(false));
    let held = move |by: Signal<bool>, on: bool| {
        by.set(on);
        active.set(pointer.get_untracked() || key.get_untracked());
    };
    (
        Callback::new(move |on: bool| held(pointer, on)),
        Callback::new(move |on: bool| held(key, on)),
    )
}
