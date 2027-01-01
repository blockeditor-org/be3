pub mod forward;
pub mod grab;
pub mod hit;
pub mod pointer;

use be_lib_stable_hash::HashMap;
use std::rc::Rc;
use std::time::Instant;

use crate::base::overlay::OverlayNode;
use crate::context::Context;
use crate::input::event_times;
use crate::keys::{AtNode, Handler, Placed, Stop};
use beui_types::Event;
use beui_types::{BackGesture, ImeEvent, KeepsUp, Key, KeyChord, KeyPress, Modifiers};
use beui_types::{KeyEvent, KeyInput, KeyPhase, KeyTarget};
use beui_types::{Vec2, WindowId};

use crate::current::{run_in, with_document};
use crate::document::{Acted, Document};
use crate::node::Rects;
use ::beui_reactive::Set as _;
use beui_types::NodeId;

pub const TOUCH_REACH: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fate {
    Taken,
    Program,
    Handled { reveal: bool },
    Unheard,
}

pub fn interact(document: &mut Document, ctx: &Context, rects: &Rects, root: NodeId) {
    let events = ctx.input(|input| input.events.clone());
    let pointer_events = ctx.input(|input| input.pointer_events.clone());
    let frame = pointer::Frame::new(ctx, rects);
    let times = event_times(&events, frame.at);
    let taps = run_in(document, |doc| {
        pointer::begin(doc, &frame);
        taps(doc, &events)
    });
    let mut keep = Vec::with_capacity(events.len());
    let mut pointed = 0;
    for (index, event) in events.iter().enumerate() {
        while pointer_events
            .get(pointed)
            .is_some_and(|pointer_event| pointer_event.source <= index)
        {
            pointer_step(document, &frame, pointed, &pointer_events[pointed..]);
            pointed += 1;
        }
        let tap = taps.contains(&index);
        let at = times[index];
        hold_until(document, &frame, at, &pointer_events[pointed..]);
        if let Event::WindowFocused(window, focused) = event {
            ctx.windows_heard_focus(*window, *focused);
            document.hear_window_reports(ctx);
            keep.push(true);
            continue;
        }
        let kept = match run_in(document, |doc| {
            doc.input_at = Some(at);
            doc.validate_focus();
            key_event(doc, ctx, event)
        }) {
            Ok(kept) => kept,
            Err(fate) => run_in(document, |doc| key_pressed(doc, event, fate, tap)),
        };
        keep.push(kept);
    }
    for index in pointed..pointer_events.len() {
        pointer_step(document, &frame, index, &pointer_events[index..]);
    }
    hold_until(document, &frame, frame.at, &[]);
    run_in(document, |doc| {
        pointer::end_frame(doc, &frame);
        if let Some(internals) = ctx.comps_query() {
            ctx.answer_comps(doc.component_tree().text(doc, internals));
        }
        if let Some(pos) = ctx.hit_query()
            && rects.visible(&root).is_some_and(|rect| rect.contains(pos))
        {
            ctx.answer_hit(hit::describe(doc, rects, pos, ctx.pixels_per_point()));
        }
        doc.validate_focus();
        forward::route(doc, ctx, rects, &events, &keep);
        if ctx.cursor().locked() && !forward::takes_keys(doc) {
            let motion = ctx.input(|input| input.pointer.motion);
            if motion != Vec2::ZERO {
                doc.motion_focused(motion);
            }
        }
        doc.validate_focus();
    });
}

/// Holds the fingers that rested long enough by `at`, before what happened then: a frame may come
/// much later than its input, whose release is no hold's. `to_come` is what the frame has yet to
/// hear of the pointers.
fn hold_until(
    document: &mut Document,
    frame: &pointer::Frame,
    at: Instant,
    to_come: &[beui_types::PointerEvent],
) {
    document.input_at = None;
    if pointer::next_hold(document).is_some_and(|due| due <= at) {
        pointer::moves_off(document, frame, to_come);
        run_in(document, |doc| pointer::long_presses(doc, &frame.at(at)));
    }
}

fn pointer_step(
    document: &mut Document,
    frame: &pointer::Frame,
    index: usize,
    to_come: &[beui_types::PointerEvent],
) {
    let event = to_come[0];
    let at = event.time.min(frame.at);
    hold_until(document, frame, at, to_come);
    let frame = &frame.at(at);
    if let beui_types::PointerPhase::Down(_) | beui_types::PointerPhase::Up(_) = event.phase {
        document.input.pressed_in = Some(document.now());
    }
    let down = run_in(document, |doc| {
        doc.input_at = Some(event.time);
        pointer::event(doc, frame, index, event)
    });
    if let Some(down) = down {
        run_in(document, |doc| {
            pointer::finish_down(doc, frame, index, down)
        });
    }
}

fn key_event(doc: &mut Document, ctx: &Context, event: &Event) -> Result<bool, Fate> {
    if let Some(modifiers) = event
        .modifiers()
        .filter(|_| !matches!(event, Event::PointerButton { .. }))
    {
        let held = doc.input.modifiers.handle();
        doc.lend(|| held.set(modifiers));
    }
    match event {
        Event::Focus(true) => doc.set_keyboard(true),
        Event::FocusVisible(visible) => doc.set_focus_visible(*visible),
        Event::Focus(false) => {
            doc.set_keyboard(false);
            doc.pointers.space = false;
            doc.keys.held.clear();
            doc.cancel_focus_activation();
            if ctx.cursor().locked() {
                doc.update_focus(None);
            }
        }
        Event::PointerUnlocked if ctx.cursor().locked() => doc.update_focus(None),
        Event::Back(gesture) => doc.back(*gesture),
        Event::InterceptedKey { window, press } => {
            from_program(doc, *window, KeyInput::Press(*press));
            return Ok(false);
        }
        Event::InterceptedTap { window, key } => {
            from_program(doc, *window, KeyInput::Tap(*key));
            return Ok(false);
        }
        Event::Key { press, .. } => {
            if press.key == Key::Space && !press.repeat {
                doc.pointers.space = press.pressed;
            }
            if press.pressed {
                doc.input.acted = Acted::Keys;
                doc.input.keeps_up =
                    KeepsUp::of_key(press.key, press.repeat, doc.focus_types());
                doc.input.paste_for = None;
                doc.input.pressed_in = Some(doc.now());
                if !press.key.is_media() {
                    doc.set_touched(false);
                    doc.input.keys_at_hand = true;
                    doc.input.keyboard_held = false;
                }
            }
            let asked = doc.requests().paste_requested();
            let fate = key_press(doc, *press);
            let asks = matches!(fate, Fate::Program | Fate::Unheard)
                || doc.requests().paste_requested() && !asked;
            if asks && pastes(*press) {
                ctx.requests().paste_shortcut(press.modifiers.shift);
            }
            if fate == Fate::Unheard && press.pressed && !press.key.is_modifier() {
                ctx.unheard_key(KeyChord::new(press.key, press.modifiers));
            }
            return Err(fate);
        }
        Event::Text(text) if !forward::takes_keys(doc) => {
            typed(doc);
            doc.text_focused(text);
            doc.reveal_focus();
            return Ok(false);
        }
        // Nothing came of what the document asked for.
        Event::Paste(pasted) if !forward::takes_keys(doc) && pasted.data.is_empty() => {
            doc.input.paste_for = None;
            return Ok(false);
        }
        Event::Paste(pasted) if !forward::takes_keys(doc) => {
            typed(doc);
            doc.paste_focused(pasted.clone());
            doc.reveal_focus();
            return Ok(false);
        }
        Event::Ime(ime) if !forward::takes_keys(doc) => {
            let typing = !matches!(ime, ImeEvent::Enabled | ImeEvent::Disabled);
            if typing {
                typed(doc);
            }
            doc.ime_focused(ime.clone());
            if typing {
                doc.reveal_focus();
            }
        }
        _ => {}
    }
    Ok(true)
}

/// Notes that the person types, which keeps the caret in sight, though not while a key is held.
fn typed(doc: &mut Document) {
    if doc.input.keeps_up == KeepsUp::No && doc.focus_types() {
        doc.input.keeps_up = KeepsUp::Typing;
    }
}

fn pastes(press: KeyPress) -> bool {
    press.pressed && press.key == Key::V && press.modifiers.ctrl && !press.modifiers.alt
}

fn key_pressed(doc: &mut Document, event: &Event, fate: Fate, tap: bool) -> bool {
    let Event::Key { press, text, .. } = event else {
        return true;
    };
    if let Fate::Handled { reveal: true } = fate {
        doc.reveal_focus();
    }
    if let Some(text) = text.as_ref().filter(|_| fate.local()) {
        typed(doc);
        doc.text_focused(text);
        doc.reveal_focus();
    }
    if tap && fate != Fate::Taken {
        let route = route(doc);
        if !route.inhibited {
            let event = event_for(KeyInput::Tap(press.key), &route);
            let grabbed = outer(doc, &route, KeyPhase::Capture);
            let _ = answer(doc, grabbed, event);
        }
    }
    fate == Fate::Program
}

impl Fate {
    fn local(self) -> bool {
        matches!(self, Fate::Handled { .. } | Fate::Unheard)
    }
}

struct Route {
    target: KeyTarget,
    nodes: Vec<NodeId>,
    inhibited: bool,
}

fn route(doc: &Document) -> Route {
    let layers = doc.layers();
    let focused = doc.input.focused.filter(|focused| doc.contains(*focused));
    let program = forward::takes_keys(doc);
    let inhibited = program && forward::shortcuts_inhibited(doc);
    let typing = program || doc.focus_types();
    let start = focused.or_else(|| layers[layers.keyboard()].content);
    let mut nodes = Vec::new();
    let mut current = start;
    while let Some(id) = current {
        if let Some(overlay) = doc.arena.kind_of::<OverlayNode>(id)
            && layers
                .index_of(overlay)
                .is_some_and(|index| layers[index].traps)
        {
            break;
        }
        nodes.push(id);
        if Some(id) == doc.root {
            break;
        }
        current = doc.arena.parent(id);
    }
    Route {
        target: KeyTarget {
            node: focused,
            typing,
            caret: doc.focus_has_caret(),
            program,
        },
        nodes,
        inhibited,
    }
}

fn event_for(input: KeyInput, route: &Route) -> KeyEvent {
    KeyEvent {
        input,
        phase: KeyPhase::Capture,
        target: route.target,
    }
}

fn answer(doc: &mut Document, placed: Vec<Placed>, event: KeyEvent) -> Option<Placed> {
    doc.lend(|| placed.into_iter().find(|placed| placed.handler.call(event)))
}

/// The listeners around the focus path, in a fixed order. Capture: `builtin::grab` (any
/// key ends a pointer grab such as an autoscroll, and Escape is spent doing it), then
/// `KeyAt::Host` and `KeyAt::Window` listeners, then `builtin::cycle` (F6 cycles focus
/// between regions). Bubble: `builtin::dismiss` (Escape closes the top layer), the
/// `Window` then `Host` listeners, then `builtin::defaults` (Tab and Shift+Tab, Escape
/// cancelling focus activation, the browser's Back key). So a component's own listener
/// always gets Escape and Tab before the document's defaults, and an open layer's Escape
/// before any window listener.
fn outer(doc: &Document, route: &Route, phase: KeyPhase) -> Vec<Placed> {
    let own = |handler: fn(KeyEvent) -> bool| Placed {
        handler: Handler::Own(Rc::new(handler)),
        reveal: true,
    };
    let listening = |stop: Stop| match stop == Stop::Window && route.inhibited {
        true => Vec::new(),
        false => doc
            .keys
            .at(stop, phase, &|window| doc.window_in_key_view(window)),
    };
    let mut placed = Vec::new();
    match phase {
        KeyPhase::Capture => {
            placed.push(own(builtin::cancel_drag));
            placed.push(own(builtin::grab));
            placed.extend(listening(Stop::Host));
            placed.extend(listening(Stop::Window));
            if !route.inhibited {
                placed.push(own(builtin::cycle));
            }
        }
        _ => {
            placed.push(own(builtin::dismiss));
            placed.extend(listening(Stop::Window));
            placed.extend(listening(Stop::Host));
            placed.push(own(builtin::defaults));
            for placed in &mut placed {
                placed.reveal = true;
            }
        }
    }
    placed
}

mod builtin {
    use super::{BackGesture, Key, KeyEvent, KeyPhase, cycle_step, forward, grab, with_document};

    pub(super) fn grab(event: KeyEvent) -> bool {
        event.phase != KeyPhase::Held
            && event.press().is_some_and(|press| {
                press.pressed
                    && !press.key.is_modifier()
                    && with_document(grab::end)
                    && press.key == Key::Escape
            })
    }

    pub(super) fn cancel_drag(event: KeyEvent) -> bool {
        event.phase != KeyPhase::Held
            && event.press().is_some_and(|press| {
                press.pressed
                    && press.key == Key::Escape
                    && with_document(|doc| doc.drags.clone()).is_some_and(|drags| drags.cancel())
            })
    }

    pub(super) fn cycle(event: KeyEvent) -> bool {
        let Some(press) = event.press().filter(|press| press.pressed) else {
            return event.held();
        };
        let step = cycle_step(press.modifiers);
        match event.held() {
            true => with_document(|doc| {
                if !(forward::takes_keys(doc) && forward::shortcuts_inhibited(doc)) {
                    forward::cycle_focus(doc, step);
                }
                true
            }),
            false => press.key == Key::F6 && with_document(|doc| forward::cycle_focus(doc, step)),
        }
    }

    pub(super) fn dismiss(event: KeyEvent) -> bool {
        event.press().is_some_and(|press| {
            press.pressed && press.key == Key::Escape && with_document(|doc| doc.report_escape())
        })
    }

    pub(super) fn defaults(event: KeyEvent) -> bool {
        let Some(press) = event.press().filter(|press| press.pressed) else {
            return false;
        };
        let modifiers = press.modifiers;
        with_document(|doc| match press.key {
            Key::Tab if !modifiers.ctrl && !modifiers.alt => {
                match modifiers.shift {
                    true => doc.focus_previous(),
                    false => doc.focus_next(),
                }
                true
            }
            Key::Escape => {
                doc.cancel_focus_activation();
                true
            }
            Key::BrowserBack => {
                doc.back(BackGesture::Invoked);
                true
            }
            _ => false,
        })
    }
}

fn hold(doc: &mut Document, press: KeyPress, handler: Handler, repeats: bool) {
    if press.pressed && !press.repeat {
        doc.keys.held.push((press.key, handler, repeats));
    }
}

fn target_holder(node: NodeId) -> Handler {
    Handler::Own(Rc::new(move |event: KeyEvent| {
        event
            .press()
            .is_some_and(|press| with_document(|doc| doc.target_key(node, press)))
    }))
}

fn key_press(doc: &mut Document, press: KeyPress) -> Fate {
    if let Some(fate) = held_key(doc, press) {
        return fate;
    }
    let route = route(doc);
    let event = event_for(KeyInput::Press(press), &route);
    let grabbed = outer(doc, &route, KeyPhase::Capture);
    if let Some(placed) = answer(doc, grabbed, event) {
        hold(doc, press, placed.handler, true);
        return Fate::Taken;
    }
    if route.target.program {
        return Fate::Program;
    }
    if press.key.is_modifier() || press.key == Key::Unidentified {
        return Fate::Unheard;
    }
    if press.pressed && !press.modifiers.ctrl && !press.modifiers.alt {
        doc.set_focus_visible(true);
    }
    let tree = Tree::gather(doc, &route);
    if let Some(placed) = answer(doc, tree.capture, event) {
        let reveal = placed.reveal;
        hold(doc, press, placed.handler, true);
        return Fate::Handled { reveal };
    }
    if let Some(node) = route.target.node
        && doc.target_key(node, press)
    {
        hold(doc, press, target_holder(node), false);
        return Fate::Handled { reveal: true };
    }
    let bubbled = KeyEvent {
        phase: KeyPhase::Bubble,
        ..event
    };
    let mut bubble = tree.bubble;
    bubble.extend(outer(doc, &route, KeyPhase::Bubble));
    match answer(doc, bubble, bubbled) {
        Some(placed) => {
            let reveal = placed.reveal;
            hold(doc, press, placed.handler, false);
            Fate::Handled { reveal }
        }
        None => Fate::Unheard,
    }
}

fn held_key(doc: &mut Document, press: KeyPress) -> Option<Fate> {
    let at = doc
        .keys
        .held
        .iter()
        .position(|(key, _, _)| *key == press.key)?;
    if press.pressed && !press.repeat {
        doc.keys.held.remove(at);
        return None;
    }
    if press.pressed && !doc.keys.held[at].2 {
        return None;
    }
    let route = route(doc);
    let handler = match press.pressed {
        true => doc.keys.held[at].1.clone(),
        false => doc.keys.held.remove(at).1,
    };
    let event = KeyEvent {
        input: KeyInput::Press(press),
        phase: KeyPhase::Held,
        target: route.target,
    };
    doc.lend(|| handler.call(event));
    Some(Fate::Taken)
}

struct Tree {
    capture: Vec<Placed>,
    bubble: Vec<Placed>,
}

impl Tree {
    fn gather(doc: &Document, route: &Route) -> Self {
        let mut capture = doc.keys.placed(KeyPhase::Capture, doc.root);
        let mut bubble = doc.keys.placed(KeyPhase::Bubble, doc.root);
        let focused = route
            .target
            .node
            .is_some_and(|node| route.nodes.first() == Some(&node));
        if !focused {
            let within = scattered(doc, route);
            capture.retain(|placed| !placed.control && within(placed.node));
            bubble.retain(|placed| !placed.control && within(placed.node));
            return Self {
                capture: capture.into_iter().map(|placed| placed.placed).collect(),
                bubble: bubble.into_iter().map(|placed| placed.placed).collect(),
            };
        }
        let target = route.nodes.first().copied();
        let along = |placed: Vec<AtNode>| {
            let mut at: HashMap<NodeId, Vec<Placed>> = HashMap::default();
            for placed in placed {
                let node = match placed.control && !route.nodes.contains(&placed.node) {
                    true => match control_above(doc, placed.node) {
                        Some(control) if Some(control) == target => control,
                        _ => continue,
                    },
                    false => placed.node,
                };
                at.entry(node).or_default().push(placed.placed);
            }
            move |node: &NodeId| at.remove(node).unwrap_or_default()
        };
        let mut capture_at = along(capture);
        let mut bubble_at = along(bubble);
        Self {
            capture: route.nodes.iter().rev().flat_map(&mut capture_at).collect(),
            bubble: route.nodes.iter().flat_map(&mut bubble_at).collect(),
        }
    }
}

fn control_above(doc: &Document, node: NodeId) -> Option<NodeId> {
    let mut next = doc.arena.parent(node);
    while let Some(id) = next {
        if crate::focus::focus_of(doc.arena.get(id)).is_some() {
            return Some(id);
        }
        next = doc.arena.parent(id);
    }
    None
}

/// With nothing focused, the nodes that hear keys: those in the layer that has the keyboard, in or
/// around the window that does, so a chord never acts in another view of the document.
fn scattered(doc: &Document, route: &Route) -> impl Fn(NodeId) -> bool {
    let layers = doc.layers();
    let keyboard = route
        .nodes
        .last()
        .and_then(|base| doc.layer_of(&layers, *base));
    move |node| {
        doc.contains(node)
            && doc.live(node)
            && (doc.in_key_view(node) || doc.around_key_window(node))
            && keyboard.is_some_and(|keyboard| {
                doc.layer_of(&layers, node)
                    .is_some_and(|layer| layers.within(layer, keyboard))
            })
    }
}

fn from_program(doc: &mut Document, window: WindowId, input: KeyInput) {
    let route = Route {
        target: KeyTarget {
            node: None,
            typing: true,
            caret: false,
            program: true,
        },
        nodes: Vec::new(),
        inhibited: false,
    };
    let event = event_for(input, &route);
    doc.windows.intercepts = Some(window).filter(|window| *window != WindowId::MAIN);
    let grabbed = outer(doc, &route, KeyPhase::Capture);
    let _ = answer(doc, grabbed, event);
    doc.windows.intercepts = None;
}

fn cycle_step(modifiers: Modifiers) -> isize {
    match modifiers.shift {
        true => -1,
        false => 1,
    }
}

fn taps(doc: &mut Document, events: &[Event]) -> Vec<usize> {
    let mut taps = Vec::new();
    for (index, event) in events.iter().enumerate() {
        match *event {
            Event::Key { press, .. } if press.pressed && !press.repeat => {
                doc.input.tapping = (press.key.is_modifier() && alone(press.key, press.modifiers))
                    .then_some(press.key);
            }
            Event::Key { press, .. } if !press.pressed && doc.input.tapping == Some(press.key) => {
                doc.input.tapping = None;
                taps.push(index);
            }
            Event::Key { press, .. } | Event::InterceptedKey { press, .. } if press.pressed => {
                doc.input.tapping = None;
            }
            Event::PointerButton { pressed: true, .. }
            | Event::Scroll { .. }
            | Event::Focus(false)
            | Event::Touch {
                phase: beui_types::TouchPhase::Start,
                ..
            }
            | Event::Pen {
                phase: beui_types::PenPhase::Down(_),
                ..
            } => doc.input.tapping = None,
            _ => {}
        }
    }
    taps
}

fn alone(key: Key, held: Modifiers) -> bool {
    Modifiers {
        alt: held.alt && key != Key::Alt,
        ctrl: held.ctrl && key != Key::Ctrl,
        shift: held.shift && key != Key::Shift,
        logo: held.logo && key != Key::Logo,
    } == Modifiers::NONE
}
