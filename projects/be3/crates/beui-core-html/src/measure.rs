use be_lib_stable_hash::HashMap;
use std::cell::RefCell;

use beui_reactive::{Get, OwnedSignal, ReadSignal, Set, Signal};
use beui_types::text::LineBox;
use beui_types::{Pos2, Rect, Vec2};

use crate::node::NodeId;

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
use web::Spaces;

#[derive(Clone, PartialEq, Debug)]
pub struct TextGeometry {
    node: NodeId,
    size: Vec2,
    revision: u64,
}

impl TextGeometry {
    /// It is asked of the page each time, so it is always the text as it is now.
    pub fn now(&self) -> Option<&Self> {
        Some(self)
    }

    pub fn size(&self) -> Vec2 {
        self.size
    }

    pub fn bounds(&self) -> Rect {
        window_rect(self.node).map_or(Rect::ZERO, |rect| text_bounds(self.node, rect))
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
    /// Where the nodes `follow_window_rect` was read of are in the window.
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
    watch(&RECTS, node, |node| Spaces::default().own_rect(node))
}

pub fn follow_window_rect(node: NodeId) -> Option<Rect> {
    match beui_reactive::tracking() {
        true => watch(&FOLLOWED, node, window_rect).get(),
        false => window_rect(node),
    }
}

/// Marks `node` as one that moves what it holds: where that is laid out is told in it
/// (`measure`).
pub fn set_moves(node: NodeId) {
    crate::document::set_attribute(node, MOVES, Some(String::new()));
}

/// Marks `node` as an item its canvas shows larger with what it holds, or as one it does not.
pub fn set_scales(node: NodeId, scales: bool) {
    crate::document::set_attribute(node, SCALES, scales.then(String::new));
}

const MOVES: &str = "data-beui-moves";
const SCALES: &str = "data-beui-scales";

pub fn measure_text(node: NodeId) -> ReadSignal<Option<TextGeometry>> {
    watch(&TEXTS, node, text_geometry)
}

fn text_geometry(node: NodeId) -> Option<TextGeometry> {
    window_rect(node).map(|rect| TextGeometry {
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
    mut read: impl FnMut(NodeId) -> Option<T>,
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

/// A page rendered as strings lays nothing out.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Spaces;

#[cfg(not(target_arch = "wasm32"))]
impl Spaces {
    fn own_rect(&mut self, _node: NodeId) -> Option<Rect> {
        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn text_bounds(_node: NodeId, rect: Rect) -> Rect {
    rect
}

pub(crate) fn pass() -> bool {
    let mut spaces = Spaces::default();
    let rects = publish(&RECTS, |node| spaces.own_rect(node));
    let followed = publish(&FOLLOWED, window_rect);
    let texts = publish(&TEXTS, text_geometry);
    rects | followed | texts
}

#[cfg(target_arch = "wasm32")]
pub fn window_rect(node: NodeId) -> Option<Rect> {
    bounds(&shown_element(node)?)
}

/// As `window_rect`, less what the scrolls and clips around `node` cut off.
#[cfg(target_arch = "wasm32")]
pub fn visible_rect(node: NodeId) -> Option<Rect> {
    let element = shown_element(node)?;
    let window = web_sys::window()?;
    let mut visible = bounds(&element)?;
    let mut around = element.parent_element();
    while let Some(holder) = around {
        let style = window.get_computed_style(&holder).ok().flatten();
        let overflow = style.and_then(|style| style.get_property_value("overflow").ok());
        if overflow.is_some_and(|overflow| overflow != "visible") {
            visible = visible.intersect(bounds(&holder)?);
        }
        around = holder.parent_element();
    }
    Some(visible)
}

#[cfg(target_arch = "wasm32")]
fn shown_element(node: NodeId) -> Option<web_sys::Element> {
    use wasm_bindgen::JsCast;

    let element = crate::dom::dom(crate::document::boxed(node)?)?;
    let element: web_sys::Element = element.dyn_into().ok()?;
    element.is_connected().then_some(element)
}

#[cfg(target_arch = "wasm32")]
fn bounds(element: &web_sys::Element) -> Option<Rect> {
    use wasm_bindgen::JsCast;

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
pub fn window_rect(_node: NodeId) -> Option<Rect> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn visible_rect(_node: NodeId) -> Option<Rect> {
    None
}
