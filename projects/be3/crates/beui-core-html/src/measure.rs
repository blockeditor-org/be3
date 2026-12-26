use be_lib_stable_hash::HashMap;
use std::cell::RefCell;

use beui_reactive::{Get, OwnedSignal, ReadSignal, Set, Signal, tracking};
use beui_types::text::LineBox;
use beui_types::{Pos2, Rect, Vec2};

use crate::node::NodeId;

#[derive(Clone, PartialEq, Debug)]
pub struct TextGeometry {
    node: NodeId,
    size: Vec2,
    revision: u64,
}

impl TextGeometry {
    pub fn size(&self) -> Vec2 {
        self.size
    }

    pub fn bounds(&self) -> Rect {
        rect(self.node).map_or(Rect::ZERO, |rect| text_bounds(self.node, rect))
    }

    pub fn scale(&self) -> f32 {
        1.0
    }

    pub fn caret_rect(&self, index: usize, width: f32) -> Option<Rect> {
        #[cfg(target_arch = "wasm32")]
        return crate::text::caret_rect(self.node, index, width);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (index, width);
            None
        }
    }

    pub fn index_at(&self, pos: Pos2) -> Option<usize> {
        #[cfg(target_arch = "wasm32")]
        return crate::text::index_at(self.node, pos);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = pos;
            None
        }
    }

    pub fn inline_at(&self, pos: Pos2) -> Option<usize> {
        #[cfg(target_arch = "wasm32")]
        return crate::text::inline_at(self.node, pos);
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = pos;
            None
        }
    }

    pub fn lines(&self) -> Vec<LineBox> {
        #[cfg(target_arch = "wasm32")]
        return crate::text::lines(self.node);
        #[cfg(not(target_arch = "wasm32"))]
        Vec::new()
    }
}

/// What is measured of each node watched, one signal a node, as `watch` keeps it.
type Watched<T> = RefCell<HashMap<NodeId, OwnedSignal<Option<T>>>>;

thread_local! {
    static RECTS: Watched<Rect> = RefCell::default();
    /// Where the nodes `window_rect` was read of in an effect are in the window.
    static FOLLOWED: Watched<Rect> = RefCell::default();
    static TEXTS: Watched<TextGeometry> = RefCell::default();
}

/// The signal of what is measured of `node`, made on the first ask and seeded then from `read`,
/// so a first ask (a lift reading where its item is) has the answer at once rather than a frame
/// later; what changes after is published each frame (`pass`).
fn watch<T: 'static>(
    store: &'static std::thread::LocalKey<Watched<T>>,
    node: NodeId,
    read: impl FnOnce(NodeId) -> Option<T>,
) -> ReadSignal<Option<T>> {
    let held = store.with(|held| held.borrow().get(&node).map(|signal| signal.handle()));
    let signal = match held {
        Some(signal) => signal,
        None => {
            let owned = OwnedSignal::new(read(node));
            let signal = owned.handle();
            store.with(|held| held.borrow_mut().insert(node, owned));
            crate::frame::request_frame();
            signal
        }
    };
    signal.read_only()
}

pub fn measure(node: NodeId) -> ReadSignal<Option<Rect>> {
    watch(&RECTS, node, own_rect)
}

pub fn window_rect(node: NodeId) -> Option<Rect> {
    match tracking() {
        true => watch(&FOLLOWED, node, rect).get(),
        false => rect(node),
    }
}

/// Marks `node` as one that moves what it holds: where that is laid out is told in it
/// (`measure`).
pub fn set_moves(node: NodeId) {
    crate::document::set_attribute(node, MOVES, Some(String::new()));
}

const MOVES: &str = "data-beui-moves";

pub fn measure_text(node: NodeId) -> ReadSignal<Option<TextGeometry>> {
    watch(&TEXTS, node, text_geometry)
}

fn text_geometry(node: NodeId) -> Option<TextGeometry> {
    rect(node).map(|rect| TextGeometry {
        node,
        size: text_bounds(node, rect).size(),
        revision: crate::text::revision(node),
    })
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn watched() -> bool {
    RECTS.with(|held| !held.borrow().is_empty())
        || FOLLOWED.with(|held| !held.borrow().is_empty())
        || TEXTS.with(|held| !held.borrow().is_empty())
        || crate::text::decorated()
}

fn publish<T: Clone + PartialEq + 'static>(
    store: &'static std::thread::LocalKey<Watched<T>>,
    read: impl Fn(NodeId) -> Option<T>,
) -> bool {
    let held: Vec<(NodeId, Signal<Option<T>>)> = store.with(|held| {
        held.borrow()
            .iter()
            .map(|(node, signal)| (*node, signal.handle()))
            .collect()
    });
    let mut changed = false;
    for (node, signal) in held {
        if !crate::document::contains(node) {
            let removed = store.with(|held| held.borrow_mut().remove(&node));
            drop(removed);
            continue;
        }
        let value = read(node);
        if signal.with_untracked(|held| *held != value) {
            signal.set(value);
            changed = true;
        }
    }
    changed
}

#[cfg(target_arch = "wasm32")]
fn text_bounds(node: NodeId, rect: Rect) -> Rect {
    crate::text::bounds(node, rect)
}

#[cfg(not(target_arch = "wasm32"))]
fn text_bounds(_node: NodeId, rect: Rect) -> Rect {
    rect
}

pub(crate) fn pass() -> bool {
    let rects = publish(&RECTS, own_rect);
    let followed = publish(&FOLLOWED, rect);
    let texts = publish(&TEXTS, text_geometry);
    rects | followed | texts
}

/// Where `node` is laid out in the nearest element above it that moves what it holds, or in the
/// window from an overlay on, which nothing around it moves.
#[cfg(target_arch = "wasm32")]
fn own_rect(node: NodeId) -> Option<Rect> {
    use beui_types::{pos2, vec2};
    use wasm_bindgen::JsCast;

    let shown = rect(node)?;
    let element: web_sys::Element = crate::dom::dom(crate::document::boxed(node)?)?
        .dyn_into()
        .ok()?;
    let laid_size = |element: &web_sys::Element| {
        let laid = element.dyn_ref::<web_sys::HtmlElement>()?;
        Some(vec2(
            laid.offset_width() as f32,
            laid.offset_height() as f32,
        ))
    };
    let size = laid_size(&element).unwrap_or(shown.size());
    let mover = element
        .parent_element()
        .and_then(|above| above.closest(&format!("[{MOVES}], .beui-overlay")).ok()?)
        .filter(|above| above.has_attribute(MOVES));
    let Some(mover) = mover else {
        return Some(Rect::from_min_size(shown.min, size));
    };
    let bounds = mover.get_bounding_client_rect();
    let at = element.get_bounding_client_rect();
    // What shows the mover larger, read where something has a width: a canvas's own mover, which
    // has none, is shown as the canvas is, and places what it holds by a zoom of its own.
    let mut sized = Some(mover.clone());
    let mut around = 1.0;
    while let Some(element) = sized {
        let shown = element.get_bounding_client_rect().width() as f32;
        if let Some(laid) = laid_size(&element).filter(|laid| laid.x > 0.0 && shown > 0.0) {
            around = shown / laid.x;
            break;
        }
        sized = element.parent_element();
    }
    let zoom = mover.dyn_ref::<web_sys::HtmlElement>().and_then(|mover| {
        let zoom = mover.style().get_property_value(crate::canvas::SCALE);
        zoom.ok()?.trim().parse::<f32>().ok()
    });
    let scale = around * zoom.unwrap_or(1.0);
    Some(Rect::from_min_size(
        pos2(
            (at.left() - bounds.left()) as f32 / scale + mover.scroll_left() as f32,
            (at.top() - bounds.top()) as f32 / scale + mover.scroll_top() as f32,
        ),
        size,
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn own_rect(_node: NodeId) -> Option<Rect> {
    None
}

#[cfg(target_arch = "wasm32")]
pub fn rect(node: NodeId) -> Option<Rect> {
    use wasm_bindgen::JsCast;

    let element: web_sys::Element = crate::dom::dom(crate::document::boxed(node)?)?
        .dyn_into()
        .ok()?;
    if !element.is_connected() {
        return None;
    }
    let origin = crate::run::root()
        .and_then(crate::dom::dom)
        .and_then(|dom| dom.dyn_into::<web_sys::Element>().ok())
        .map(|root| root.get_bounding_client_rect());
    let (left, top) = origin.map_or((0.0, 0.0), |origin| (origin.left(), origin.top()));
    let bounds = element.get_bounding_client_rect();
    Some(Rect::from_min_size(
        beui_types::pos2((bounds.left() - left) as f32, (bounds.top() - top) as f32),
        beui_types::vec2(bounds.width() as f32, bounds.height() as f32),
    ))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn rect(_node: NodeId) -> Option<Rect> {
    None
}
