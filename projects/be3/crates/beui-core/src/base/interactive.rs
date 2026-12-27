use beui_types::WindowId;
use std::any::Any;

use be_lib_stable_hash::HashMap;

use crate::base::overlay::OverlayNode;
use crate::focus::Focus;
use crate::painter::Painter;
use beui_types::Direction;
use beui_types::region::{Area, Claim};
use beui_types::{CursorIcon, CursorImage, Modifiers};
use beui_types::{FingerClaim, FingerMoves, PointerInput, PointerPress, Presses, WheelInput};
use beui_types::{Pos2, Rect, Sides, Vec2};

use crate::document::Document;
use crate::node::{Element, NodeOf, Rects};
use beui_tree::callback::Callback;
use beui_types::NodeId;

pub struct InteractiveNode {
    pub child: Option<NodeId>,
    pub focus: Option<Focus>,
    pub cursor: Option<CursorIcon>,
    pub cursor_image: Option<CursorImage>,
    pub locks_pointer: bool,
    pub grabs_pointer: bool,
    /// Whether it is offered every wheel over it before anything inside it.
    pub takes_wheel: bool,
    pub captures: Area,
    /// Which presses it takes (projects/be3/decisions/beui_presses_are_declared_and_press_recognises_them.md).
    pub presses: Presses,
    pub press_focus: bool,
    /// Whether it leaves a primary or middle press on a control inside it to that control.
    pub leaves_controls: bool,
    /// Which finger movement it takes, where (projects/be3/decisions/beui_touch_claims_are_core_arbitration.md).
    pub takes: FingerClaim,
    /// Where a finger landing on it hits it directly, rather than the touch reach picking the
    /// nearest control.
    pub touch_target: Area,
    pub every_sample: bool,
    pub hovered: bool,
    pub hover_pos: Option<Pos2>,
    pub pointed: bool,
    pub on_hover_change: Callback<bool>,
    pub on_hover_move: Callback<PointerPress>,
    pub on_pointed_change: Callback<bool>,
    pub on_pointer: Callback<PointerInput, bool>,
    pub on_wheel: Callback<WheelInput, bool>,
    pub hit_area: Area,
    pub on_forward: Callback<beui_types::ForwardedInput>,
    pub inhibits_shortcuts: bool,
    pub clipboard_keys: bool,
    pub forwards_wheel: bool,
    pub claims: Vec<Claim>,
    pub on_press_outside: Callback<Pos2>,
}

impl Default for InteractiveNode {
    fn default() -> Self {
        Self::new()
    }
}

impl InteractiveNode {
    pub fn new() -> Self {
        Self {
            child: None,
            focus: None,
            cursor: None,
            cursor_image: None,
            locks_pointer: false,
            grabs_pointer: false,
            takes_wheel: false,
            captures: Area::Nowhere,
            presses: Presses::NONE,
            press_focus: true,
            leaves_controls: false,
            takes: FingerClaim::none(),
            touch_target: Area::Whole,
            every_sample: false,
            hovered: false,
            hover_pos: None,
            pointed: false,
            on_hover_change: Callback::empty(),
            on_hover_move: Callback::empty(),
            on_pointed_change: Callback::empty(),
            on_pointer: Callback::empty(),
            on_wheel: Callback::empty(),
            hit_area: Area::Whole,
            on_forward: Callback::empty(),
            inhibits_shortcuts: false,
            clipboard_keys: false,
            forwards_wheel: true,
            claims: Vec::new(),
            on_press_outside: Callback::empty(),
        }
    }

    pub fn takes_text(&self) -> bool {
        self.focus
            .as_ref()
            .is_some_and(|focus| !focus.on_text.is_empty())
    }

    pub fn forwards(&self) -> bool {
        !self.on_forward.is_empty()
    }

    pub fn forwards_wheels(&self) -> bool {
        self.forwards() && self.forwards_wheel
    }

    pub fn takes_presses(&self) -> bool {
        self.captures == Area::Whole || self.presses.primary || self.presses.secondary
    }

    pub fn holds_presses(&self) -> bool {
        self.takes_presses()
            || !matches!(self.captures, Area::Nowhere | Area::Whole)
            || !self.claims.is_empty()
    }

    pub fn takes_secondary(&self) -> bool {
        self.presses.secondary
    }

    /// Whether it takes middle presses, and so owns one under it.
    pub fn takes_middle(&self) -> bool {
        self.presses.middle
    }

    /// Whether it hears the stream of a primary press it owns through `on_pointer`.
    pub fn hears_presses(&self) -> bool {
        self.presses.primary && !self.on_pointer.is_empty()
    }

    pub fn hears_pointers(&self) -> bool {
        !self.on_pointer.is_empty()
    }

    /// Whether it is a control, which a finger a little beside it presses.
    pub fn is_touch_target(&self) -> bool {
        self.touch_target == Area::Whole && self.takes_presses()
    }

    pub fn stops_middle(&self) -> bool {
        self.takes_middle() || self.forwards()
    }
}

/// A press at `pos` in a node laid out at `rect`. Its `pointer` is a stand-in (the mouse,
/// or for `touch` a finger 0); a pointer session overrides it with its own, and only a
/// session's press reaches a drag.
pub fn press_at(
    rect: Rect,
    scale: f32,
    pos: Pos2,
    clicks: u32,
    modifiers: Modifiers,
    touch: bool,
    time: std::time::Instant,
) -> PointerPress {
    PointerPress {
        window: beui_types::WindowId::MAIN,
        pos,
        local: local_in(rect, scale, pos),
        size: rect.size() / scale,
        fraction: fraction(rect, pos),
        clicks,
        modifiers,
        touch,
        pen: None,
        predicted: None,
        time,
        pointer: if touch {
            beui_types::input::PointerId::Touch(beui_types::TouchId {
                device: 0,
                finger: 0,
            })
        } else {
            beui_types::input::PointerId::Mouse
        },
    }
}

pub fn local_in(rect: Rect, scale: f32, pos: Pos2) -> Pos2 {
    let local = (pos - rect.min) / scale;
    Pos2::new(local.x, local.y)
}

fn fraction(rect: Rect, pos: Pos2) -> Vec2 {
    let axis = |offset: f32, length: f32| {
        if length > 0.0 {
            (offset / length).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    Vec2::new(
        axis(pos.x - rect.left(), rect.width()),
        axis(pos.y - rect.top(), rect.height()),
    )
}

impl Element for InteractiveNode {
    fn paints_from_layout(&self) -> bool {
        false
    }

    fn sizes_itself(&self, doc: &Document, axis: beui_types::Direction) -> bool {
        self.child
            .is_some_and(|child| crate::layout::sizes_itself(doc, child, axis))
    }

    fn measure(&self, doc: &mut Document, painter: &Painter, available: Vec2) -> Vec2 {
        match self.child {
            Some(child) => crate::layout::measure(doc, painter, child, available),
            None => Vec2::ZERO,
        }
    }

    fn min_width(&self, doc: &mut Document, painter: &Painter) -> f32 {
        self.child
            .map_or(0.0, |child| crate::layout::min_width(doc, painter, child))
    }

    fn least_length(
        &self,
        doc: &mut Document,
        painter: &Painter,
        direction: Direction,
        cross: f32,
    ) -> Option<f32> {
        Some(self.child.map_or(0.0, |child| {
            crate::layout::least_length(doc, painter, child, direction, cross)
        }))
    }

    fn baseline(&self, doc: &mut Document, painter: &Painter, available: Vec2) -> Option<f32> {
        crate::layout::baseline(doc, painter, self.child?, available)
    }

    fn layout(&mut self, doc: &mut Document, painter: &Painter, rect: Rect, out: &Rects) {
        if let Some(child) = self.child {
            crate::layout::layout(doc, painter, child, rect, out);
        }
    }

    fn paint(&self, doc: &Document, painter: &Painter, rects: &Rects, _rect: Rect) {
        if let Some(child) = self.child {
            crate::paint::paint(doc, painter, rects, child);
        }
    }

    fn paints(&self) -> bool {
        false
    }

    fn children(&self) -> Vec<NodeId> {
        self.child.into_iter().collect()
    }

    fn for_each_child(&self, visit: &mut dyn FnMut(NodeId)) {
        if let Some(child) = self.child {
            visit(child);
        }
    }

    fn shows(&self, doc: &Document) -> bool {
        doc.any_shows(self.child)
    }

    fn pass_insets(&self, _doc: &Document, offered: Sides, offer: &mut dyn FnMut(NodeId, Sides)) {
        if let Some(child) = self.child {
            offer(child, offered);
        }
    }

    fn remove_child(&mut self, child: NodeId) {
        if self.child == Some(child) {
            self.child = None;
        }
    }

    fn kind(&self) -> &'static str {
        "interactive"
    }

    fn detail(&self) -> Option<String> {
        self.focus.as_ref().map(|_| "focusable".to_owned())
    }

    fn properties(&self) -> Vec<(&'static str, String)> {
        let handlers: Vec<&str> = [
            (!self.presses.primary, "press"),
            (!self.presses.secondary, "secondary press"),
            (!self.presses.middle, "middle click"),
            (self.on_hover_change.is_empty(), "hover"),
            (self.on_hover_move.is_empty(), "hover move"),
            (self.on_pointed_change.is_empty(), "pointed"),
            (self.on_pointer.is_empty(), "pointer"),
            (self.on_wheel.is_empty(), "wheel"),
            (self.on_forward.is_empty(), "forward"),
        ]
        .into_iter()
        .filter_map(|(empty, name)| (!empty).then_some(name))
        .collect();
        let states: Vec<&str> = [
            (self.hovered, "hovered"),
            (self.pointed, "pointed"),
            (self.grabs_pointer, "grabbing the pointer"),
            (self.takes_wheel, "taking the wheel"),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect();
        let focus = self.focus.as_ref().map_or_else(
            || "none".to_owned(),
            |focus| {
                let flags: Vec<&str> = [
                    (focus.tab_stop, "tab stop"),
                    (focus.yields_tab_stop, "yields tab stop"),
                    (self.press_focus, "press"),
                    (focus.ime, "ime"),
                    (focus.masked, "masked"),
                    (
                        focus.keyboard != beui_types::input::SoftKeyboard::OnPress,
                        "keyboard",
                    ),
                ]
                .into_iter()
                .filter_map(|(on, name)| on.then_some(name))
                .collect();
                match flags.is_empty() {
                    true => "focusable".to_owned(),
                    false => flags.join(", "),
                }
            },
        );
        let list = |names: Vec<&str>| match names.is_empty() {
            true => "none".to_owned(),
            false => names.join(", "),
        };
        vec![
            ("focus", focus),
            (
                "cursor",
                match (&self.cursor_image, self.cursor) {
                    (Some(image), _) => format!(
                        "image {}x{} at {},{}",
                        image.size.x, image.size.y, image.hotspot.x, image.hotspot.y
                    ),
                    (None, Some(cursor)) => format!("{cursor:?}"),
                    (None, None) => "default".to_owned(),
                },
            ),
            ("handlers", list(handlers)),
            ("state", list(states)),
        ]
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// What `Document::press_keeps_focus` answers from: the nodes with `press_focus` off and the
/// focusable ones that hear text typed, each with what is above it. What was found holds until a
/// node moves in the tree (`Arena::moves`) or one in it comes to have, or no longer has,
/// `press_focus` off or `inert` on (`look_again`), so a frame that only scrolls or draws climbs no
/// tree.
#[derive(Default)]
pub(crate) struct PressFocus {
    keepers: HashMap<NodeId, Option<Above>>,
    typed_into: HashMap<NodeId, Option<Above>>,
    /// `Arena::moves` as they were looked for last.
    moves: u64,
}

struct Above {
    /// Those with `press_focus` off, up to a frame that takes no presses.
    keepers: Vec<NodeId>,
    /// The overlays, any of which may have a window of its own.
    overlays: Vec<NodeOf<OverlayNode>>,
}

impl PressFocus {
    pub(crate) fn look_again(&mut self) {
        let above = self.keepers.values_mut();
        above
            .chain(self.typed_into.values_mut())
            .for_each(|above| *above = None);
    }

    pub(crate) fn forget(&mut self, id: NodeId) {
        self.keepers.remove(&id);
        self.typed_into.remove(&id);
    }
}

impl Document {
    pub fn create_interactive(&mut self, focusable: bool) -> NodeOf<InteractiveNode> {
        let mut node = InteractiveNode::new();
        node.focus = focusable.then(Focus::new);
        self.arena.insert(node)
    }

    pub fn set_interactive_child(&mut self, interactive: NodeOf<InteractiveNode>, child: NodeId) {
        if self.arena.get_as::<InteractiveNode>(interactive).child == Some(child) {
            return;
        }
        self.arena.get_mut_as::<InteractiveNode>(interactive).child = Some(child);
    }

    pub fn set_interactive_cursor(
        &mut self,
        id: NodeOf<InteractiveNode>,
        cursor: Option<CursorIcon>,
    ) {
        if self.arena.get_as::<InteractiveNode>(id).cursor != cursor {
            self.arena.touch_mut_as::<InteractiveNode>(id).cursor = cursor;
        }
    }

    pub fn set_interactive_cursor_image(
        &mut self,
        id: NodeOf<InteractiveNode>,
        image: Option<CursorImage>,
    ) {
        if self.arena.get_as::<InteractiveNode>(id).cursor_image != image {
            self.arena.touch_mut_as::<InteractiveNode>(id).cursor_image = image;
        }
    }

    pub fn set_interactive_locks_pointer(&mut self, id: NodeOf<InteractiveNode>, locks: bool) {
        if self.arena.get_as::<InteractiveNode>(id).locks_pointer == locks {
            return;
        }
        self.arena.touch_mut_as::<InteractiveNode>(id).locks_pointer = locks;
        if locks {
            self.pointer_lockers.borrow_mut().push(id);
        }
        self.publish_pointer_lock(false);
    }

    pub(crate) fn publish_pointer_lock(&self, reattached: bool) {
        let mut lockers = self.pointer_lockers.borrow_mut();
        lockers.retain(|locker| {
            self.arena
                .kind_of::<InteractiveNode>(locker.id())
                .is_some_and(|locker| self.arena.get_as(locker).locks_pointer)
        });
        let locked = !lockers.is_empty();
        let changed = self.pointer_locked.replace(locked) != locked;
        if (changed || (reattached && locked))
            && let Some(context) = self.context()
        {
            context.cursor().set_locked(locked);
        }
    }

    pub fn set_interactive_presses(&mut self, id: NodeOf<InteractiveNode>, presses: Presses) {
        if self.arena.get_as::<InteractiveNode>(id).presses != presses {
            self.arena.touch_mut_as::<InteractiveNode>(id).presses = presses;
        }
    }

    pub fn set_interactive_captures(&mut self, id: NodeOf<InteractiveNode>, captures: Area) {
        if self.arena.get_as::<InteractiveNode>(id).captures != captures {
            self.arena.touch_mut_as::<InteractiveNode>(id).captures = captures;
        }
    }

    pub fn set_interactive_hit_area(&mut self, id: NodeOf<InteractiveNode>, area: Area) {
        if self.arena.get_as::<InteractiveNode>(id).hit_area != area {
            self.arena.touch_mut_as::<InteractiveNode>(id).hit_area = area;
        }
    }

    /// What text typed while it has the focus goes to.
    pub fn set_interactive_on_text(
        &mut self,
        id: NodeOf<InteractiveNode>,
        on_text: Callback<String>,
    ) {
        match on_text.is_empty() {
            true => _ = self.press_focus.get_mut().typed_into.remove(&id.id()),
            false => {
                _ = self
                    .press_focus
                    .get_mut()
                    .typed_into
                    .entry(id.id())
                    .or_default()
            }
        }
        self.focus_mut(id).on_text = on_text;
    }

    pub fn set_interactive_press_focus(&mut self, id: NodeOf<InteractiveNode>, press_focus: bool) {
        if self.arena.get_as::<InteractiveNode>(id).press_focus != press_focus {
            self.arena.touch_mut_as::<InteractiveNode>(id).press_focus = press_focus;
            let in_tree = self.arena.parent(id.id()).is_some();
            let held = self.press_focus.get_mut();
            match press_focus {
                true => _ = held.keepers.remove(&id.id()),
                false => _ = held.keepers.insert(id.id(), None),
            }
            // Nothing was found yet for what is within one that is in no tree.
            if in_tree {
                held.look_again();
            }
        }
    }

    pub fn set_interactive_takes_wheel(&mut self, id: NodeOf<InteractiveNode>, takes: bool) {
        if self.arena.get_as::<InteractiveNode>(id).takes_wheel != takes {
            self.arena.touch_mut_as::<InteractiveNode>(id).takes_wheel = takes;
        }
    }

    pub fn set_interactive_grabs_pointer(&mut self, id: NodeOf<InteractiveNode>, grabs: bool) {
        if self.arena.get_as::<InteractiveNode>(id).grabs_pointer == grabs {
            return;
        }
        self.arena.touch_mut_as::<InteractiveNode>(id).grabs_pointer = grabs;
        match grabs {
            true => self.pointers.grabber = Some(id.id()),
            false if self.pointers.grabber == Some(id.id()) => self.pointers.grabber = None,
            false => {}
        }
    }

    pub fn set_interactive_takes(&mut self, id: NodeOf<InteractiveNode>, takes: FingerClaim) {
        if self.arena.get_as::<InteractiveNode>(id).takes == takes {
            return;
        }
        match (takes.moves, &takes.within) {
            (FingerMoves::Draws, area) if *area != Area::Nowhere => {
                self.drawing_surfaces.insert(id.id())
            }
            _ => self.drawing_surfaces.remove(&id.id()),
        };
        self.arena.touch_mut_as::<InteractiveNode>(id).takes = takes;
    }

    pub fn set_interactive_touch_target(&mut self, id: NodeOf<InteractiveNode>, target: Area) {
        if self.arena.get_as::<InteractiveNode>(id).touch_target != target {
            self.arena.touch_mut_as::<InteractiveNode>(id).touch_target = target;
        }
    }

    pub fn set_interactive_every_sample(&mut self, id: NodeOf<InteractiveNode>, every: bool) {
        if self.arena.get_as::<InteractiveNode>(id).every_sample == every {
            return;
        }
        self.arena.get_mut_as::<InteractiveNode>(id).every_sample = every;
        match every {
            true => self.every_sample_surfaces.insert(id.id()),
            false => self.every_sample_surfaces.remove(&id.id()),
        };
    }

    pub(crate) fn every_sample_windows(&self) -> Vec<WindowId> {
        let mut windows = Vec::new();
        for id in &self.every_sample_surfaces {
            if self.arena.contains(*id) {
                let window = self.window_of(*id);
                if !windows.contains(&window) {
                    windows.push(window);
                }
            }
        }
        windows
    }

    pub fn drawing_rects(&self, window: WindowId) -> Vec<Rect> {
        self.drawing_surfaces
            .iter()
            .filter(|id| self.arena.contains(**id) && self.window_of(**id) == window)
            .filter_map(|id| {
                let node = self
                    .arena
                    .get(*id)
                    .as_any()
                    .downcast_ref::<InteractiveNode>()?;
                Some(self.area_rects(*id, &node.takes.within))
            })
            .flatten()
            .filter(|rect| rect.is_positive())
            .collect()
    }

    pub(crate) fn area_rects(&self, id: NodeId, area: &Area) -> Vec<Rect> {
        match area {
            Area::Nowhere | Area::CaretHandles | Area::Text => Vec::new(),
            Area::Whole => self.rects.visible(&id).into_iter().collect(),
            Area::Within(region) => {
                self.rects
                    .scaled(&id)
                    .map_or_else(Vec::new, |(rect, scale)| {
                        region
                            .rects()
                            .iter()
                            .map(|local| {
                                Rect::from_min_max(
                                    rect.min + local.min.to_vec2() * scale,
                                    rect.min + local.max.to_vec2() * scale,
                                )
                            })
                            .collect()
                    })
            }
        }
    }

    pub fn set_interactive_inhibits_shortcuts(
        &mut self,
        id: NodeOf<InteractiveNode>,
        inhibits: bool,
    ) {
        if self.arena.get_as::<InteractiveNode>(id).inhibits_shortcuts != inhibits {
            self.arena
                .touch_mut_as::<InteractiveNode>(id)
                .inhibits_shortcuts = inhibits;
        }
    }

    pub fn set_interactive_clipboard_keys(&mut self, id: NodeOf<InteractiveNode>, keys: bool) {
        if self.arena.get_as::<InteractiveNode>(id).clipboard_keys != keys {
            self.arena
                .touch_mut_as::<InteractiveNode>(id)
                .clipboard_keys = keys;
        }
    }

    pub fn forwards_keys(&self) -> bool {
        crate::interact::forward::takes_keys(self)
    }

    pub fn clipboard_keys(&self) -> bool {
        let mut current = self
            .input
            .focused
            .filter(|focused| self.arena.contains(*focused));
        for _ in 0..crate::node::ANCESTOR_LIMIT {
            let Some(id) = current else {
                return false;
            };
            let claims = self
                .arena
                .get(id)
                .as_any()
                .downcast_ref::<InteractiveNode>()
                .is_some_and(|node| node.clipboard_keys);
            if claims {
                return true;
            }
            current = self.arena.parent(id);
        }
        false
    }

    pub fn set_interactive_forwards_wheel(&mut self, id: NodeOf<InteractiveNode>, forwards: bool) {
        if self.arena.get_as::<InteractiveNode>(id).forwards_wheel != forwards {
            self.arena
                .touch_mut_as::<InteractiveNode>(id)
                .forwards_wheel = forwards;
        }
    }

    pub fn set_interactive_claims(&mut self, id: NodeOf<InteractiveNode>, claims: Vec<Claim>) {
        if self.arena.get_as::<InteractiveNode>(id).claims == claims {
            return;
        }
        match claims.is_empty() {
            true => self.press_claimants.remove(&id.id()),
            false => self.press_claimants.insert(id.id()),
        };
        self.arena.touch_mut_as::<InteractiveNode>(id).claims = claims;
    }

    pub fn set_interactive_on_press_outside(
        &mut self,
        id: NodeOf<InteractiveNode>,
        on_press_outside: Callback<Pos2>,
    ) {
        match on_press_outside.is_empty() {
            true => self.outside_watchers.remove(&id.id()),
            false => self.outside_watchers.insert(id.id()),
        };
        self.arena
            .touch_mut_as::<InteractiveNode>(id)
            .on_press_outside = on_press_outside;
    }

    pub(crate) fn pressed_outside(
        &mut self,
        rects: &Rects,
        layers: &[NodeOf<OverlayNode>],
        triggered: &[NodeOf<OverlayNode>],
        window: beui_types::WindowId,
        pos: Pos2,
        primary: bool,
    ) {
        self.press_outside(layers, triggered);
        if !primary {
            return;
        }
        let outside: Vec<Callback<Pos2>> = self
            .outside_watchers
            .iter()
            .filter(|id| self.arena.contains(**id))
            .filter(|id| {
                window != self.window_of(**id)
                    || !rects
                        .visible(id)
                        .is_some_and(|rect| rect.contains_half_open(pos))
            })
            .filter_map(|id| {
                self.arena
                    .get(*id)
                    .as_any()
                    .downcast_ref::<InteractiveNode>()
                    .map(|node| node.on_press_outside)
            })
            .collect();
        for callback in outside {
            self.lend(|| callback.call(pos));
        }
    }

    /// Where a press leaves the focus where it is: the nodes of `window` with `press_focus` off,
    /// but for what is typed into inside them, which takes it (`interact::pointer::focus_target`).
    pub fn press_keeps_focus(&self, window: WindowId) -> Vec<Rect> {
        self.look_above();
        let held = self.press_focus.borrow();
        let mut typed_within: HashMap<NodeId, Vec<Rect>> = HashMap::default();
        for (id, above) in &held.typed_into {
            let keepers = above.iter().flat_map(|above| &above.keepers);
            if let Some(rect) = self.rects.visible(id) {
                for keeper in keepers {
                    typed_within.entry(*keeper).or_default().push(rect);
                }
            }
        }
        let keepers = held.keepers.iter();
        keepers
            .filter_map(|(id, above)| Some((id, above.as_ref()?, self.rects.visible(id)?)))
            .filter(|(_, above, _)| self.window_within(&above.overlays) == window)
            .flat_map(|(id, _, rect)| {
                rect.subtract(typed_within.get(id).map_or(&[], |typed_into| typed_into))
            })
            .collect()
    }

    /// Looks for what is above the nodes of `press_focus` where that is not known.
    fn look_above(&self) {
        let moves = self.arena.moves();
        let mut held = self.press_focus.borrow_mut();
        if std::mem::replace(&mut held.moves, moves) != moves {
            held.look_again();
        }
        let PressFocus {
            keepers,
            typed_into,
            ..
        } = &mut *held;
        for (id, above) in typed_into.iter_mut().filter(|(_, above)| above.is_none()) {
            *above = self.above(*id, |id| keepers.contains_key(&id));
        }
        for (id, above) in keepers.iter_mut().filter(|(_, above)| above.is_none()) {
            *above = self.above(*id, |_| false);
        }
    }

    /// `None` while `id` hangs in no tree. One that `keeps` the focus where it is itself takes
    /// nothing from those above it.
    fn above(&self, id: NodeId, keeps: impl Fn(NodeId) -> bool) -> Option<Above> {
        let mut above = Above {
            keepers: Vec::new(),
            overlays: Vec::new(),
        };
        let mut pressed = !keeps(id);
        let mut at = id;
        for _ in 0..crate::node::ANCESTOR_LIMIT {
            if !self.arena.contains(at) {
                return None;
            }
            pressed &= !self.is_inert(at);
            if pressed && keeps(at) {
                above.keepers.push(at);
            }
            above.overlays.extend(self.arena.kind_of::<OverlayNode>(at));
            if Some(at) == self.root {
                return Some(above);
            }
            at = self.arena.parent(at)?;
        }
        None
    }

    pub fn press_claims(&self, window: WindowId) -> Vec<(Modifiers, Rect)> {
        self.press_claimants
            .iter()
            .filter(|id| self.arena.contains(**id) && self.window_of(**id) == window)
            .filter_map(|id| {
                let node = self
                    .arena
                    .get(*id)
                    .as_any()
                    .downcast_ref::<InteractiveNode>()?;
                Some(
                    node.claims
                        .iter()
                        .filter(|claim| claim.modifiers.any())
                        .flat_map(|claim| {
                            self.area_rects(*id, &claim.area)
                                .into_iter()
                                .map(|rect| (claim.modifiers, rect))
                        })
                        .collect::<Vec<_>>(),
                )
            })
            .flatten()
            .filter(|(_, rect)| rect.is_positive())
            .collect()
    }
}

#[cfg(test)]
mod tests;
