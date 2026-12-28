use beui_tree::callback::Callback;
use beui_types::{InsetSides, ItemSize, Sides};

use super::*;
use crate::painter::Painter;
use beui_types::Direction;

/// Pads what it holds, and counts how often it passes insets on.
struct Padded {
    child: NodeId,
    padding: Sides,
    passed: Rc<Cell<usize>>,
}

impl Element for Padded {
    fn measure(&self, _: &mut Document, _: &Painter, available: Vec2) -> Vec2 {
        available
    }

    fn layout(&mut self, _: &mut Document, _: &Painter, _: Rect, _: &Rects) {}

    fn paint(&self, _: &Document, _: &Painter, _: &Rects, _: Rect) {}

    fn pass_insets(&self, _: &Document, offered: Sides, offer: &mut dyn FnMut(NodeId, Sides)) {
        self.passed.set(self.passed.get() + 1);
        offer(self.child, offered + self.padding);
    }

    fn children(&self) -> Vec<NodeId> {
        vec![self.child]
    }

    fn remove_child(&mut self, _: NodeId) {}

    fn kind(&self) -> &'static str {
        "padded"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[test]
fn a_scroll_works_out_no_insets_again() {
    let _root = beui_reactive::RootScope::new();
    let mut document = Document::new();
    let list = document.create_list(Direction::Vertical, 0.0);
    document.set_root(list.id());
    let taker = document.create_frame();
    document.set_frame_takes_insets(taker, InsetSides::ALL, Callback::new(|_: Sides| {}));
    let passed = Rc::new(Cell::new(0));
    let padded = document.arena.insert(Padded {
        child: taker.id(),
        padding: Sides::all(8.0),
        passed: Rc::clone(&passed),
    });
    document.append_child(list, padded.id(), ItemSize::Intrinsic);
    let rows = document.create_frame();
    let offset = document.create_offset(rows.id());
    document.append_child(list, offset.id(), ItemSize::Intrinsic);
    let taken = |document: &Document| document.arena.get_as(taker).insets_taken;

    document.settle_insets();
    assert_eq!(taken(&document), Sides::all(8.0));
    passed.set(0);

    for step in 1..10 {
        document.set_offset_value(offset, step as f32);
        document.settle_insets();
    }
    assert_eq!(passed.get(), 0, "nothing above the frame changed");

    document.arena.get_mut_as(padded).padding = Sides::all(4.0);
    document.settle_insets();
    assert_eq!(taken(&document), Sides::all(4.0));
    assert_eq!(passed.get(), 1);
}
