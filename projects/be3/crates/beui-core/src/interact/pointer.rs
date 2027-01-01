use std::time::Instant;

use crate::base::interactive::{InteractiveNode, local_in, press_at};
use crate::base::overlay::OverlayNode;
use crate::context::Context;
use crate::document::{Acted, Document};
use crate::input::LONG_PRESS_DELAY;
use crate::node::{NodeOf, Rects};
use beui_types::Direction;
use beui_types::KeepsUp;
use beui_types::NodeId;
use beui_types::WindowId;
use beui_types::{
    DRAG_THRESHOLD, PointerEvent, PointerId, PointerInput, PointerPhase, PointerPress,
    PointerSample, PointerStage, ScrollGesture, TOUCH_DRAG_THRESHOLD, Tapping, TouchpadGesture,
    WheelInput, ZoomGesture,
};
use beui_types::{FingerMoves, settle_finger, settle_on};
use beui_types::{Modifiers, Pen, PointerButton, TouchId};
use beui_types::{Pos2, Rect, Vec2, vec2};

use super::forward;
use super::grab;
use super::hit::{self, Hit, interactive};
use crate::current::with_document;
use be_lib_input_router::Phase;

#[derive(Default)]
pub struct Pointers {
    sessions: Vec<Session>,
    hovered: Vec<NodeId>,
    hovered_at: Option<(WindowId, Pos2)>,
    wheel_held: bool,
    /// Each window's fingers, as a gesture is only ever the fingers of one window.
    fingers: Vec<(WindowId, Fingers)>,
    /// The window whose fingers tapped this frame, if one's did, and how many.
    finger_tap: Option<(WindowId, usize)>,
    kept_off: Vec<TouchId>,
    /// The windows a finger was kept off in this frame.
    refused: Vec<WindowId>,
    /// The owners of the last primary press, and how many clicks it was of each: a press counts
    /// again only for who heard the last.
    clicked: Vec<(NodeId, u32)>,
    pub(crate) grabber: Option<NodeId>,
    pub(crate) grabbed: Option<NodeId>,
    /// Where the pointer was last told to the grabber, in the points of the grabber's window.
    pub(crate) grabbed_at: Option<Pos2>,
    after_input: Vec<Box<dyn FnOnce()>>,
    hits: Vec<(WindowId, Pos2, bool, Hit)>,
    current: usize,
    pub(crate) routed: Vec<Routed>,
    pub(crate) shift: Vec2,
    pub(crate) space: bool,
}

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Routed {
    pub sink: Option<NodeId>,
    pub over: Option<NodeId>,
}

impl Pointers {
    pub(crate) fn forget_hits(&mut self) {
        self.hits.clear();
    }

    /// Whether a pointer is down.
    pub(crate) fn pressed(&self) -> bool {
        !self.sessions.is_empty()
    }

    /// Whether a press or a grab under way is one of a node `within` takes.
    pub(crate) fn holds(&self, within: &mut dyn FnMut(NodeId) -> bool) -> bool {
        self.sessions
            .iter()
            .filter(|session| !session.cancelled)
            .flat_map(|session| session.owners.iter().chain(&session.drag_target))
            .chain(&self.grabber)
            .any(|node| within(*node))
    }

    fn route(&mut self, sink: Option<NodeId>) {
        if let Some(routed) = self.routed.get_mut(self.current) {
            routed.sink = sink;
        }
    }

    fn touches(&self, window: WindowId) -> impl Iterator<Item = (TouchId, Pos2, Pos2)> + '_ {
        self.sessions
            .iter()
            .filter(move |session| session.window == window)
            .filter_map(|session| match session.pointer {
                PointerId::Touch(id) => Some((
                    id,
                    session.pos - session.shift,
                    session.origin - session.shift,
                )),
                PointerId::Mouse
                | PointerId::Pen
                | PointerId::Keyboard
                | PointerId::Relayed
                | PointerId::Arriving => None,
            })
    }

    fn fingers(&mut self, window: WindowId) -> &mut Fingers {
        let index = match self.fingers.iter().position(|(held, _)| *held == window) {
            Some(index) => index,
            None => {
                self.fingers.push((window, Fingers::default()));
                self.fingers.len() - 1
            }
        };
        &mut self.fingers[index].1
    }

    /// The window a pointer's session began in, if it is held.
    fn window_of(&self, pointer: PointerId) -> Option<WindowId> {
        self.sessions
            .iter()
            .find(|session| session.pointer == pointer)
            .map(|session| session.window)
    }
}

impl Document {
    pub fn after_input(&mut self, after: impl FnOnce() + 'static) {
        self.pointers.after_input.push(Box::new(after));
    }

    /// Whether several fingers tapped together in the input being handled.
    pub fn fingers_tapped(&self) -> bool {
        self.pointers.finger_tap.is_some()
    }
}

pub(crate) fn hit(
    doc: &mut Document,
    rects: &Rects,
    window: WindowId,
    pos: Pos2,
    touch: bool,
) -> Hit {
    let cached = doc
        .pointers
        .hits
        .iter()
        .find(|(held, at, reach, _)| *held == window && *at == pos && *reach == touch);
    if let Some((_, _, _, hit)) = cached {
        return hit.clone();
    }
    let found = hit::hit(doc, rects, window, pos, touch);
    doc.pointers.hits.push((window, pos, touch, found.clone()));
    found
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Kind {
    finger: bool,
    reaches: bool,
    settles: bool,
    buttons: bool,
    shows_cursor: bool,
}

impl Kind {
    const MOUSE: Kind = Kind {
        finger: false,
        reaches: false,
        settles: false,
        buttons: true,
        shows_cursor: true,
    };

    const FINGER: Kind = Kind {
        finger: true,
        reaches: true,
        settles: true,
        buttons: false,
        shows_cursor: false,
    };

    fn of(pointer: PointerId) -> Kind {
        match pointer {
            PointerId::Mouse
            | PointerId::Pen
            | PointerId::Keyboard
            | PointerId::Relayed
            | PointerId::Arriving => Kind::MOUSE,
            PointerId::Touch(_) => Kind::FINGER,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Press,
    Secondary,
    Middle,
    Finger,
    Other,
}

struct Session {
    pointer: PointerId,
    /// The window the press began in, whose points `origin`, `pos` and `predicted` are in wherever
    /// the pointer goes.
    window: WindowId,
    /// The window the pointer is over, and where in that one's points: what carries find their
    /// places by.
    over: (WindowId, Pos2),
    /// Whether it was ever over a window that cannot be related to `window` (`moves_to`).
    strayed: bool,
    kind: Kind,
    button: PointerButton,
    role: Role,
    origin: Pos2,
    pos: Pos2,
    shift: Vec2,
    path: Vec<NodeId>,
    owners: Vec<NodeId>,
    listeners: Vec<NodeId>,
    claimed: bool,
    /// What the press gives the focus to: `None` leaves it where it is.
    focus: Option<Option<NodeId>>,
    pressed_focus: Option<NodeId>,
    modifiers: Modifiers,
    clicks: u32,
    /// How many clicks the press is of each of its owners.
    clicked: Vec<(NodeId, u32)>,
    pen: Option<Pen>,
    predicted: Option<Pos2>,
    time: Instant,
    dragged: bool,
    /// Whether an owner took it as a finger held still, and not on a caret's handle.
    held: bool,
    axis: Option<Direction>,
    drag_target: Option<NodeId>,
    cancelled: bool,
    long_press: Option<Instant>,
    last_drag: Option<Pos2>,
    outside: Option<(Vec<NodeOf<OverlayNode>>, Vec<NodeOf<OverlayNode>>)>,
}

impl Session {
    /// Takes in where `event` has the pointer, and answers that in the points of the window the
    /// press began in: where it was, while it is over a window that cannot be related to that one,
    /// which is to have moved further than any threshold.
    fn moves_to(&mut self, ctx: &Context, event: &PointerEvent) -> Pos2 {
        let (window, pos) = event.under();
        self.over = (window, pos + self.shift);
        let Some(here) = ctx.windows().point(event.pos, event.window, self.window) else {
            if !std::mem::replace(&mut self.strayed, true) {
                self.last_drag = None;
            }
            self.dragged = true;
            self.long_press = None;
            return self.pos;
        };
        here + self.shift
    }

    fn drag_point(&self, modifiers: Modifiers) -> beui_types::drag::DragPoint {
        let (window, pos) = self.over;
        beui_types::drag::DragPoint::at(pos, modifiers)
            .in_window(window)
            .by(self.pointer)
    }

    fn press(&self, owner: NodeId, (rect, scale): (Rect, f32), pos: Pos2) -> PointerPress {
        let clicked = self.clicked.iter().find(|(id, _)| *id == owner);
        PointerPress {
            window: self.window,
            pen: self.pen,
            predicted: self.predicted,
            pointer: self.pointer,
            ..press_at(
                rect,
                scale,
                pos,
                clicked.map_or(self.clicks, |(_, clicks)| *clicks),
                self.modifiers,
                self.kind.finger,
                self.time,
            )
        }
    }

    fn input(&self, rects: &Rects, id: NodeId, stage: PointerStage, pos: Pos2) -> PointerInput {
        let button = match self.role {
            Role::Middle => PointerButton::Middle,
            _ => self.button,
        };
        PointerInput {
            strayed: self.strayed,
            ..input_at(
                rects,
                id,
                self.pointer,
                Some(button),
                stage,
                pos - self.shift,
                self.modifiers,
                self.time,
            )
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn input_at(
    rects: &Rects,
    id: NodeId,
    pointer: PointerId,
    button: Option<PointerButton>,
    stage: PointerStage,
    pos: Pos2,
    modifiers: Modifiers,
    time: Instant,
) -> PointerInput {
    let (local, size, scale) = rects
        .scaled(&id)
        .map_or((pos, Vec2::ZERO, 1.0), |(rect, scale)| {
            (local_in(rect, scale, pos), rect.size() / scale, scale)
        });
    PointerInput {
        pointer,
        button,
        stage,
        pos,
        local,
        size,
        scale,
        strayed: false,
        inside: over(rects, id, pos),
        modifiers,
        time,
        settles: None,
        unclaimed: false,
        press: None,
    }
}

fn hear(doc: &mut Document, id: NodeId, input: PointerInput) -> bool {
    if doc.pointers.grabbed == Some(id) {
        return false;
    }
    let Some(on_pointer) = interactive(doc, id).map(|node| node.on_pointer) else {
        return false;
    };
    !on_pointer.is_empty() && doc.lend(|| on_pointer.call(input))
}

fn listeners(doc: &Document, path: &[NodeId]) -> Vec<NodeId> {
    path.iter()
        .copied()
        .filter(|id| interactive(doc, *id).is_some_and(InteractiveNode::hears_pointers))
        .collect()
}

fn tell(doc: &mut Document, rects: &Rects, session: &Session, stage: PointerStage, pos: Pos2) {
    for id in session.listeners.clone() {
        hear(doc, id, session.input(rects, id, stage, pos));
    }
}

/// Hands `id` its press's sample at `pos`, when it owns the press and hears it
/// (`InteractiveNode::hears_presses`, projects/be3/decisions/beui_presses_are_declared_and_press_recognises_them.md):
/// `inside` says whether the press is over it in the window it began in. Answers what it does.
fn own(
    doc: &mut Document,
    rects: &Rects,
    session: &Session,
    id: NodeId,
    stage: PointerStage,
    pos: Pos2,
) -> bool {
    let hears =
        match session.role {
            Role::Press => interactive(doc, id).is_some_and(InteractiveNode::hears_presses),
            Role::Secondary => interactive(doc, id)
                .is_some_and(|node| node.presses.secondary && node.hears_pointers()),
            Role::Middle => interactive(doc, id)
                .is_some_and(|node| node.presses.middle && node.hears_pointers()),
            Role::Finger | Role::Other => false,
        };
    let Some(rect) = rect_of(doc, rects, id).filter(|_| hears) else {
        return false;
    };
    let input = session.input(rects, id, stage, pos);
    hear(
        doc,
        id,
        PointerInput {
            inside: input.inside && session.over.0 == session.window,
            press: Some(session.press(id, rect, pos)),
            ..input
        },
    )
}

#[derive(Default)]
struct Fingers {
    tapping: Tapping,
    since: Option<Instant>,
    hold: Option<Hold>,
}

#[derive(Clone)]
struct Hold {
    finger: TouchId,
    anchor: Pos2,
    listeners: Vec<NodeId>,
    pos: Pos2,
}

pub(crate) struct Frame<'a> {
    ctx: &'a Context,
    rects: &'a Rects,
    /// When the input being handled happened, else the frame's time.
    pub(crate) at: Instant,
}

impl<'a> Frame<'a> {
    pub(crate) fn new(ctx: &'a Context, rects: &'a Rects) -> Self {
        Self {
            ctx,
            rects,
            at: ctx.clock().now(),
        }
    }

    /// The frame as it handles what happened at `at`.
    pub(crate) fn at(&self, at: Instant) -> Self {
        Self { at, ..*self }
    }
}

pub(crate) struct Down {
    event: PointerEvent,
    button: PointerButton,
    role: Role,
    hit: Hit,
}

pub(crate) fn begin(doc: &mut Document, frame: &Frame) {
    let count = frame.ctx.input(|input| input.pointer_events.len());
    doc.pointers.routed = vec![Routed::default(); count];
    doc.pointers.hits.clear();
    doc.pointers.finger_tap = None;
    let (left, window, pos) = frame.ctx.input(|input| {
        (
            input.pointer.outside,
            input.pointer.window,
            input.pointer.pos,
        )
    });
    let within = |pos: Pos2| {
        frame
            .ctx
            .windows()
            .size(window)
            .is_some_and(|size| Rect::from_min_size(Pos2::ZERO, size).contains(pos))
    };
    let outside = left && frame.ctx.windows().opens_windows() && !pos.is_some_and(within);
    if let Some(drags) = doc.drags.clone() {
        doc.lend(|| drags.set_outside(outside));
    }
    grab::frame(doc, frame.ctx);
}

pub(crate) fn event(
    doc: &mut Document,
    frame: &Frame,
    index: usize,
    event: PointerEvent,
) -> Option<Down> {
    doc.pointers.current = index;
    let down = pointer_event(doc, frame, event);
    if down.is_none() {
        route_over(doc, frame, index, event);
    }
    down
}

pub(crate) fn finish_down(doc: &mut Document, frame: &Frame, index: usize, down: Down) {
    doc.pointers.current = index;
    let event = down.event;
    press_down(doc, frame, down);
    route_over(doc, frame, index, event);
}

fn route_over(doc: &mut Document, frame: &Frame, index: usize, event: PointerEvent) {
    if doc.pointers.routed[index].sink.is_some() {
        let (window, pos) = event.under();
        let hit = hit(doc, frame.rects, window, pos, false);
        doc.pointers.routed[index].over = hit::sink(doc, frame.rects, &hit.path, pos);
    }
}

pub(crate) fn end_frame(doc: &mut Document, frame: &Frame) {
    if let Some(due) = next_hold(doc) {
        frame
            .ctx
            .request_repaint_after(due.saturating_duration_since(frame.at));
    }
    doc.pointers.hits.clear();
    sample(doc, frame);
    let after_input = std::mem::take(&mut doc.pointers.after_input);
    doc.lend(|| {
        for after in after_input {
            after();
        }
    });
    let mouse = frame
        .ctx
        .input(|input| input.pointer.mouse().map(|pos| (input.pointer.window, pos)));
    hover(doc, frame, mouse);
    if let Some((window, fingers)) = doc.pointers.finger_tap
        && doc.layers().blocking() == 0
    {
        let taps = doc.input.finger_taps(window);
        doc.lend(|| taps.iter().any(|tap| tap(fingers)));
    }
    for window in std::mem::take(&mut doc.pointers.refused) {
        let heard = doc.input.fingers_refused(window);
        doc.lend(|| heard.iter().for_each(|refused| refused()));
    }
    cursor(doc, frame);
    track(doc, frame);
}

fn pointer_event(doc: &mut Document, frame: &Frame, event: PointerEvent) -> Option<Down> {
    doc.pointers.hits.clear();
    doc.pointers.grabbed = None;
    let held = doc.pointers.wheel_held;
    if grab::pointer(doc, frame.rects, &event, held) {
        return None;
    }
    if kept_off(doc, frame, &event) {
        doc.pointers.route(None);
        return None;
    }
    doc.input.keeps_up = match event.phase {
        PointerPhase::Down(_) | PointerPhase::Up(_) => KeepsUp::No,
        PointerPhase::Move if !event.rested && !doc.pointers.sessions.is_empty() => KeepsUp::Held,
        _ => doc.input.keeps_up,
    };
    match event.phase {
        PointerPhase::Down(button) => {
            if event.pointer == PointerId::Pen {
                for (_, fingers) in &mut doc.pointers.fingers {
                    fingers.tapping.spoil();
                }
            }
            return down(doc, frame, event, button);
        }
        PointerPhase::Move => moved(doc, frame, event),
        PointerPhase::Up(button) => up(doc, frame, event, button),
        PointerPhase::Cancel | PointerPhase::Gone => {
            let held = doc.forward.router.cancel(forward::pointer(event.pointer));
            let sink = held.or(doc.forward.hovered());
            doc.pointers.route(sink);
            cancel(doc, frame, event.pointer);
        }
        PointerPhase::ScrollStarted => {
            doc.pointers.wheel_held = true;
            wheel(doc, frame, event, Vec2::ZERO, Vec2::ZERO);
            catch_wheel(doc, frame, event);
        }
        PointerPhase::Scroll { delta, .. } => wheel(doc, frame, event, delta, Vec2::ZERO),
        PointerPhase::ScrollEnded { fling } => {
            let held = std::mem::take(&mut doc.pointers.wheel_held);
            wheel(doc, frame, event, Vec2::ZERO, fling);
            if held && fling == Vec2::ZERO {
                lift_wheel(doc, frame, event);
            }
        }
        PointerPhase::Touchpad(gesture) => {
            let phase = match gesture {
                TouchpadGesture::SwipeBegan(_)
                | TouchpadGesture::PinchBegan(_)
                | TouchpadGesture::HoldBegan(_) => Phase::Began,
                TouchpadGesture::SwipeEnded(_)
                | TouchpadGesture::PinchEnded(_)
                | TouchpadGesture::HoldEnded(_) => Phase::Ended,
                _ => Phase::Moved,
            };
            let found = wheel_sink(doc, frame, event.window, event.pos);
            let sink = forward::gesture(doc, found, event.pos, phase);
            doc.pointers.route(sink);
            if let TouchpadGesture::Pinched { delta, .. } = gesture
                && delta != Vec2::ZERO
            {
                for id in zoomers(doc, frame, &event) {
                    if turn(doc, id, WheelInput::PinchMoved(delta)) {
                        break;
                    }
                }
            }
        }
        PointerPhase::Zoom(factor) => {
            let path = hit(doc, frame.rects, event.window, event.pos, false).path;
            let found = match gesture_claimant(doc, frame.rects, &path, event.pos) {
                Some(_) => None,
                None => wheel_sink(doc, frame, event.window, event.pos),
            };
            let sink = forward::gesture(doc, found, event.pos, Phase::Moved);
            doc.pointers.route(sink);
            for id in zoomers(doc, frame, &event) {
                let (local, size) = local(frame.rects, id, event.pos);
                let zoom = WheelInput::Zoom(ZoomGesture {
                    factor,
                    pos: event.pos,
                    local,
                    size,
                });
                if turn(doc, id, zoom) {
                    break;
                }
            }
        }
    }
    None
}

/// Who a pinch at `event` may zoom, the nearest first.
fn zoomers(doc: &mut Document, frame: &Frame, event: &PointerEvent) -> Vec<NodeId> {
    let path = hit(doc, frame.rects, event.window, event.pos, false).path;
    match gesture_claimant(doc, frame.rects, &path, event.pos) {
        Some(claimant) => vec![claimant],
        None => path,
    }
}

fn kept_off(doc: &mut Document, frame: &Frame, event: &PointerEvent) -> bool {
    let PointerId::Touch(id) = event.pointer else {
        return false;
    };
    let held = doc.pointers.kept_off.contains(&id);
    match event.phase {
        PointerPhase::Down(_) => {
            let off = !frame.ctx.preferences().current().canvas_touch.reaches()
                && find(doc, event.pointer, None).is_none()
                && on_drawing(doc, frame, event.window, event.pos);
            if off && !held {
                doc.pointers.kept_off.push(id);
                doc.pointers.refused.push(event.window);
            }
            off
        }
        PointerPhase::Up(_) | PointerPhase::Cancel | PointerPhase::Gone => {
            doc.pointers.kept_off.retain(|kept| *kept != id);
            held
        }
        _ => held,
    }
}

fn on_drawing(doc: &mut Document, frame: &Frame, window: WindowId, pos: Pos2) -> bool {
    let hit = hit(doc, frame.rects, window, pos, true);
    let at = pos + hit.shift;
    hit.path.iter().any(|id| {
        interactive(doc, *id)
            .zip(frame.rects.visible(id))
            .is_some_and(|_| hit::draws_at(doc, frame.rects, *id, at))
    })
}

fn node_mut(doc: &mut Document, id: NodeId) -> Option<&mut InteractiveNode> {
    if !doc.arena.contains(id) {
        return None;
    }
    doc.arena
        .state_mut(id)
        .as_any_mut()
        .downcast_mut::<InteractiveNode>()
}

fn rect_of(doc: &Document, rects: &Rects, id: NodeId) -> Option<(Rect, f32)> {
    interactive(doc, id)?;
    rects.scaled(&id)
}

fn turn(doc: &mut Document, id: NodeId, wheel: WheelInput) -> bool {
    if doc.pointers.grabbed == Some(id) {
        return false;
    }
    let Some(on_wheel) = interactive(doc, id).map(|node| node.on_wheel) else {
        return false;
    };
    !on_wheel.is_empty() && doc.lend(|| on_wheel.call(wheel))
}

pub(crate) fn local(rects: &Rects, id: NodeId, pos: Pos2) -> (Pos2, Vec2) {
    rects
        .scaled(&id)
        .map_or((pos, Vec2::ZERO), |(rect, scale)| {
            (local_in(rect, scale, pos), rect.size() / scale)
        })
}

fn over(rects: &Rects, id: NodeId, pos: Pos2) -> bool {
    rects
        .visible(&id)
        .is_some_and(|rect| rect.contains_half_open(pos))
}

fn find(doc: &Document, pointer: PointerId, button: Option<PointerButton>) -> Option<usize> {
    doc.pointers.sessions.iter().position(|session| {
        session.pointer == pointer && button.is_none_or(|button| session.button == button)
    })
}

fn down(
    doc: &mut Document,
    frame: &Frame,
    event: PointerEvent,
    button: PointerButton,
) -> Option<Down> {
    if let Some(index) = find(doc, event.pointer, Some(button)) {
        let stale = doc.pointers.sessions.remove(index);
        end(doc, frame, stale, true);
    }
    let kind = Kind::of(event.pointer);
    // A host's router gives such a finger to no surface at all (`WindowRequests::keeps_finger`).
    if kind.finger && finger_kept_in(doc) == Some(event.window) {
        return None;
    }
    doc.set_touched(event.pointer != PointerId::Mouse);
    doc.input.finger_pressed = event.pointer.is_touch();
    doc.input.keys_at_hand = event.pointer == PointerId::Mouse;
    let role = match button {
        _ if kind.finger && primary_touch(doc, event.window).is_some() => Role::Finger,
        PointerButton::Primary => Role::Press,
        PointerButton::Secondary if kind.buttons => Role::Secondary,
        PointerButton::Middle if kind.buttons => Role::Middle,
        _ => Role::Other,
    };
    // What claims the press where the finger is, such as a selection's handle, is under it.
    let reaches = kind.reaches
        && role == Role::Press
        && hit::claimant(
            doc,
            frame.rects,
            event.window,
            event.pos,
            (event.modifiers, button),
        )
        .is_none();
    let hit = hit(doc, frame.rects, event.window, event.pos, reaches);
    // A host over this one may have made the press a middle one already.
    let pans = kind.buttons
        && doc.pointers.space
        && matches!(role, Role::Press | Role::Middle)
        && gesture_claimant(doc, frame.rects, &hit.path, event.pos).is_some();
    let role = match pans {
        true => Role::Middle,
        false => role,
    };
    if pans && doc.input.activation_key == Some(beui_types::Key::Space) {
        // Space was held to pan, not to press what has the focus.
        doc.cancel_focus_activation();
    }
    let down = Down {
        event,
        button,
        role,
        hit,
    };
    if !matches!(role, Role::Press | Role::Secondary) {
        press_down(doc, frame, down);
        return None;
    }
    doc.input.acted = Acted::Pointer(event.pos + down.hit.shift);
    if kind.settles {
        press_down(doc, frame, down);
        return None;
    }
    doc.pressed_outside(
        frame.rects,
        &down.hit.outside,
        &down.hit.triggered,
        event.window,
        event.pos,
        role == Role::Press,
    );
    Some(down)
}

fn press_down(doc: &mut Document, frame: &Frame, down: Down) {
    let Down {
        event,
        button,
        role,
        hit,
    } = down;
    let kind = Kind::of(event.pointer);
    let pos = event.pos + hit.shift;
    let claimant = match role {
        Role::Press | Role::Secondary | Role::Other => hit::claimant(
            doc,
            frame.rects,
            event.window,
            pos,
            (event.modifiers, button),
        ),
        _ => None,
    };
    let panned = match role {
        Role::Middle => gesture_claimant(doc, frame.rects, &hit.path, pos),
        _ => None,
    };
    let found = forward::Catchers {
        sink: match claimant {
            Some(claimant) => interactive(doc, claimant)
                .is_some_and(InteractiveNode::forwards)
                .then_some(claimant),
            None => hit::sink(doc, frame.rects, &hit.path, pos),
        },
        pans: panned.is_some(),
    };
    let sink = doc
        .forward
        .router
        .press(&found, forward::pointer(event.pointer), button, pos);
    doc.pointers.route(sink);
    let mut session = Session {
        pointer: event.pointer,
        window: event.window,
        over: (event.window, pos),
        strayed: false,
        kind,
        button,
        role,
        origin: pos,
        pos,
        shift: hit.shift,
        path: hit.path.clone(),
        owners: Vec::new(),
        listeners: match (role, claimant) {
            _ if hit.blocked => Vec::new(),
            (Role::Middle, _) => Vec::new(),
            (_, Some(claimant)) => listeners(doc, &[claimant]),
            (_, None) => listeners(doc, &hit.path),
        },
        claimed: claimant.is_some(),
        focus: None,
        pressed_focus: None,
        modifiers: event.modifiers,
        clicks: event.clicks,
        clicked: Vec::new(),
        pen: event.pen,
        predicted: None,
        time: event.time,
        dragged: false,
        held: false,
        axis: None,
        drag_target: None,
        cancelled: false,
        long_press: None,
        last_drag: None,
        outside: match kind.settles && role == Role::Press {
            true => Some((hit.outside.clone(), hit.triggered.clone())),
            false => None,
        },
    };
    match role {
        _ if hit.blocked => {}
        Role::Press => press(doc, frame, &mut session, claimant),
        Role::Secondary => secondary(doc, frame, &mut session, claimant),
        Role::Middle => middle(doc, frame, &mut session, &hit, panned),
        Role::Finger | Role::Other => {}
    }
    if role != Role::Middle {
        for id in session.listeners.clone() {
            if hear(
                doc,
                id,
                session.input(frame.rects, id, PointerStage::Down, pos),
            ) {
                session.listeners = vec![id];
                break;
            }
        }
    }
    doc.pointers.sessions.push(session);
    if let PointerId::Touch(id) = event.pointer {
        finger_down(doc, frame, id, event.window, event.pos);
    }
}

fn reached(doc: &Document, rects: &Rects, path: &[NodeId], pos: Pos2) -> (Vec<NodeId>, bool) {
    let mut reached = Vec::new();
    for id in path {
        reached.push(*id);
        let captures = match (interactive(doc, *id), rects.visible(id)) {
            (Some(_), Some(_)) => hit::captures(doc, rects, *id, pos),
            _ => false,
        };
        if captures {
            return (reached, true);
        }
    }
    (reached, false)
}

/// What a press at `pos` on `reached`, innermost first, gives the focus to. Inside a node with
/// `press_focus` off it stays where it is (`None`), unless the press is on something typed into.
fn focus_target(
    doc: &Document,
    rects: &Rects,
    reached: &[NodeId],
    pos: Pos2,
) -> Option<Option<NodeId>> {
    let typed_into = |id: &NodeId| {
        over(rects, *id, pos)
            && interactive(doc, *id).is_some_and(|node| node.press_focus && node.takes_text())
    };
    if reached
        .iter()
        .take_while(|id| !typed_into(id))
        .any(|id| interactive(doc, *id).is_some_and(|node| !node.press_focus))
    {
        return None;
    }
    let target = reached.iter().copied().find(|id| {
        interactive(doc, *id).is_some_and(|node| node.focus.is_some()) && over(rects, *id, pos)
    });
    let yields = target
        .and_then(|id| interactive(doc, id))
        .and_then(|node| node.focus.as_ref())
        .is_some_and(|focus| focus.yields_tab_stop && !focus.tab_stop);
    match yields {
        true => None,
        false => Some(target),
    }
}

/// The nodes of `path`, innermost first, that a press on what is inside them reaches: not those
/// that leave it to the control it is on (`InteractiveNode::leaves_controls`).
fn unless_left(doc: &Document, rects: &Rects, path: &[NodeId], pos: Pos2) -> Vec<NodeId> {
    let mut on_control = false;
    path.iter()
        .copied()
        .filter(|id| {
            let Some(node) = interactive(doc, *id) else {
                return true;
            };
            if node.leaves_controls {
                return !on_control;
            }
            let control = node
                .focus
                .as_ref()
                .is_some_and(|focus| !focus.yields_tab_stop);
            on_control |= control && over(rects, *id, pos);
            true
        })
        .collect()
}

fn press(doc: &mut Document, frame: &Frame, session: &mut Session, claimant: Option<NodeId>) {
    let pos = session.pos;
    let (reached, captured) = match claimant {
        Some(claimant) => (vec![claimant], true),
        None => reached(doc, frame.rects, &session.path, pos),
    };
    session.owners = unless_left(doc, frame.rects, &reached, pos)
        .into_iter()
        .filter(|id| interactive(doc, *id).is_some_and(InteractiveNode::holds_presses))
        .collect();
    let before = std::mem::take(&mut doc.pointers.clicked);
    let clicked = |id: &NodeId| {
        let again = before.iter().find(|(held, _)| held == id);
        let again = again.filter(|_| session.clicks > 1);
        (
            *id,
            again.map_or(1, |(_, clicks)| (clicks + 1).min(session.clicks)),
        )
    };
    session.clicked = session.owners.iter().map(clicked).collect();
    doc.pointers.clicked.clone_from(&session.clicked);
    let target = focus_target(doc, frame.rects, &reached, pos);
    session.focus = match captured {
        true => target.filter(Option::is_some),
        false => target,
    };
    let focused = doc.input().focused();
    doc.set_focus_visible(false);
    for owner in session.owners.clone().into_iter().rev() {
        own(doc, frame.rects, session, owner, PointerStage::Down, pos);
    }
    session.pressed_focus = focused;
    if session.kind.settles {
        session.long_press = Some(frame.at + LONG_PRESS_DELAY);
    } else if doc.input().focused() == focused
        && let Some(target) = session.focus
    {
        doc.press_focus(target);
    }
}

fn secondary(doc: &mut Document, frame: &Frame, session: &mut Session, claimant: Option<NodeId>) {
    let pos = session.pos;
    doc.set_focus_visible(false);
    let owners = match claimant {
        Some(claimant) => vec![claimant],
        None => session
            .path
            .iter()
            .copied()
            .filter(|id| {
                over(frame.rects, *id, pos)
                    && interactive(doc, *id).is_some_and(InteractiveNode::takes_secondary)
            })
            .collect(),
    };
    session.owners.clear();
    for owner in owners {
        session.owners.push(owner);
        if own(doc, frame.rects, session, owner, PointerStage::Down, pos) {
            break;
        }
    }
}

fn middle(
    doc: &mut Document,
    frame: &Frame,
    session: &mut Session,
    hit: &Hit,
    panned: Option<NodeId>,
) {
    let pos = session.pos;
    let takes = |doc: &mut Document, id: NodeId| {
        hear(
            doc,
            id,
            session.input(frame.rects, id, PointerStage::Down, pos),
        )
    };
    let taker = match (panned, hit.embed) {
        (Some(panned), _) => takes(doc, panned).then_some(panned),
        (None, true) => None,
        (None, false) => {
            let mut taker = None;
            for id in session.path.clone() {
                let Some(node) = interactive(doc, id) else {
                    continue;
                };
                let stops = node.stops_middle();
                if takes(doc, id) {
                    taker = Some(id);
                    break;
                }
                if stops {
                    break;
                }
            }
            taker
        }
    };
    session.listeners = taker.into_iter().collect();
    // The innermost node that takes middle presses owns one, as the HTML core stops it there.
    session.owners = unless_left(doc, frame.rects, &session.path, pos)
        .into_iter()
        .find(|id| {
            over(frame.rects, *id, pos)
                && interactive(doc, *id).is_some_and(InteractiveNode::takes_middle)
        })
        .into_iter()
        .collect();
}

fn moved(doc: &mut Document, frame: &Frame, event: PointerEvent) {
    // One at rest over what came beneath it is nothing the person did.
    if !event.rested {
        doc.input.acted = Acted::Pointer(event.pos + doc.pointers.shift);
    }
    let pointer = forward::pointer(event.pointer);
    let found = match doc.forward.router.pressing(pointer) {
        true => None,
        false => {
            let (window, pos) = event.under();
            let hit = hit(doc, frame.rects, window, pos, false);
            hit::sink(doc, frame.rects, &hit.path, pos)
        }
    };
    let at = forward::place(doc, frame.ctx, &event);
    let sink = doc
        .forward
        .router
        .moved(&forward::Catchers::at(found), pointer, at);
    doc.pointers.route(sink);
    if let PointerId::Touch(id) = event.pointer {
        finger_moved(doc, frame, id, &event);
    }
    for index in 0..doc.pointers.sessions.len() {
        if doc.pointers.sessions[index].pointer != event.pointer {
            continue;
        }
        with_session(doc, index, |doc, session| {
            let pos = session.moves_to(frame.ctx, &event);
            session.modifiers = event.modifiers;
            session.pen = event.pen;
            session.predicted = event.predicted.and_then(|predicted| {
                let here = (frame.ctx.windows()).point(predicted, event.window, session.window)?;
                Some(here + session.shift)
            });
            session.time = event.time;
            strays(doc, frame, session);
            follow(doc, frame, session, pos, PointerStage::Move);
        });
    }
}

fn with_session(
    doc: &mut Document,
    index: usize,
    change: impl FnOnce(&mut Document, &mut Session),
) {
    let mut session = doc.pointers.sessions.remove(index);
    change(doc, &mut session);
    doc.pointers.sessions.insert(index, session);
}

/// Ends the press of a finger that strayed (`Session::strayed`) before it was anyone's: nothing
/// says which way it went, so neither a scroll nor a drag can have it. A finger that is an
/// owner's already goes on.
fn strays(doc: &mut Document, frame: &Frame, session: &mut Session) {
    if !session.strayed
        || session.role != Role::Press
        || !session.kind.settles
        || session.axis.is_some()
        || session.claimed
        || session.cancelled
    {
        return;
    }
    for owner in std::mem::take(&mut session.owners).into_iter().rev() {
        cancel_owner(doc, frame.rects, session, owner);
    }
    tell(doc, frame.rects, session, PointerStage::Cancel, session.pos);
    session.listeners.clear();
    session.cancelled = true;
}

fn follow(
    doc: &mut Document,
    frame: &Frame,
    session: &mut Session,
    pos: Pos2,
    stage: PointerStage,
) {
    let settles = match session.role == Role::Press && session.kind.settles {
        true => settle(session, pos),
        false => None,
    };
    offer(doc, frame, session, stage, pos, settles);
    session.pos = pos;
    if session.role == Role::Press && !session.cancelled && session.last_drag != Some(pos) {
        // A press has dragged once it has moved the threshold from where it was pressed (a
        // finger settles at it, above): it presses nothing outside then, and focuses nothing.
        if !session.dragged && !session.kind.settles && past_threshold(session, pos) {
            session.dragged = true;
        }
        session.last_drag = Some(pos);
        if stage == PointerStage::Move {
            for owner in session.owners.clone().into_iter().rev() {
                own(doc, frame.rects, session, owner, PointerStage::Move, pos);
            }
        }
    }
}

/// How far a press moves before it drags: a click's or a tap's jitter is no drag.
fn drag_threshold(kind: Kind) -> f32 {
    match kind.finger {
        true => TOUCH_DRAG_THRESHOLD,
        false => DRAG_THRESHOLD,
    }
}

fn past_threshold(session: &Session, pos: Pos2) -> bool {
    (pos - session.origin).length() >= drag_threshold(session.kind)
}

fn settle(session: &mut Session, pos: Pos2) -> Option<Direction> {
    if session.cancelled || session.axis.is_some() {
        return None;
    }
    if !past_threshold(session, pos) {
        return None;
    }
    let settled = settle_finger(pos - session.origin, 0.0, &[])?;
    session.dragged = true;
    session.long_press = None;
    session.axis = Some(settled.axis);
    Some(settled.axis)
}

fn offer(
    doc: &mut Document,
    frame: &Frame,
    session: &mut Session,
    stage: PointerStage,
    pos: Pos2,
    settles: Option<Direction>,
) {
    let Some(axis) = settles else {
        tell(doc, frame.rects, session, stage, pos);
        return;
    };
    let candidates: Vec<NodeId> = match session.claimed {
        true => session.owners.first().copied().into_iter().collect(),
        false => session.path.clone(),
    };
    let mut heard = Vec::new();
    let mut winner = None;
    for id in candidates {
        if claim_at(doc, frame.rects, id, session.origin).takes(axis) {
            winner = Some(id);
            break;
        }
        if session.listeners.contains(&id) {
            heard.push(id);
            let input = PointerInput {
                settles: Some(axis),
                ..session.input(frame.rects, id, stage, pos)
            };
            if hear(doc, id, input) {
                winner = Some(id);
                break;
            }
        }
    }
    if winner.is_none() {
        winner = heard.iter().copied().find(|id| {
            let input = PointerInput {
                settles: Some(axis),
                unclaimed: true,
                ..session.input(frame.rects, *id, stage, pos)
            };
            hear(doc, *id, input)
        });
    }
    for id in session.listeners.clone() {
        if !heard.contains(&id) {
            hear(doc, id, session.input(frame.rects, id, stage, pos));
        }
    }
    session.drag_target = winner;
    if winner.is_none() || session.claimed {
        return;
    }
    // The owners that do not take the axis where the finger landed lose it.
    let claims: Vec<FingerMoves> = session
        .owners
        .iter()
        .map(|id| claim_at(doc, frame.rects, *id, session.origin))
        .collect();
    let cancelled = settle_on(axis, &claims).cancelled;
    let (kept, lost): (Vec<(usize, NodeId)>, Vec<(usize, NodeId)>) = session
        .owners
        .iter()
        .copied()
        .enumerate()
        .partition(|(index, _)| !cancelled.contains(index));
    let lost: Vec<NodeId> = lost.into_iter().map(|(_, id)| id).collect();
    session.owners = kept.into_iter().map(|(_, id)| id).collect();
    for owner in lost.into_iter().rev() {
        cancel_owner(doc, frame.rects, session, owner);
    }
}

/// The movement `id`'s finger claim takes for a finger that landed at `origin`: none where
/// the claim's area misses it.
fn claim_at(doc: &Document, rects: &Rects, id: NodeId, origin: Pos2) -> FingerMoves {
    interactive(doc, id)
        .filter(|node| hit::covers(doc, rects, id, &node.takes.within, origin))
        .map_or(FingerMoves::None, |node| node.takes.moves)
}

/// Tells `owner` it lost `session`'s press: a cancel through `on_pointer` if it hears its
/// presses.
fn cancel_owner(doc: &mut Document, rects: &Rects, session: &Session, owner: NodeId) {
    own(
        doc,
        rects,
        session,
        owner,
        PointerStage::Cancel,
        session.pos,
    );
}

fn up(doc: &mut Document, frame: &Frame, event: PointerEvent, button: PointerButton) {
    let primary = is_primary(doc, event.pointer);
    let window = doc.pointers.window_of(event.pointer);
    let sink = doc
        .forward
        .router
        .release(forward::pointer(event.pointer), button);
    doc.pointers.route(sink);
    let Some(index) = find(doc, event.pointer, Some(button)) else {
        return;
    };
    let mut session = doc.pointers.sessions.remove(index);
    let pos = session.moves_to(frame.ctx, &event);
    session.predicted = None;
    session.time = event.time;
    strays(doc, frame, &mut session);
    follow(doc, frame, &mut session, pos, PointerStage::Up);
    end(doc, frame, session, false);
    if let (PointerId::Touch(id), Some(window)) = (event.pointer, window) {
        let pos = (frame.ctx.windows()).point(event.pos, event.window, window);
        finger_lifted(doc, frame, id, window, pos, false, primary);
    }
}

fn end(doc: &mut Document, frame: &Frame, mut session: Session, lost: bool) {
    let pos = session.pos;
    let cancelled = lost || session.cancelled;
    match session.role {
        Role::Press => {
            let focused = doc.input().focused();
            let owners = std::mem::take(&mut session.owners);
            if !cancelled
                && doc.dragging()
                && let Some(drags) = doc.drags.clone()
            {
                let modifiers = frame.ctx.input(|input| input.modifiers);
                let point = session.drag_point(modifiers);
                doc.lend(|| drags.track(point, &drag_order));
            }
            // What carried something pressed nothing.
            let carried = doc
                .drags
                .as_ref()
                .is_some_and(|drags| !drags.lifts(session.pointer));
            // Its owners hear the release innermost first, as the browser's click bubbles: an
            // owner inside another (a menu button in a toolbar's grip) is done with the press
            // before the one around it lets go of it.
            if !cancelled {
                for owner in owners.iter() {
                    own(doc, frame.rects, &session, *owner, PointerStage::Up, pos);
                }
            }
            if cancelled {
                for owner in owners.iter().rev() {
                    cancel_owner(doc, frame.rects, &session, *owner);
                }
            }
            if session.kind.settles
                && !cancelled
                && !carried
                && doc.input().focused() == focused
                // The focus stays where it moved since the press began, which presses what it
                // landed on if that is where it is: a view handed the keyboard by a tap focuses
                // its field before the finger lifts.
                && (focused == session.pressed_focus || Some(focused) == session.focus)
                && let Some(target) = session.focus
                // What it pressed may have gone since it went down.
                && target.is_none_or(|target| doc.contains(target))
            {
                match target {
                    _ if !session.dragged => doc.press_focus(target),
                    // Typing starts where a finger was held, dragged on or not.
                    Some(target) if session.held => doc.press_typed(target),
                    _ => {}
                }
            }
            if let Some((outside, triggered)) = session.outside.take()
                && !session.dragged
                && !cancelled
            {
                doc.pressed_outside(
                    frame.rects,
                    &outside,
                    &triggered,
                    session.window,
                    session.origin - session.shift,
                    true,
                );
            }
            if doc.dragging()
                && let Some(drags) = doc.drags.clone()
            {
                doc.lend(|| drags.release(session.pointer, cancelled, &drag_order));
            }
        }
        Role::Secondary => {}
        Role::Middle => {
            if !cancelled {
                for owner in session.owners.iter().rev() {
                    own(doc, frame.rects, &session, *owner, PointerStage::Up, pos);
                }
            }
        }
        Role::Finger | Role::Other => {}
    }
    if lost {
        tell(doc, frame.rects, &session, PointerStage::Cancel, pos);
    }
}

fn cancel(doc: &mut Document, frame: &Frame, pointer: PointerId) {
    let primary = is_primary(doc, pointer);
    let window = doc.pointers.window_of(pointer);
    let mut held = false;
    while let Some(index) = find(doc, pointer, None) {
        let session = doc.pointers.sessions.remove(index);
        end(doc, frame, session, true);
        held = true;
    }
    if let (PointerId::Touch(id), Some(window)) = (pointer, window)
        && held
    {
        finger_lifted(doc, frame, id, window, None, true, primary);
    }
}

fn is_primary(doc: &Document, pointer: PointerId) -> bool {
    doc.pointers.window_of(pointer).is_some_and(|window| {
        primary_touch(doc, window)
            .is_some_and(|index| doc.pointers.sessions[index].pointer == pointer)
    })
}

/// When the next finger held still has been held for the long-press delay.
pub(crate) fn next_hold(doc: &Document) -> Option<Instant> {
    let held = |session: &Session| session.long_press.filter(|_| !session.cancelled);
    doc.pointers.sessions.iter().filter_map(held).min()
}

/// A finger that the frame's events still to come move far enough to drag is held no more, however
/// long it was down: a frame hears only where it last moved, not when it set off.
pub(crate) fn moves_off(doc: &mut Document, frame: &Frame, to_come: &[PointerEvent]) {
    for session in &mut doc.pointers.sessions {
        let mut moves = to_come
            .iter()
            .filter(|event| event.pointer == session.pointer)
            .take_while(|event| event.phase == PointerPhase::Move);
        let mut leaves = |event: &PointerEvent| {
            let here = (frame.ctx.windows()).point(event.pos, event.window, session.window);
            here.is_none_or(|here| past_threshold(session, here))
        };
        if session.long_press.is_some() && moves.any(&mut leaves) {
            session.long_press = None;
        }
    }
}

/// Holds the fingers held still past the long-press delay by the frame's `at`.
pub(crate) fn long_presses(doc: &mut Document, frame: &Frame) {
    let mut fired = Vec::new();
    for (index, session) in doc.pointers.sessions.iter_mut().enumerate() {
        if let Some(due) = session.long_press
            && (session.cancelled || due <= frame.at)
        {
            session.long_press = None;
            if !session.cancelled {
                fired.push(index);
            }
        }
    }
    for index in fired {
        hold(doc, frame, index);
    }
}

/// Whether `id` keeps a finger held still that landed at `origin`: its claim holds there
/// (`FingerClaim::hold`).
fn keeps_hold(doc: &Document, rects: &Rects, id: NodeId, origin: Pos2) -> bool {
    interactive(doc, id).is_some_and(|node| {
        node.takes.hold && hit::covers(doc, rects, id, &node.takes.within, origin)
    })
}

/// A finger held still past the long-press delay
/// (projects/be3/decisions/beui_drags_are_recognised_in_unstyled.md). The innermost owner of the press that
/// keeps a held finger takes it: the others lose the press, which is told as one outside the layers
/// it fell outside of, as no scroll can come of it any more, and it hears `PointerStage::Held`
/// with the primary button, after which every movement of the finger is its. With no such owner,
/// the hold is a secondary press, as a secondary button's is: every owner loses the press, and the
/// nodes under the finger that take secondary presses hear `Held` with the secondary button,
/// innermost first until one answers that it took it.
fn hold(doc: &mut Document, frame: &Frame, index: usize) {
    let session = &doc.pointers.sessions[index];
    let (origin, pos, window) = (session.origin, session.pos, session.window);
    let pressed = origin - session.shift;
    let keeper = session
        .owners
        .iter()
        .copied()
        .find(|owner| keeps_hold(doc, frame.rects, *owner, origin));
    let secondary: Vec<NodeId> = session
        .path
        .iter()
        .copied()
        .filter(|id| {
            over(frame.rects, *id, pos)
                && interactive(doc, *id)
                    .is_some_and(|node| node.presses.secondary && node.hears_pointers())
        })
        .collect();
    if keeper.is_none() && secondary.is_empty() {
        return;
    }
    let on_text = keeper
        .is_some_and(|keeper| !crate::base::text::handle_under(doc, frame.rects, keeper, origin));
    let lost: Vec<NodeId> = session
        .owners
        .iter()
        .copied()
        .filter(|owner| Some(*owner) != keeper)
        .collect();
    {
        let session = &mut doc.pointers.sessions[index];
        session.claimed = true;
        session.owners = keeper.into_iter().collect();
        session.cancelled = keeper.is_none();
        session.held = on_text;
    }
    let outside = doc.pointers.sessions[index].outside.take();
    with_session(doc, index, |doc, session| {
        for owner in lost.into_iter().rev() {
            cancel_owner(doc, frame.rects, session, owner);
        }
    });
    let held = |doc: &mut Document, id: NodeId, button: PointerButton| {
        let Some(rect) = rect_of(doc, frame.rects, id) else {
            return false;
        };
        let session = &doc.pointers.sessions[index];
        let input = PointerInput {
            button: Some(button),
            press: Some(session.press(id, rect, pos)),
            ..session.input(frame.rects, id, PointerStage::Held, pos)
        };
        hear(doc, id, input)
    };
    match keeper {
        Some(keeper) => {
            if let Some((outside, triggered)) = outside {
                doc.pressed_outside(frame.rects, &outside, &triggered, window, pressed, true);
            }
            held(doc, keeper, PointerButton::Primary);
        }
        None => {
            // A hold that is a secondary press reports a press outside as a secondary press does.
            doc.input.acted = Acted::Pointer(pos);
            let hit = hit(doc, frame.rects, window, pos, false);
            doc.pressed_outside(
                frame.rects,
                &hit.outside,
                &hit.triggered,
                window,
                pos,
                false,
            );
            for id in secondary {
                if held(doc, id, PointerButton::Secondary) {
                    break;
                }
            }
        }
    }
}

/// The window a finger's drag began in, while what it drags keeps the finger
/// (`FingerClaim::keeps_finger`).
pub(crate) fn finger_kept_in(doc: &Document) -> Option<WindowId> {
    let mut sessions = doc.pointers.sessions.iter();
    let kept = sessions.find(|session| {
        let taker = session.drag_target.filter(|_| session.kind.finger);
        taker.is_some_and(|taker| {
            interactive(doc, taker).is_some_and(|node| node.takes.keeps_finger())
        })
    });
    kept.map(|session| session.window)
}

/// The finger pressing in `window`, which a second finger there turns into a gesture.
fn primary_touch(doc: &Document, window: WindowId) -> Option<usize> {
    doc.pointers.sessions.iter().position(|session| {
        session.kind.finger && session.role == Role::Press && session.window == window
    })
}

fn finger_down(doc: &mut Document, frame: &Frame, id: TouchId, window: WindowId, pos: Pos2) {
    let count = doc.pointers.touches(window).count();
    let writing = doc.pointers.window_of(PointerId::Pen).is_some();
    let fingers = doc.pointers.fingers(window);
    if count == 1 {
        fingers.tapping = Tapping::default();
        fingers.since = Some(frame.at);
    }
    fingers.tapping.landed(count);
    if writing {
        fingers.tapping.spoil();
    }
    let Some(primary) = primary_touch(doc, window)
        .filter(|index| doc.pointers.sessions[*index].pointer != PointerId::Touch(id))
    else {
        return;
    };
    with_session(doc, primary, |doc, session| {
        cancel_primary(doc, frame, session, id, pos, count == 2);
    });
}

fn cancel_primary(
    doc: &mut Document,
    frame: &Frame,
    session: &mut Session,
    id: TouchId,
    pos: Pos2,
    second: bool,
) {
    let window = session.window;
    let holds = !session.dragged && doc.pointers.fingers(window).hold.is_none() && second;
    if holds {
        let hit = hit(doc, frame.rects, session.window, pos, false);
        let hold = Hold {
            finger: id,
            anchor: session.pos,
            listeners: listeners(doc, &hit.path),
            pos,
        };
        tell_hold(doc, frame.rects, &hold, PointerStage::Down, pos, frame.at);
        doc.pointers.fingers(window).hold = Some(hold);
    }
    let owners = std::mem::take(&mut session.owners);
    for owner in owners.into_iter().rev() {
        cancel_owner(doc, frame.rects, session, owner);
    }
    if !session.cancelled
        && let Some(target) = session.drag_target
    {
        let pos = session.pos;
        hear(
            doc,
            target,
            session.input(frame.rects, target, PointerStage::Cancel, pos),
        );
    }
    session.cancelled = true;
    session.dragged = true;
    session.long_press = None;
    session.drag_target = None;
    // What it carried is put down now, not as it lifts.
    if let Some(drags) = doc.drags.clone() {
        doc.lend(|| drags.release(session.pointer, true, &drag_order));
    }
}

fn tell_hold(
    doc: &mut Document,
    rects: &Rects,
    hold: &Hold,
    stage: PointerStage,
    pos: Pos2,
    time: Instant,
) {
    for id in hold.listeners.clone() {
        let input = input_at(
            rects,
            id,
            PointerId::Touch(hold.finger),
            Some(PointerButton::Secondary),
            stage,
            pos,
            Modifiers::NONE,
            time,
        );
        hear(doc, id, input);
    }
}

fn finger_moved(doc: &mut Document, frame: &Frame, id: TouchId, event: &PointerEvent) {
    let primary = is_primary(doc, PointerId::Touch(id));
    let Some(window) = doc.pointers.window_of(PointerId::Touch(id)) else {
        return;
    };
    let here = (frame.ctx.windows()).point(event.pos, event.window, window);
    let Some((_, _, origin)) = doc
        .pointers
        .touches(window)
        .find(|(finger, _, _)| *finger == id)
    else {
        return;
    };
    let fingers = doc.pointers.fingers(window);
    match here {
        Some(pos) => fingers.tapping.moved(origin, pos),
        None => fingers.tapping.spoil(),
    }
    let mut moved = false;
    let mut dropped = None;
    if let Some(hold) = &mut fingers.hold {
        if hold.finger == id {
            if let Some(pos) = here.filter(|pos| hold.pos != *pos) {
                hold.pos = pos;
                moved = true;
            }
        } else if primary
            && here.is_none_or(|pos| pos.distance(hold.anchor) >= TOUCH_DRAG_THRESHOLD)
        {
            dropped = fingers.hold.take();
        }
    }
    let mut held = doc.pointers.fingers.iter();
    let held = held.find(|(held, _)| moved && *held == window);
    if let Some(hold) = held.and_then(|(_, fingers)| fingers.hold.clone()) {
        let pos = hold.pos;
        tell_hold(doc, frame.rects, &hold, PointerStage::Move, pos, frame.at);
    }
    if let Some(hold) = dropped {
        tell_hold(
            doc,
            frame.rects,
            &hold,
            PointerStage::Cancel,
            hold.pos,
            frame.at,
        );
    }
}

fn finger_lifted(
    doc: &mut Document,
    frame: &Frame,
    id: TouchId,
    window: WindowId,
    pos: Option<Pos2>,
    cancelled: bool,
    primary: bool,
) {
    let held = doc.pointers.touches(window).count();
    let fingers = doc.pointers.fingers(window);
    if cancelled {
        fingers.tapping.spoil();
    }
    if held == 0
        && let Some(since) = fingers.since.take()
        && let Some(tapped) = fingers
            .tapping
            .lifted(frame.at.saturating_duration_since(since))
    {
        doc.pointers.finger_tap = Some((window, tapped));
    }
    let fingers = doc.pointers.fingers(window);
    let lifted = fingers.hold.as_ref().is_some_and(|hold| hold.finger == id);
    let hold = (lifted || primary).then(|| fingers.hold.take()).flatten();
    if held == 0 {
        doc.pointers.fingers.retain(|(held, _)| *held != window);
    }
    let Some(hold) = hold else {
        return;
    };
    match lifted && !cancelled {
        true => {
            let pos = pos.unwrap_or(hold.pos);
            tell_hold(doc, frame.rects, &hold, PointerStage::Up, pos, frame.at);
        }
        false => tell_hold(
            doc,
            frame.rects,
            &hold,
            PointerStage::Cancel,
            hold.pos,
            frame.at,
        ),
    }
}

fn gesture_claimant(doc: &Document, rects: &Rects, path: &[NodeId], pos: Pos2) -> Option<NodeId> {
    path.iter()
        .rev()
        .copied()
        .find(|id| hit::takes_gestures_at(doc, rects, *id, pos))
}

fn wheel(doc: &mut Document, frame: &Frame, event: PointerEvent, delta: Vec2, fling: Vec2) {
    let pos = event.pos;
    let path = hit(doc, frame.rects, event.window, pos, false).path;
    let taker = wheel_taker(doc, &path);
    let pinching = gesture_claimant(doc, frame.rects, &path, pos);
    let phase = match event.phase {
        PointerPhase::ScrollStarted => Phase::Began,
        PointerPhase::ScrollEnded { .. } => Phase::Ended,
        _ => Phase::Moved,
    };
    let (delta, fling) = match event.modifiers.shift && delta.x == 0.0 && fling.x == 0.0 {
        true => (vec2(delta.y, 0.0), vec2(fling.y, 0.0)),
        false => (delta, fling),
    };
    let along = match delta {
        Vec2::ZERO => fling,
        delta => delta,
    };
    let held = doc.pointers.wheel_held;
    let gesture = |id: NodeId, unclaimed: bool| {
        let (local, size) = local(frame.rects, id, pos);
        WheelInput::Scroll(ScrollGesture {
            delta,
            fling,
            pos,
            local,
            size,
            modifiers: event.modifiers,
            held,
            unclaimed,
        })
    };
    // The node a gesture is latched to takes the wheel first. While it takes it, and for the
    // gesture's start and end, which move nothing, nothing under it is forwarded the wheel; a
    // wheel it leaves is forwarded and offered as any other.
    let taken = along != Vec2::ZERO && taker.is_some_and(|id| turn(doc, id, gesture(id, false)));
    let kept = taken || (along == Vec2::ZERO && taker.is_some()) || pinching.is_some();
    let found = match kept {
        true => None,
        false => wheel_sink(doc, frame, event.window, pos),
    };
    let sink = forward::gesture(doc, found, pos, phase);
    doc.pointers.route(sink);
    if along == Vec2::ZERO || taken {
        return;
    }
    let along_path = |doc: &mut Document, unclaimed: bool| {
        for id in path.iter().copied() {
            let node = interactive(doc, id)?;
            let forwards = node.forwards_wheels();
            if turn(doc, id, gesture(id, unclaimed)) {
                return Some(id);
            }
            if forwards {
                return None;
            }
        }
        None
    };
    let _ = pinching
        .filter(|id| turn(doc, *id, gesture(*id, false)))
        .or_else(|| along_path(doc, false))
        .or_else(|| along_path(doc, true));
}

/// The outermost node under the pointer that takes its wheel before anything inside it
/// (`takes_wheel`: a scroll a wheel gesture is latched to,
/// projects/be3/decisions/beui_wheel_latch_is_unstyled_scrolls.md).
fn wheel_taker(doc: &Document, path: &[NodeId]) -> Option<NodeId> {
    path.iter().rev().copied().find(|id| {
        interactive(doc, *id).is_some_and(|node| node.takes_wheel && !node.on_wheel.is_empty())
    })
}

fn still(doc: &mut Document, frame: &Frame, target: NodeId, event: PointerEvent, held: bool) {
    let (local, size) = local(frame.rects, target, event.pos);
    let wheel = WheelInput::Scroll(ScrollGesture {
        delta: Vec2::ZERO,
        fling: Vec2::ZERO,
        pos: event.pos,
        local,
        size,
        modifiers: event.modifiers,
        held,
        unclaimed: false,
    });
    turn(doc, target, wheel);
}

fn catch_wheel(doc: &mut Document, frame: &Frame, event: PointerEvent) {
    // The wheel is the middle button's.
    let turned = (event.modifiers, PointerButton::Middle);
    let Some(target) = hit::claimant(doc, frame.rects, event.window, event.pos, turned)
        .filter(|target| interactive(doc, *target).is_some_and(|node| !node.on_wheel.is_empty()))
    else {
        return;
    };
    still(doc, frame, target, event, true);
}

/// Fingers lifted off a touchpad with no fling: the node that takes the wheel under them hears
/// it let go.
fn lift_wheel(doc: &mut Document, frame: &Frame, event: PointerEvent) {
    let path = hit(doc, frame.rects, event.window, event.pos, false).path;
    if let Some(target) = wheel_taker(doc, &path) {
        still(doc, frame, target, event, false);
    }
}

fn wheel_sink(doc: &mut Document, frame: &Frame, window: WindowId, pos: Pos2) -> Option<NodeId> {
    hit(doc, frame.rects, window, pos, false)
        .path
        .into_iter()
        .find_map(|id| {
            let node = interactive(doc, id)?;
            match (node.forwards_wheels(), node.on_wheel.is_empty()) {
                (true, _) => Some(Some(id)),
                (false, false) => Some(None),
                (false, true) => None,
            }
        })
        .flatten()
}

pub(crate) fn rehover(doc: &mut Document, ctx: &Context, rects: &Rects) -> bool {
    let Some((window, pos)) =
        ctx.input(|input| input.pointer.mouse().map(|pos| (input.pointer.window, pos)))
    else {
        return false;
    };
    let path: Vec<NodeId> = hit::hit(doc, rects, window, pos, false)
        .path
        .into_iter()
        .filter(|id| over(rects, *id, pos))
        .collect();
    if path == doc.pointers.hovered {
        return false;
    }
    doc.pointers.hits.clear();
    hover(doc, &Frame::new(ctx, rects), Some((window, pos)));
    true
}

/// Tells `id` the pointer is over it no more.
fn unhover(doc: &mut Document, id: NodeId) {
    let Some(node) = node_mut(doc, id) else {
        return;
    };
    node.hover_pos = None;
    if node.hovered {
        node.hovered = false;
        let on_change = node.on_hover_change;
        doc.lend(|| on_change.call(false));
    }
    if let Some(node) = node_mut(doc, id)
        && node.pointed
    {
        node.pointed = false;
        let on_change = node.on_pointed_change;
        doc.lend(|| on_change.call(false));
    }
}

/// Takes the pointer off the nodes `leaves` names, until it is looked at again what is under it.
pub(crate) fn leave(doc: &mut Document, leaves: &mut dyn FnMut(&Document, NodeId) -> bool) {
    let hovered = std::mem::take(&mut doc.pointers.hovered);
    let (left, stay): (Vec<_>, Vec<_>) = hovered.into_iter().partition(|id| leaves(doc, *id));
    doc.pointers.hovered = stay;
    for id in left {
        unhover(doc, id);
    }
}

fn hover(doc: &mut Document, frame: &Frame, pointer: Option<(WindowId, Pos2)>) {
    let path: Vec<NodeId> = match pointer {
        Some((window, pos)) => hit(doc, frame.rects, window, pos, false)
            .path
            .into_iter()
            .filter(|id| over(frame.rects, *id, pos))
            .collect(),
        None => Vec::new(),
    };
    let left: Vec<NodeId> = doc
        .pointers
        .hovered
        .iter()
        .copied()
        .filter(|id| !path.contains(id))
        .collect();
    for id in left {
        unhover(doc, id);
    }
    let (rested, pen) = frame
        .ctx
        .input(|input| (input.pointer.rested(), input.pointer.pen()));
    let moved = pointer != doc.pointers.hovered_at && !rested;
    doc.pointers.hovered_at = pointer;
    if let Some((_, pos)) = pointer {
        for id in path.iter().rev() {
            let Some((rect, scale)) = frame.rects.scaled(id) else {
                continue;
            };
            let Some(node) = node_mut(doc, *id) else {
                continue;
            };
            if !node.hovered {
                node.hovered = true;
                let on_change = node.on_hover_change;
                doc.lend(|| on_change.call(true));
            }
            let Some(node) = node_mut(doc, *id) else {
                continue;
            };
            if moved && !node.pointed {
                node.pointed = true;
                let on_change = node.on_pointed_change;
                doc.lend(|| on_change.call(true));
            }
            let Some(node) = node_mut(doc, *id) else {
                continue;
            };
            if node.hover_pos != Some(pos) {
                node.hover_pos = Some(pos);
                let mut press = press_at(
                    rect,
                    scale,
                    pos,
                    0,
                    frame.ctx.input(|input| input.modifiers),
                    false,
                    frame.at,
                );
                if pen.is_some() {
                    press.pen = pen;
                    press.pointer = PointerId::Pen;
                }
                let on_move = node.on_hover_move;
                doc.lend(|| on_move.call(press));
            }
        }
    }
    doc.pointers.hovered = path;
}

fn cursor(doc: &Document, frame: &Frame) {
    let shown = |id: NodeId| {
        let node = interactive(doc, id)?;
        (node.cursor.is_some() || node.cursor_image.is_some()).then_some(node)
    };
    let grabbed = grab::grabber(doc).and_then(shown);
    let held = || {
        doc.pointers
            .sessions
            .iter()
            .filter(|session| session.kind.shows_cursor && session.role == Role::Press)
            .flat_map(|session| session.owners.iter())
            .chain(doc.pointers.hovered.iter())
            .find_map(|id| shown(*id))
    };
    if let Some(node) = grabbed.or_else(held) {
        frame.ctx.cursor().set_icon(node.cursor.unwrap_or_default());
        frame.ctx.cursor().set_image(node.cursor_image.clone());
    }
}

/// Notes where the pointer is now and whether it presses, for `last_pointer`.
fn sample(doc: &mut Document, frame: &Frame) {
    let shift = doc
        .pointers
        .sessions
        .iter()
        .find(|session| session.kind.finger && session.role == Role::Press)
        .map_or(Vec2::ZERO, |session| session.shift);
    doc.pointers.shift = shift;
    let (pointer, window, touch) = frame.ctx.input(|input| {
        (
            input.pointer.pos,
            input.pointer.window,
            input.pointer.from_touch(),
        )
    });
    let Some(pos) = pointer.map(|pos| pos + shift) else {
        return;
    };
    // While a pointer presses, the sample is that press: its place and window with its id,
    // never the place of another pointer's later event.
    let pressing = doc
        .pointers
        .sessions
        .iter()
        .find(|session| session.role == Role::Press)
        .map(|session| (session.over, session.pointer));
    doc.input.last_pointer = Some(match pressing {
        Some(((window, pos), pointer)) => PointerSample {
            pos,
            window,
            touch: matches!(pointer, PointerId::Touch(_)),
            pointer: Some(pointer),
        },
        None => PointerSample {
            pos,
            window,
            touch,
            pointer: None,
        },
    });
}

fn track(doc: &mut Document, frame: &Frame) {
    let Some(drags) = doc.drags.clone() else {
        return;
    };
    let (pointer, window, modifiers) =
        (frame.ctx).input(|input| (input.pointer.pos, input.pointer.window, input.modifiers));
    let Some(pos) = pointer.map(|pos| pos + doc.pointers.shift) else {
        doc.lend(|| drags.stop_edge());
        return;
    };
    // Each pressing pointer re-sends its own drag this frame, at its own place: the board
    // follows only the one that carries. With none pressing, the pointer is the mouse.
    let mut points: Vec<beui_types::drag::DragPoint> = doc
        .pointers
        .sessions
        .iter()
        .filter(|session| session.role == Role::Press)
        .map(|session| session.drag_point(modifiers))
        .collect();
    if points.is_empty() {
        points.push(beui_types::drag::DragPoint::at(pos, modifiers).in_window(window));
    }
    for point in points {
        doc.lend(|| drags.track(point, &drag_order));
    }
}

fn drag_order(node: NodeId) -> (Vec<usize>, WindowId) {
    with_document(|doc| (doc.paint_order(node), doc.window_of(node)))
}
