//! The press that promotes a child, replayed in it (projects/be3/guides/apps/children.md, Modes), as
//! be-host's `app_view/handoff.rs` replays it: a placer that makes a child active during a press
//! that went down over the child, or within half a second of a click that ended there, hands
//! that press to the child, which hears it from where it went down. A press still held goes on
//! to the child (`Router::hand_down`), its placer hearing it cancelled. A child that takes its
//! placer's frame as it is promoted hears it once it is drawn at its new size, since a press
//! replayed through its old place would land elsewhere in it.

use std::time::Duration;

use be_lib_geometry::{Pos2, Rect};
use be_lib_input_router::Pointer;
use be_lib_layers::{Layer, LayerId};
use be_lib_ui_types::input::{Input, Modifiers, PointerButton, TouchPhase};

use crate::Delivery;

/// How long after a click ended its promotion still replays it.
const LATE: Duration = Duration::from_millis(500);
/// How far, in pixels, a child's layer may differ from the size it was asked for and still be
/// drawn at it.
const SIZE_SLACK: f32 = 1.5;

/// The last primary press in the main window, in its points.
#[derive(Clone, Copy, Debug)]
struct Held {
    pointer: Pointer,
    down: Pos2,
    last: Pos2,
    /// When it ended, by the frame clock.
    ended: Option<Duration>,
    modifiers: Modifiers,
}

/// A press handed to a child not drawn at its new size yet.
#[derive(Debug)]
struct Handing {
    pointer: Pointer,
    layer: LayerId,
    /// The size, in pixels, the child is drawn at once it took what promoted it.
    size: (f32, f32),
    /// For a child handed a view of its own world, the view it last laid out with as it was
    /// promoted: it hears the replay once it laid out with another, the view its new place
    /// hands it, since its world is not where the press went down before.
    laid: Option<Option<Rect>>,
    /// What it is to hear, its positions in the window's points.
    events: Vec<Input>,
    /// Whether the press is still held, so the rest of it is the child's to hear after the
    /// replay; after a click it hears what the router sends it as it comes.
    held: bool,
    modifiers: Modifiers,
    since: Duration,
}

#[derive(Debug, Default)]
pub(crate) struct Handoff {
    held: Option<Held>,
    handing: Option<Handing>,
    /// The frame clock as of the last settle.
    now: Duration,
}

/// The position `input` carries, if any.
fn position(input: &mut Input) -> Option<&mut Pos2> {
    match input {
        Input::PointerMoved(at)
        | Input::PointerButton { pos: at, .. }
        | Input::Touch { pos: at, .. } => Some(at),
        _ => None,
    }
}

/// Whether `input` is `pointer`'s.
fn of(input: &Input, pointer: Pointer) -> bool {
    match (input, pointer) {
        (Input::PointerMoved(_) | Input::PointerButton { .. }, Pointer::Mouse) => true,
        (Input::Touch { id, .. }, Pointer::Touch(held)) => *id == held,
        _ => false,
    }
}

impl Handoff {
    /// Keeps the frame clock, by which a click ended long ago is not replayed.
    pub(crate) fn settled(&mut self, now: Duration) {
        self.now = now;
    }

    /// Lets go of the press it follows, which was cancelled.
    pub(crate) fn let_go(&mut self) {
        self.held = None;
        self.handing = None;
    }

    /// Follows the main window's `input`, in its points, before it is routed.
    pub(crate) fn heard(&mut self, input: &Input, modifiers: Modifiers) {
        match *input {
            Input::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
            } => match pressed {
                true => {
                    // A new press abandons a hand-off still waiting: the clock that would end it
                    // may stand still.
                    self.handing = None;
                    self.held = Some(Held {
                        pointer: Pointer::Mouse,
                        down: pos,
                        last: pos,
                        ended: None,
                        modifiers,
                    });
                }
                false => self.end(Pointer::Mouse, pos),
            },
            Input::PointerMoved(pos) => self.moved(Pointer::Mouse, pos),
            Input::Touch { id, phase, pos, .. } => match phase {
                TouchPhase::Start
                    if self.held.is_none_or(|held| {
                        held.ended.is_some() || held.pointer == Pointer::Mouse
                    }) =>
                {
                    self.handing = None;
                    self.held = Some(Held {
                        pointer: Pointer::Touch(id),
                        down: pos,
                        last: pos,
                        ended: None,
                        modifiers,
                    });
                }
                TouchPhase::Start => {}
                TouchPhase::Move => self.moved(Pointer::Touch(id), pos),
                TouchPhase::End => self.end(Pointer::Touch(id), pos),
                TouchPhase::Cancel => {
                    if self
                        .held
                        .is_some_and(|held| held.pointer == Pointer::Touch(id))
                    {
                        self.held = None;
                    }
                }
            },
            _ => {}
        }
    }

    fn moved(&mut self, pointer: Pointer, at: Pos2) {
        if let Some(held) = self
            .held
            .as_mut()
            .filter(|held| held.pointer == pointer && held.ended.is_none())
        {
            held.last = at;
        }
    }

    fn end(&mut self, pointer: Pointer, at: Pos2) {
        let now = self.now;
        if let Some(held) = self
            .held
            .as_mut()
            .filter(|held| held.pointer == pointer && held.ended.is_none())
        {
            held.last = at;
            held.ended = Some(now);
        }
    }

    /// A child shown on `layer` was promoted where `within` shows it, in the window's points, to
    /// be drawn `size` pixels: the press that went down there is replayed in it. Answers whether
    /// it was, with the pointer still holding it, which goes on to the child.
    /// `laid` is, for a child handed a view of its world, the view it last laid out with.
    pub(crate) fn hand(
        &mut self,
        within: Rect,
        layer: LayerId,
        size: (f32, f32),
        laid: Option<Option<Rect>>,
    ) -> Option<Option<Pointer>> {
        let held = self.held?;
        if !within.contains(held.down)
            || held
                .ended
                .is_some_and(|ended| self.now.saturating_sub(ended) > LATE)
        {
            return None;
        }
        self.held = None;
        let pressed = |pressed: bool, pos: Pos2| match held.pointer {
            Pointer::Touch(id) => Input::Touch {
                id,
                phase: match pressed {
                    true => TouchPhase::Start,
                    false => TouchPhase::End,
                },
                pos,
                force: None,
            },
            _ => Input::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
            },
        };
        // A mouse's button lands where its pointer last moved: it moves there first.
        let mut events = match held.pointer {
            Pointer::Touch(_) => Vec::new(),
            _ => vec![Input::PointerMoved(held.down)],
        };
        events.push(pressed(true, held.down));
        if held.last != held.down {
            events.push(match held.pointer {
                Pointer::Touch(id) => Input::Touch {
                    id,
                    phase: TouchPhase::Move,
                    pos: held.last,
                    force: None,
                },
                _ => Input::PointerMoved(held.last),
            });
        }
        if held.ended.is_some() {
            events.push(pressed(false, held.last));
        }
        self.handing = Some(Handing {
            pointer: held.pointer,
            layer,
            size,
            laid,
            events,
            held: held.ended.is_none(),
            modifiers: held.modifiers,
            since: self.now,
        });
        Some(held.ended.is_none().then_some(held.pointer))
    }

    /// Keeps what the router sends the child a press is handed to until it is drawn at its new
    /// size, behind the replay: answers `delivery` if it is not that.
    pub(crate) fn hold<'a>(
        &mut self,
        delivery: Delivery,
        layer: impl Fn(LayerId) -> Option<&'a Layer>,
    ) -> Option<Delivery> {
        let Some(handing) = self.handing.as_mut() else {
            return Some(delivery);
        };
        if !handing.held
            || delivery.target != handing.layer
            || !of(&delivery.input, handing.pointer)
        {
            return Some(delivery);
        }
        let Some(shown) = layer(handing.layer) else {
            return Some(delivery);
        };
        let mut input = delivery.input;
        if let Some(at) = position(&mut input) {
            *at = shown.transform.apply(*at);
        }
        handing.events.push(input);
        None
    }

    /// The replay of a press handed to a child, once the child is drawn at the size it took:
    /// what it hears, in its pixels. One not drawn so within half a second is dropped.
    /// `laid` answers the view the editor shown on a layer last laid out with.
    pub(crate) fn replay<'a>(
        &mut self,
        layer: impl Fn(LayerId) -> Option<&'a Layer>,
        laid: impl Fn(LayerId) -> Option<Rect>,
    ) -> Vec<Delivery> {
        let Some(handing) = self.handing.as_ref() else {
            return Vec::new();
        };
        let drawn = layer(handing.layer).filter(|shown| {
            (shown.size.0 as f32 - handing.size.0).abs() <= SIZE_SLACK
                && (shown.size.1 as f32 - handing.size.1).abs() <= SIZE_SLACK
                && handing
                    .laid
                    .is_none_or(|before| laid(handing.layer) != before)
        });
        let Some(shown) = drawn else {
            if self.now.saturating_sub(handing.since) > LATE {
                self.handing = None;
            }
            return Vec::new();
        };
        let Some(handing) = self.handing.take() else {
            return Vec::new();
        };
        handing
            .events
            .into_iter()
            .filter_map(|mut input| {
                if let Some(at) = position(&mut input) {
                    *at = shown.local(*at)?;
                }
                Some(Delivery {
                    target: shown.id,
                    surface: shown.surface,
                    input,
                    time: None,
                    modifiers: handing.modifiers,
                    over: None,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
