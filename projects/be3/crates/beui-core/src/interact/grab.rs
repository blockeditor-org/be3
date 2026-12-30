use ::beui_reactive::Get;

use crate::base::interactive::InteractiveNode;
use crate::context::Context;
use crate::document::Document;
use crate::node::Rects;
use beui_types::NodeId;
use beui_types::{Event, PointerEvent, PointerPhase, PointerStage, ScrollGesture, WheelInput};
use beui_types::{Pos2, Vec2, WindowId};

use super::pointer::input_at;

pub(crate) fn grabber(doc: &Document) -> Option<NodeId> {
    doc.pointers
        .grabber
        .filter(|id| super::hit::interactive(doc, *id).is_some_and(|node| node.grabs_pointer))
}

fn node(doc: &Document, id: NodeId) -> Option<&InteractiveNode> {
    super::hit::interactive(doc, id)
}

pub(crate) fn frame(doc: &mut Document, ctx: &Context) {
    if grabber(doc).is_none() {
        doc.pointers.grabber = None;
        return;
    }
    if ctx.input(|input| input.events.contains(&Event::PointersCancelled)) {
        end(doc);
    }
}

pub(crate) fn end(doc: &mut Document) -> bool {
    let Some(id) = grabber(doc) else {
        return false;
    };
    let sample = doc.input.last_pointer;
    let (window, pos) = sample.map_or((WindowId::MAIN, Pos2::ZERO), |sample| {
        (sample.window, sample.pos)
    });
    let pos = at(doc, id, window, pos);
    let now = doc.now();
    let rects = std::rc::Rc::clone(&doc.rects);
    let input = input_at(
        &rects,
        id,
        beui_types::input::PointerId::Mouse,
        None,
        PointerStage::Cancel,
        pos,
        doc.input().watch_modifiers().get_untracked(),
        now,
    );
    if let Some(node) = node(doc, id) {
        let on_pointer = node.on_pointer;
        doc.lend(|| on_pointer.call(input));
    }
    true
}

/// Where `pos` of `window` is in the points of the window `id` is in: where the pointer last was
/// there, while it is over one that cannot be related to that.
fn at(doc: &mut Document, id: NodeId, window: WindowId, pos: Pos2) -> Pos2 {
    let home = doc.window_of(id);
    let here = match doc.context() {
        Some(ctx) => ctx.windows().point(pos, window, home),
        None => Some(pos),
    };
    let last = doc.pointers.grabbed_at;
    *doc.pointers.grabbed_at.insert(here.or(last).unwrap_or(pos))
}

pub(crate) fn pointer(doc: &mut Document, rects: &Rects, event: &PointerEvent, held: bool) -> bool {
    let Some(id) = grabber(doc) else {
        return false;
    };
    let pos = at(doc, id, event.window, event.pos);
    let (button, stage) = match event.phase {
        PointerPhase::Down(button) => (Some(button), PointerStage::Down),
        PointerPhase::Move if event.pointer.hovers() => (None, PointerStage::Move),
        PointerPhase::Up(button) => (Some(button), PointerStage::Up),
        PointerPhase::Cancel | PointerPhase::Gone => (None, PointerStage::Cancel),
        PointerPhase::Scroll { delta, .. } => {
            let (local, size) = super::pointer::local(rects, id, pos);
            let wheel = WheelInput::Scroll(ScrollGesture {
                delta,
                fling: Vec2::ZERO,
                pos,
                local,
                size,
                modifiers: event.modifiers,
                held,
                unclaimed: false,
            });
            doc.pointers.grabbed = Some(id);
            let on_wheel = node(doc, id).map(|node| node.on_wheel);
            return on_wheel.is_some_and(|on_wheel| doc.lend(|| on_wheel.call(wheel)));
        }
        _ => return false,
    };
    let input = input_at(
        rects,
        id,
        event.pointer,
        button,
        stage,
        pos,
        event.modifiers,
        event.time,
    );
    doc.pointers.grabbed = Some(id);
    let on_pointer = node(doc, id).map(|node| node.on_pointer);
    on_pointer.is_some_and(|on_pointer| doc.lend(|| on_pointer.call(input)))
}

impl Document {
    pub fn pointer_grabber(&self) -> Option<NodeId> {
        grabber(self)
    }
}
