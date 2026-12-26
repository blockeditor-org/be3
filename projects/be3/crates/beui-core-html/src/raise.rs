//! What caret handles raise (`work_out`), as the native core's `Document::raise_handled` does: a
//! handle hangs below its line, and what follows in a list or a grid would be drawn over it.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use be_lib_stable_hash::HashMap;
use beui_html::Node;

use crate::document::{kind_of, placed_element, set_rise};
use crate::text::TextModel;

#[derive(Default)]
struct Raised {
    /// The texts that show handles.
    texts: Vec<Weak<TextModel>>,
    /// The elements raised for them, by `Node::key`, and how far.
    items: HashMap<usize, (Node, u8)>,
}

thread_local! {
    static RAISED: RefCell<Raised> = RefCell::default();
}

/// `text` shows other handles.
pub(crate) fn changed(text: &Rc<TextModel>) {
    RAISED.with(|raised| {
        let texts = &mut raised.borrow_mut().texts;
        let held = texts
            .iter()
            .position(|held| held.as_ptr() == Rc::as_ptr(text));
        match (held, text.rise() > 0) {
            (None, true) => texts.push(Rc::downgrade(text)),
            (Some(at), false) => drop(texts.remove(at)),
            (Some(_), true) => {}
            (None, false) => return,
        }
    });
    crate::frame::request_frame();
}

/// Raises each item of a list or a grid that holds a text with handles, up to what scrolls it.
pub(crate) fn work_out() {
    let texts: Vec<Rc<TextModel>> = RAISED.with(|raised| {
        let texts = &mut raised.borrow_mut().texts;
        texts.retain(|text| text.strong_count() > 0);
        texts.iter().filter_map(Weak::upgrade).collect()
    });
    let mut items: HashMap<usize, (Node, u8)> = HashMap::default();
    for text in texts {
        let rise = text.rise();
        let mut item = placed_element(text.node);
        while let Some(child) = item {
            let Some(holder) = holder(&child) else {
                break;
            };
            if matches!(kind_of(&holder), "List" | "Grid" | "VirtualList") {
                let raised = items.entry(child.key()).or_insert((child, 0));
                raised.1 = raised.1.max(rise);
            }
            item = (kind_of(&holder) != "Offset").then_some(holder);
        }
    }
    let before = RAISED.with(|raised| raised.borrow().items.clone());
    for (key, (item, _)) in &before {
        if !items.contains_key(key) {
            set_rise(item, 0);
        }
    }
    for (item, rise) in items.values() {
        set_rise(item, *rise);
    }
    RAISED.with(|raised| raised.borrow_mut().items = items);
}

/// What `item` is a child of: hosts have no box, so what they hold is.
fn holder(item: &Node) -> Option<Node> {
    let mut holder = item.parent()?;
    while kind_of(&holder) == "Host" {
        holder = holder.parent()?;
    }
    Some(holder)
}
