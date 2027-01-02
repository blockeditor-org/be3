use be_lib_stable_hash::HashMap;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use beui_tree::reactive::Callback;
use beui_types::insets::{CLEAR_BOTTOM, CLEAR_LEFT, CLEAR_RIGHT, CLEAR_TOP};
use beui_types::{Direction, OffsetMove, Rect, ScrollPosition, Sides};

use crate::node::NodeId;

const END_SLACK: f32 = 1.0;
/// Marks what stands where rows are missing (`Sizing::rows_missing`) for an `Offset`'s anchoring.
pub(crate) const ROWS_MISSING: &str = "--beui-rows-missing";

thread_local! {
    static SCROLLERS: RefCell<HashMap<NodeId, Weak<Scroller>>> = RefCell::default();
    /// The nodes to reveal since the last layout, the part of each, and how.
    static WANTED: RefCell<Vec<(NodeId, Option<Rect>, OffsetMove)>> = RefCell::default();
}

pub struct Scroller {
    node: NodeId,
    child: NodeId,
    direction: Cell<Direction>,
    offset: Cell<f32>,
    follows: Cell<bool>,
    /// How far in from its edges it is clear: where a reveal and a sticky child stop.
    insets: Cell<Sides>,
    pinned: Cell<bool>,
    to_end: Cell<bool>,
    anchored: Cell<bool>,
    /// The node to reveal, and the part of it (fractions of its size), if not the whole.
    reveal: Cell<Option<(NodeId, Option<Rect>)>>,
    position: Cell<Option<ScrollPosition>>,
    reported: Cell<Option<ScrollPosition>>,
    on_change: Callback<ScrollPosition>,
    on_steer: Cell<Callback<()>>,
    #[cfg(target_arch = "wasm32")]
    web: RefCell<web::Held>,
}

pub fn scroller(node: NodeId, child: NodeId, on_change: Callback<ScrollPosition>) -> Rc<Scroller> {
    let scroller = Rc::new(Scroller {
        node,
        child,
        direction: Cell::new(Direction::Vertical),
        offset: Cell::new(0.0),
        follows: Cell::new(false),
        insets: Cell::default(),
        pinned: Cell::new(true),
        to_end: Cell::new(false),
        anchored: Cell::new(false),
        reveal: Cell::new(None),
        position: Cell::new(None),
        reported: Cell::new(None),
        on_change,
        on_steer: Cell::new(Callback::empty()),
        #[cfg(target_arch = "wasm32")]
        web: RefCell::default(),
    });
    SCROLLERS.with(|held| {
        let mut held = held.borrow_mut();
        held.retain(|_, scroller| scroller.strong_count() > 0);
        held.insert(node, Rc::downgrade(&scroller));
    });
    crate::measure::set_moves(node);
    let pass = Rc::clone(&scroller);
    crate::frame::on_layout(Rc::new(move || pass.lay_out()));
    scroller
}

pub fn find(node: NodeId) -> Option<Rc<Scroller>> {
    SCROLLERS.with(|held| held.borrow().get(&node).and_then(Weak::upgrade))
}

/// Whether `element` is an `Offset`'s, which keeps what it shows in place itself.
#[cfg(target_arch = "wasm32")]
pub(crate) fn anchors(element: &web_sys::Element) -> bool {
    SCROLLERS.with(|held| {
        held.borrow().iter().any(|(node, scroller)| {
            scroller.strong_count() > 0
                && crate::dom::element(*node).is_some_and(|held| held == *element)
        })
    })
}

pub fn first_within(node: NodeId) -> Option<NodeId> {
    if find(node).is_some() {
        return Some(node);
    }
    let root = crate::document::element(node)?;
    let scrollers: Vec<(NodeId, beui_html::Node)> = SCROLLERS.with(|held| {
        held.borrow()
            .values()
            .filter_map(Weak::upgrade)
            .filter_map(|scroller| Some((scroller.node, crate::document::element(scroller.node)?)))
            .collect()
    });
    let found =
        root.find(&|candidate| scrollers.iter().any(|(_, element)| element.is(candidate)))?;
    scrollers
        .into_iter()
        .find(|(_, element)| element.is(&found))
        .map(|(node, _)| node)
}

/// The position of the nearest vertical scroll around `node`, not counting `node` itself.
pub fn enclosing(node: NodeId) -> Option<ScrollPosition> {
    #[cfg(target_arch = "wasm32")]
    {
        crate::dom::nodes_above(crate::dom::dom(node))
            .into_iter()
            .filter(|viewer| *viewer != node)
            .find_map(|viewer| match find(viewer) {
                Some(scroller) => (scroller.direction.get() == Direction::Vertical)
                    .then(|| scroller.position())
                    .flatten(),
                None => web::browser_position(&crate::dom::element(viewer)?),
            })
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = node;
        None
    }
}

/// The `Offset`s around `node`, not counting `node` itself, innermost first: up to the overlay it is
/// in, or a browser's own scroll.
pub fn around(node: NodeId) -> Vec<NodeId> {
    #[cfg(target_arch = "wasm32")]
    {
        let layer = crate::overlay::layer_containing(node);
        crate::dom::nodes_above(crate::dom::dom(node))
            .into_iter()
            .filter(|viewer| *viewer != node)
            .take_while(|viewer| {
                find(*viewer).is_some()
                    || crate::dom::element(*viewer)
                        .is_none_or(|element| web::browser_position(&element).is_none())
            })
            .filter(|viewer| find(*viewer).is_some())
            .take_while(|viewer| crate::overlay::layer_containing(*viewer) == layer)
            .collect()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = node;
        Vec::new()
    }
}

/// Brings the part of `node` that `part` takes (fractions of its size) into view in the
/// scrolls around it, or the whole node where `part` is `None`; a canvas reveals the node. The next
/// layout does it, by when a node revealed as it is built is in the page. `how` says whether someone
/// goes there or it is kept in view.
pub fn reveal(node: NodeId, part: Option<Rect>, how: OffsetMove) {
    WANTED.with(|wanted| wanted.borrow_mut().push((node, part, how)));
    crate::frame::request_frame();
}

/// Reveals `node`, which the keyboard went to, in each scroll around it where something sticks over
/// its place: the browser, which shows what it focuses, knows only of `scroll-padding`.
#[cfg(target_arch = "wasm32")]
pub(crate) fn reveal_focused(node: NodeId) {
    let Some(target) = crate::dom::element(node) else {
        return;
    };
    crate::jump::focused(&target);
    let around = around(node);
    if around.is_empty() && web::stuck_in_page(&target) != (0.0, 0.0) {
        reveal_in_page(node, OffsetMove::Jumps, &mut Vec::new());
    }
    for viewer in around {
        if let Some(scroller) = find(viewer)
            && let Some(element) = crate::dom::element(viewer)
            && web::sticks_over(&target, &element, scroller.direction.get())
        {
            scroller.reveal.set(Some((node, None)));
            crate::frame::request_frame();
        }
    }
}

/// Tells the scrolls and canvases around each node to be revealed, and whether there was one.
pub(crate) fn tell_wanted() -> bool {
    #[cfg_attr(not(target_arch = "wasm32"), expect(unused_mut))]
    let mut wanted = WANTED.with(RefCell::take);
    // Where someone goes in a scroll wins over what is only kept in view there.
    #[cfg(target_arch = "wasm32")]
    let mut gone = Vec::new();
    #[cfg(target_arch = "wasm32")]
    wanted.sort_by_key(|(_, _, how)| !how.shows());
    #[cfg(target_arch = "wasm32")]
    for (node, part, how) in &wanted {
        let mut held = false;
        for viewer in crate::dom::nodes_above(crate::dom::dom(*node)) {
            if viewer == *node {
                continue;
            }
            if let Some(scroller) = find(viewer) {
                held = true;
                let element = crate::dom::element(viewer);
                if how.shows() {
                    gone.extend(element);
                } else if element.is_some_and(|element| gone.contains(&element)) {
                    continue;
                }
                scroller.reveal.set(Some((*node, *part)));
            }
            crate::canvas::reveal_in(viewer, *node);
        }
        if !held {
            reveal_in_page(*node, *how, &mut gone);
        }
    }
    !wanted.is_empty()
}

#[cfg(target_arch = "wasm32")]
fn reveal_in_page(node: NodeId, how: OffsetMove, gone: &mut Vec<web_sys::Element>) {
    use wasm_bindgen::JsCast;
    let Some(element) = crate::document::boxed(node).and_then(crate::dom::element) else {
        return;
    };
    let mut scrolls = crate::jump::Around::scrolls(&element);
    if how.shows() {
        gone.extend(scrolls);
    } else if scrolls.next().is_some_and(|scroll| gone.contains(&scroll)) {
        return;
    }
    let options = js_sys::Object::new();
    for key in ["block", "inline"] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &"nearest".into());
    }
    let _clear = web::Clear::of(&element);
    if let Ok(scroll) = js_sys::Reflect::get(&element, &"scrollIntoView".into())
        && let Some(scroll) = scroll.dyn_ref::<js_sys::Function>()
    {
        let around = crate::jump::Around::of(&element);
        let _ = scroll.call1(&element, &options);
        if how.shows() {
            around.show();
        }
    }
}

pub fn revealed_offset(start: f32, end: f32, offset: f32, length: f32) -> Option<f32> {
    if start <= offset && end >= offset + length {
        return None;
    }
    let revealed = if start < offset {
        start
    } else if end > offset + length {
        (end - length).min(start)
    } else {
        return None;
    };
    Some(revealed.max(0.0))
}

/// How far along a scroll an inline `transform` as a frame writes it translates.
#[cfg(target_arch = "wasm32")]
fn translation(transform: &str, horizontal: bool) -> f32 {
    let Some((moved, _)) = transform
        .strip_prefix("translate(")
        .and_then(|rest| rest.split_once(')'))
    else {
        return 0.0;
    };
    let (x, y) = moved.split_once(',').unwrap_or((moved, "0px"));
    let along = match horizontal {
        true => x,
        false => y,
    };
    pixels(along)
}

/// The length an inline style gives in pixels, none for any other.
#[cfg(target_arch = "wasm32")]
fn pixels(length: &str) -> f32 {
    length.trim().trim_end_matches("px").parse().unwrap_or(0.0)
}

impl Scroller {
    pub fn node(&self) -> NodeId {
        self.node
    }

    pub fn set_direction(&self, direction: Direction) {
        if self.direction.replace(direction) != direction {
            self.anchored.set(false);
            self.position.set(None);
        }
        crate::frame::request_frame();
    }

    fn moved_to(&self, value: f32) {
        self.offset.set(value);
        self.to_end.set(false);
        self.pinned.set(
            self.position
                .get()
                .is_none_or(|position| value >= position.max_offset() - END_SLACK),
        );
        crate::frame::request_frame();
    }

    pub fn set_offset(&self, value: f32) {
        if self.offset.get() != value || self.anchored.get() {
            self.moved_to(value);
            self.anchored.set(false);
        }
        self.steer();
    }

    /// Moves it to `value`, and holds what is shown in place or not, as natively
    /// (`Document::drive_offset`).
    pub fn drive(&self, value: f32, holds: bool) {
        if self.offset.get() != value {
            self.moved_to(value);
            self.anchored.set(holds && self.anchored.get());
        }
    }

    pub fn set_follows_end(&self, follows: bool) {
        self.follows.set(follows);
        crate::frame::request_frame();
    }

    pub fn set_insets(&self, insets: Sides) {
        self.insets.set(insets);
        for (property, clear) in [
            (CLEAR_LEFT, insets.left),
            (CLEAR_TOP, insets.top),
            (CLEAR_RIGHT, insets.right),
            (CLEAR_BOTTOM, insets.bottom),
        ] {
            crate::document::set_style(self.node, property, Some(crate::css::px(clear)));
        }
    }

    pub fn to_end(&self) {
        self.pinned.set(true);
        self.to_end.set(true);
        self.anchored.set(false);
        crate::frame::request_frame();
    }

    pub fn offset(&self) -> f32 {
        self.offset.get()
    }

    pub fn position(&self) -> Option<ScrollPosition> {
        self.position.get()
    }

    pub fn set_on_steer(&self, on_steer: Callback<()>) {
        self.on_steer.set(on_steer);
    }

    fn steer(&self) {
        let on_steer = self.on_steer.get();
        if !on_steer.is_empty() {
            on_steer.call(());
        }
    }

    fn snaps_to_end(&self) -> bool {
        self.pinned.get() && (self.follows.get() || self.to_end.get())
    }

    #[cfg(target_arch = "wasm32")]
    fn settle(&self, position: ScrollPosition) -> bool {
        let previous = self.position.replace(Some(position));
        if self.to_end.get() && previous == Some(position) {
            self.to_end.set(false);
        }
        if self.reported.replace(Some(position)) == Some(position) {
            return previous != Some(position);
        }
        if !self.on_change.is_empty() {
            self.on_change.call(position);
        }
        true
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn lay_out(&self) -> bool {
        let _ = (self.child, self.reveal.get(), self.snaps_to_end());
        let _ = (&self.reported, &self.on_change);
        false
    }

    #[cfg(target_arch = "wasm32")]
    fn lay_out(&self) -> bool {
        web::lay_out(self)
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use beui_types::{Direction, Rect, ScrollPosition};

    use super::{END_SLACK, Scroller, pixels, revealed_offset, translation};
    use crate::dom::{Listener, Resizes};

    const ANCHOR_DEPTH: usize = 16;

    #[derive(Default)]
    pub(super) struct Held {
        element: Option<web_sys::Element>,
        resizes: Option<Resizes>,
        listener: Option<Listener>,
        applied: Option<f32>,
        /// What the next layout holds in place: the first thing shown, after all that it is in,
        /// outermost first. The innermost still there is held, as a row may be laid out anew for
        /// those that come in above it.
        anchors: Vec<(web_sys::Element, f32)>,
    }

    #[derive(Clone, Copy)]
    struct Axis {
        horizontal: bool,
        origin: Rect,
        scroll: f32,
        scale: f32,
    }

    impl Axis {
        fn of(element: &web_sys::Element, direction: Direction) -> Self {
            let horizontal = direction == Direction::Horizontal;
            let origin = crate::dom::client_rect(element);
            let scroll = match horizontal {
                true => element.scroll_left() as f32,
                false => element.scroll_top() as f32,
            };
            Self {
                horizontal,
                origin,
                scroll,
                scale: crate::dom::scale_of(element, origin),
            }
        }

        /// The part of a span `part` takes, in fractions along this axis; the whole span
        /// with none.
        fn part(&self, (start, end): (f32, f32), part: Option<Rect>) -> (f32, f32) {
            let Some(part) = part else {
                return (start, end);
            };
            let (from, to) = match self.horizontal {
                true => (part.min.x, part.max.x),
                false => (part.min.y, part.max.y),
            };
            let length = end - start;
            (start + length * from, start + length * to)
        }

        fn span(&self, element: &web_sys::Element) -> (f32, f32) {
            let rect = crate::dom::client_rect(element);
            let (start, origin, length) = match self.horizontal {
                true => (rect.left(), self.origin.left(), rect.width()),
                false => (rect.top(), self.origin.top(), rect.height()),
            };
            let start = (start - origin) / self.scale + self.scroll;
            (start, start + length / self.scale)
        }
    }

    fn styled(element: &web_sys::Element, property: &str) -> String {
        use wasm_bindgen::JsCast;
        element
            .dyn_ref::<web_sys::HtmlElement>()
            .and_then(|element| element.style().get_property_value(property).ok())
            .unwrap_or_default()
    }

    /// How far a frame's own translation moves `element` along the scroll.
    fn translated(element: &web_sys::Element, axis: &Axis) -> f32 {
        translation(&styled(element, "transform"), axis.horizontal)
    }

    /// How far along the scroll `element`'s padding puts what it holds.
    fn padded(element: &web_sys::Element, axis: &Axis) -> f32 {
        let side = match axis.horizontal {
            true => "padding-left",
            false => "padding-top",
        };
        pixels(&styled(element, side))
    }

    /// How far from its place the frames around `target`, up to `scroller`, draw it, as one gliding
    /// there is: a scroll goes to its place, as natively.
    fn drawn_off(target: &web_sys::Element, scroller: &web_sys::Element, axis: &Axis) -> f32 {
        let mut off = 0.0;
        let mut at = Some(target.clone());
        while let Some(element) = at.filter(|at| at != scroller) {
            off += translated(&element, axis);
            at = element.parent_element();
        }
        off
    }

    /// How far in from the start edge and from the end what sticks there in the lists around
    /// `target`, up to `scroller`, lies over it once it is scrolled to, as natively.
    fn stuck_over(
        target: &web_sys::Element,
        scroller: &web_sys::Element,
        axis: &Axis,
    ) -> (f32, f32) {
        let (start, end) = match axis.horizontal {
            true => ("left", "right"),
            false => ("top", "bottom"),
        };
        let longest =
            |mut at: Option<web_sys::Element>,
             side: &str,
             next: fn(&web_sys::Element) -> Option<web_sys::Element>| {
                let mut over = 0.0f32;
                while let Some(sibling) = at {
                    let sticks = styled(&sibling, "position") == "sticky";
                    if sticks && !styled(&sibling, side).is_empty() {
                        let (start, end) = axis.span(&sibling);
                        over = over.max(end - start);
                    }
                    at = next(&sibling);
                }
                over
            };
        let (mut over, mut at) = ((0.0f32, 0.0f32), Some(target.clone()));
        while let Some(element) = at.filter(|at| at != scroller) {
            let before = web_sys::Element::previous_element_sibling;
            let after = web_sys::Element::next_element_sibling;
            over.0 = over.0.max(longest(before(&element), start, before));
            over.1 = over.1.max(longest(after(&element), end, after));
            at = element.parent_element();
            if let Some(above) = at.as_ref().filter(|above| *above != scroller)
                && scrolls(above, axis.horizontal)
            {
                // What sticks in there sticks to its edge, not to this one's.
                over = (0.0, 0.0);
            }
        }
        over
    }

    /// Whether `element` scrolls what is in it, across or down.
    fn scrolls(element: &web_sys::Element, horizontal: bool) -> bool {
        let overflow = if horizontal {
            "overflow-x"
        } else {
            "overflow-y"
        };
        crate::dom::computed_style(element)
            .and_then(|style| style.get_property_value(overflow).ok())
            .is_some_and(|value| matches!(value.as_str(), "auto" | "scroll"))
    }

    /// How far what sticks there lies over `target` at the top and the bottom of the browser's own
    /// scroll around it.
    pub(super) fn stuck_in_page(target: &web_sys::Element) -> (f32, f32) {
        let mut above = target.parent_element();
        while let Some(element) = above {
            if browser_position(&element).is_some() {
                let axis = Axis::of(&element, Direction::Vertical);
                return stuck_over(target, &element, &axis);
            }
            above = element.parent_element();
        }
        (0.0, 0.0)
    }

    /// While held, the browser scrolls an element into view clear of what sticks over its place.
    pub(super) struct Clear(Option<web_sys::HtmlElement>);

    impl Clear {
        const MARGINS: [&str; 2] = ["scroll-margin-top", "scroll-margin-bottom"];

        pub(super) fn of(element: &web_sys::Element) -> Self {
            use wasm_bindgen::JsCast;
            let stuck = stuck_in_page(element);
            let element = element.dyn_ref::<web_sys::HtmlElement>();
            let element = element.filter(|_| stuck != (0.0, 0.0)).cloned();
            if let Some(element) = &element {
                for (margin, stuck) in Self::MARGINS.into_iter().zip([stuck.0, stuck.1]) {
                    let _ = element.style().set_property(margin, &format!("{stuck}px"));
                }
            }
            Self(element)
        }
    }

    impl Drop for Clear {
        fn drop(&mut self) {
            if let Some(element) = &self.0 {
                for margin in Self::MARGINS {
                    let _ = element.style().remove_property(margin);
                }
            }
        }
    }

    /// Whether anything sticks over `target` in `scroller`.
    pub(super) fn sticks_over(
        target: &web_sys::Element,
        scroller: &web_sys::Element,
        direction: Direction,
    ) -> bool {
        stuck_over(target, scroller, &Axis::of(scroller, direction)) != (0.0, 0.0)
    }

    /// Where `anchor` starts in the content of `scroller`, but for the translations of the
    /// frames it is in, which move what is drawn and not where the reader is, and for their
    /// padding, which a scroll makes up for no more than CSS does.
    fn settled_start(anchor: &web_sys::Element, scroller: &web_sys::Element, axis: &Axis) -> f32 {
        let mut shift = drawn_off(anchor, scroller, axis);
        let mut above = anchor.parent_element();
        while let Some(element) = above.filter(|above| above != scroller) {
            shift += padded(&element, axis);
            above = element.parent_element();
        }
        axis.span(anchor).0 - shift
    }

    fn choose_anchor(
        child: &web_sys::Element,
        axis: &Axis,
        (offset, shown_to): (f32, f32),
    ) -> Vec<(web_sys::Element, f32)> {
        let mut anchor = child.clone();
        let mut anchors = Vec::new();
        let (mut shift, mut insets) = (translated(child, axis), 0.0);
        for _ in 0..ANCHOR_DEPTH {
            let start = axis.span(&anchor).0 - shift - insets;
            anchors.push((anchor.clone(), start));
            let mut next = anchor.first_element_child();
            let mut found = None;
            let mut rows_missing = false;
            while let Some(candidate) = next {
                next = candidate.next_element_sibling();
                if candidate.has_attribute("data-beui-spacer") {
                    continue;
                }
                let within = shift + translated(&candidate, axis);
                let (start, end) = axis.span(&candidate);
                if end - within <= offset {
                    continue;
                }
                if found.is_some() && start - within >= shown_to {
                    break;
                }
                // Past where rows are missing, what is shown after it, as natively.
                if !styled(&candidate, super::ROWS_MISSING).is_empty() {
                    rows_missing = true;
                } else if found.is_none() || rows_missing {
                    (found, rows_missing) = (Some((candidate, within)), false);
                }
            }
            match found {
                Some(found) => {
                    insets += padded(&anchor, axis);
                    (anchor, shift) = found;
                }
                None => break,
            }
        }
        anchors
    }

    fn attach(scroller: &Scroller, held: &mut Held, element: &web_sys::Element) {
        if held.element.as_ref() == Some(element) {
            return;
        }
        let resizes = Resizes::new(crate::frame::relayout);
        if let Some(resizes) = &resizes {
            resizes.observe(element);
            if let Some(child) = crate::dom::element(scroller.child) {
                resizes.observe(&child);
            }
        }
        held.resizes = resizes;
        held.listener = Some(crate::dom::listen(
            element.as_ref(),
            "scroll",
            false,
            |_: web_sys::Event| crate::frame::request_frame(),
        ));
        held.element = Some(element.clone());
        held.applied = None;
        held.anchors.clear();
    }

    /// The position of a scroll of the browser's own that `element` is, down it.
    pub(super) fn browser_position(element: &web_sys::Element) -> Option<ScrollPosition> {
        let style = crate::dom::computed_style(element)?;
        let read = |property| style.get_property_value(property).unwrap_or_default();
        if !scrolls(element, false) {
            return None;
        }
        let padding = |property| super::pixels(&read(property));
        Some(ScrollPosition {
            offset: element.scroll_top() as f32,
            content: element.scroll_height() as f32,
            viewport: element.client_height() as f32,
            covered: (
                padding("scroll-padding-top"),
                padding("scroll-padding-bottom"),
            ),
        })
    }

    fn write_scroll(element: &web_sys::Element, horizontal: bool, value: f32) -> f32 {
        match horizontal {
            true => {
                element.set_scroll_left(value.round() as i32);
                element.scroll_left() as f32
            }
            false => {
                element.set_scroll_top(value.round() as i32);
                element.scroll_top() as f32
            }
        }
    }

    pub(super) fn lay_out(scroller: &Scroller) -> bool {
        let Some(element) = crate::dom::element(scroller.node) else {
            return false;
        };
        if !element.is_connected() {
            return false;
        }
        let mut held = scroller.web.borrow_mut();
        attach(scroller, &mut held, &element);
        let direction = scroller.direction.get();
        let horizontal = direction == Direction::Horizontal;
        let (content, viewport) = match horizontal {
            true => (element.scroll_width(), element.client_width()),
            false => (element.scroll_height(), element.client_height()),
        };
        let (content, viewport) = (content as f32, viewport as f32);
        let max = (content - viewport).max(0.0);
        let axis = Axis::of(&element, direction);
        let mut steered = false;
        if let Some(applied) = held.applied
            && (axis.scroll - applied.clamp(0.0, max)).abs() >= 1.0
        {
            scroller.offset.set(axis.scroll);
            scroller.to_end.set(false);
            scroller.pinned.set(axis.scroll >= max - END_SLACK);
            steered = true;
        }
        let snapping = scroller.snaps_to_end();
        if snapping {
            scroller.offset.set(max);
        } else if scroller.anchored.get()
            && let mut anchors = held.anchors.iter().rev()
            && let Some((anchor, start)) =
                anchors.find(|(anchor, _)| element.contains(Some(anchor.as_ref())))
        {
            let drift = settled_start(anchor, &element, &axis) - start;
            if drift.abs() >= 0.5 {
                scroller.offset.set(scroller.offset.get() + drift);
            }
        }
        if let Some((target, part)) = scroller.reveal.take()
            && let Some(target) = crate::dom::element(target)
            && element.contains(Some(target.as_ref()))
        {
            let off = drawn_off(&target, &element, &axis);
            let (start, end) = axis.span(&target);
            let (start, end) = axis.part((start - off, end - off), part);
            let (before, after) = scroller.insets.get().along(direction);
            let over = stuck_over(&target, &element, &axis);
            let (before, after) = (before + over.0, after + over.1);
            // As natively, what is as near the followed end as counts as it is shown there.
            let revealed =
                revealed_offset(start - before, end + after, scroller.offset.get(), viewport)
                    .filter(|revealed| !snapping || max - revealed > END_SLACK);
            if let Some(revealed) = revealed {
                scroller.offset.set(revealed);
                if snapping {
                    scroller.to_end.set(false);
                    scroller.pinned.set(false);
                }
                steered = true;
            }
        }
        let wanted = scroller.offset.get().clamp(0.0, max);
        let moved = (axis.scroll - wanted).abs() >= 0.5;
        let shown = match moved {
            true => write_scroll(&element, horizontal, wanted),
            false => axis.scroll,
        };
        held.applied = Some(shown);
        let axis = Axis {
            scroll: shown,
            ..axis
        };
        let offset = scroller.offset.get();
        held.anchors = crate::dom::element(scroller.child)
            .map(|child| choose_anchor(&child, &axis, (offset, offset + viewport)))
            .unwrap_or_default();
        scroller.anchored.set(true);
        drop(held);
        if steered {
            scroller.steer();
        }
        let position = ScrollPosition {
            offset: scroller.offset.get(),
            content,
            viewport,
            covered: scroller.insets.get().along(direction),
        };
        scroller.settle(position) || moved
    }
}
