use std::any::Any;
use std::rc::Rc;

use crate::painter::{Painter, Zoom};
use beui_types::Color;
use beui_types::Corners;
use beui_types::Sides;
use beui_types::layer::LayerSpace;
use beui_types::{Pos2, Rect, Vec2, pos2, vec2};

const ESCAPED: u8 = 1;

use crate::base::frame::{FrameNode, FrameStyle};
use crate::document::Document;
use crate::layer::LayerKind;
use crate::node::{Element, NodeOf, Rects};
use beui_tree::callback::Callback;
use beui_types::NodeId;
use beui_types::NodeRef;
use beui_types::WindowId;
use beui_types::{InertBelow, LayerLevel};

use beui_types::OverlayAnchor;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Pin {
    from_end: [bool; 2],
    offset: Vec2,
    size: Vec2,
}

impl Pin {
    fn new(rect: Rect, within: Rect) -> Self {
        let from_end = [
            rect.center().x > within.center().x,
            rect.center().y > within.center().y,
        ];
        let edge = pos2(
            if from_end[0] {
                within.max.x
            } else {
                within.min.x
            },
            if from_end[1] {
                within.max.y
            } else {
                within.min.y
            },
        );
        Self {
            from_end,
            offset: rect.min - edge,
            size: rect.size(),
        }
    }

    fn place(self, within: Rect) -> Rect {
        let edge = pos2(
            if self.from_end[0] {
                within.max.x
            } else {
                within.min.x
            },
            if self.from_end[1] {
                within.max.y
            } else {
                within.min.y
            },
        );
        Rect::from_min_size(edge + self.offset, self.size)
    }
}

use beui_types::Placement;

use beui_types::{WindowReport, WindowSpec};

const TIP_RADIUS: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BeakSide {
    Top,
    Bottom,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Pointing {
    side: BeakSide,
    at: f32,
}

pub struct BeakNode {
    reach: f32,
    style: FrameStyle,
    pointing: Option<Pointing>,
}

fn beak_room(reach: f32, style: &FrameStyle, rect: Rect) -> (f32, f32) {
    let radius = style.radius.largest();
    let reach = reach + outline_width(style);
    (rect.left() + radius + reach, rect.right() - radius - reach)
}

fn outline_width(style: &FrameStyle) -> f32 {
    style.outline.map_or(0.0, |outline| outline.width)
}

impl Element for BeakNode {
    fn measure(&self, _doc: &mut Document, _painter: &Painter, _available: Vec2) -> Vec2 {
        Vec2::ZERO
    }

    fn layout(&mut self, _doc: &mut Document, _painter: &Painter, _rect: Rect, _out: &Rects) {}

    fn paint(&self, doc: &Document, painter: &Painter, _rects: &Rects, rect: Rect) {
        let Some(pointing) = self.pointing.filter(|_| self.reach > 0.0) else {
            return;
        };
        // The host draws what it would point from, as panes, which have no beak.
        let effect = self.style.effect.as_ref();
        if effect.is_some_and(|effect| painter.state().effect == Some(effect.name)) {
            return;
        }
        let (lowest, highest) = beak_room(self.reach, &self.style, rect);
        if lowest > highest {
            return;
        }
        let x = (rect.left() + pointing.at).clamp(lowest, highest);
        let width = outline_width(&self.style);
        let half = (self.reach + width) / std::f32::consts::SQRT_2;
        let around = rect.expand(self.reach + 1.0);
        let (y, clip, tip) = match pointing.side {
            BeakSide::Top => (
                rect.top() + width,
                Rect::from_min_max(around.min, pos2(around.right(), rect.top() + width)),
                Corners::new(TIP_RADIUS, 0.0, 0.0, 0.0),
            ),
            BeakSide::Bottom => (
                rect.bottom() - width,
                Rect::from_min_max(pos2(around.left(), rect.bottom() - width), around.max),
                Corners::new(0.0, 0.0, TIP_RADIUS, 0.0),
            ),
        };
        let centre = pos2(x, y);
        let square = Rect::from_center_size(centre, Vec2::splat(2.0 * half));
        let turned = painter
            .with_clip_rect(clip)
            .rotated(centre, std::f32::consts::FRAC_PI_4);
        turned.rect_filled(square, tip, painter.color(doc, self.style.fill));
        if let Some(outline) = self.style.outline {
            turned.rect_stroke(
                square,
                tip,
                outline.width,
                painter.color(doc, outline.color),
            );
        }
    }

    fn children(&self) -> Vec<NodeId> {
        Vec::new()
    }

    fn remove_child(&mut self, _child: NodeId) {}

    fn kind(&self) -> &'static str {
        "beak"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

pub struct OverlayNode {
    pub(crate) content: Option<NodeId>,
    pub(crate) window: Option<WindowSpec>,
    /// Hears what the host reports of the window it shows the layer as.
    pub(crate) on_report: Callback<WindowReport>,
    pub(crate) shown_in: Option<WindowId>,
    scrim: NodeOf<FrameNode>,
    scrimmed: bool,
    dims: bool,
    pub(crate) open: bool,
    pub(crate) anchor: OverlayAnchor,
    bounds: Option<Rect>,
    anchored: Option<Rect>,
    pub(crate) anchor_rect: Option<Rect>,
    pub(crate) placed_in: Option<Rect>,
    escaped: Option<(LayerSpace, Vec2, Zoom)>,
    pinned: Option<Pin>,
    pointer: Option<NodeRef>,
    beak: NodeOf<BeakNode>,
    placement: Placement,
    pub(crate) inert_below: InertBelow,
    takes_input: bool,
    /// The node in its content that shuts presses out, on a layer that then takes no input.
    shuts_out: Option<NodeRef>,
    /// The nodes in its content that are all there is of it to what is beneath, if it is in pieces.
    pieces: Option<Vec<NodeRef>>,
    pub(crate) level: LayerLevel,
    pub(crate) contains_focus: bool,
    pub(crate) trigger: Option<NodeRef>,
    /// Hears that the layer closed because the layer it hangs from closed: a report.
    pub(crate) on_closed_with_parent: Callback<()>,
    /// Hears Escape pressed while the focus is in this layer, and says whether it took it: a
    /// report, which the layer's component decides on (`set_overlay_on_escape`).
    pub(crate) on_escape: Callback<(), bool>,
    /// Hears a press that fell outside this layer, and whether it fell on its trigger.
    pub(crate) on_press_outside: Callback<bool>,
}

impl OverlayNode {
    fn new(
        scrim: NodeOf<FrameNode>,
        beak: NodeOf<BeakNode>,
        anchor: OverlayAnchor,
        placement: Placement,
    ) -> Self {
        Self {
            content: None,
            window: None,
            on_report: Callback::empty(),
            shown_in: None,
            scrim,
            scrimmed: false,
            dims: false,
            open: false,
            anchor,
            bounds: None,
            anchored: None,
            anchor_rect: None,
            placed_in: None,
            escaped: None,
            pinned: None,
            pointer: None,
            beak,
            placement,
            inert_below: InertBelow::Everything,
            takes_input: true,
            shuts_out: None,
            pieces: None,
            level: LayerLevel::Normal,
            contains_focus: true,
            trigger: None,
            on_closed_with_parent: Callback::empty(),
            on_escape: Callback::empty(),
            on_press_outside: Callback::empty(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// How it treats input, from its mechanisms.
    pub fn kind(&self) -> LayerKind {
        LayerKind::of(self.inert_below, self.takes_input())
    }

    /// Whether it takes input itself: a layer that only shuts presses out takes none.
    pub(crate) fn takes_input(&self) -> bool {
        self.takes_input && self.shuts_out.is_none()
    }

    pub(crate) fn shuts_out(&self) -> Option<NodeId> {
        self.shuts_out.as_ref().and_then(NodeRef::try_get)
    }

    pub(crate) fn pieces(&self) -> Option<Vec<NodeId>> {
        let pieces = self.pieces.as_ref()?;
        Some(pieces.iter().filter_map(NodeRef::try_get).collect())
    }

    pub fn placement(&self) -> Placement {
        self.placement
    }

    pub(crate) fn escape_zoom(&self) -> Option<(Vec2, Zoom)> {
        self.escaped.map(|(_, by, zoom)| (by, zoom))
    }

    fn inner(&self, rect: Rect) -> Rect {
        self.escaped
            .map_or(rect, |(space, _, _)| space.to_host.rect(rect))
    }

    pub(crate) fn anchor_node(&self) -> Option<NodeId> {
        self.anchor.node().and_then(|node| node.try_get())
    }

    fn pinned_rect(&mut self, rect: Rect, within: Option<Rect>) -> Rect {
        let Some(within) = within else {
            return rect;
        };
        let pin = *self.pinned.get_or_insert_with(|| Pin::new(rect, within));
        pin.place(within)
    }
}

impl OverlayNode {
    fn place_content(
        &mut self,
        doc: &mut Document,
        painter: &Painter,
        content: NodeId,
        out: &Rects,
    ) {
        let outer_painter = painter;
        let viewport = doc.viewport_rect();
        let anchored = self.anchor_node().and_then(|id| out.get(&id));
        self.anchored = anchored;
        let target = match self.anchor.clone() {
            OverlayAnchor::Pinned { rect, .. } => Some(self.pinned_rect(rect, anchored)),
            _ => anchored,
        };
        let space = doc.escape_space(self.placement, doc.viewport_window());
        let outer = space.map_or(viewport, |space| space.area());
        self.placed_in = self.window.is_none().then_some(outer);
        let centred = space.is_some() && self.placement == Placement::Center;
        let window_anchor = match &self.anchor {
            _ if centred => viewport,
            OverlayAnchor::Node(_) => anchored.unwrap_or(outer),
            OverlayAnchor::Pinned { .. } => target.unwrap_or(outer),
            OverlayAnchor::Point(pos) => Rect::from_min_size(*pos, Vec2::ZERO),
            OverlayAnchor::Rect(rect) | OverlayAnchor::Control(rect) => *rect,
        };
        self.anchor_rect = Some(window_anchor);
        let zoomed;
        let (painter, area) = match space {
            Some(space) => {
                let scale = match space.to_host.scale.x {
                    scale if scale.is_finite() && scale > 0.0 => scale,
                    _ => 1.0,
                };
                let by = -space.to_host.origin.to_vec2() / scale;
                let zoom = Zoom {
                    scale: scale.recip(),
                    raster: scale.recip(),
                };
                let host = doc.laying_out().expect("an overlay is laid out as itself");
                zoomed =
                    doc.enter_zoomed_space(host, ESCAPED, painter, by, zoom, Rect::EVERYTHING, out);
                self.escaped = Some((space, by, zoom));
                (&zoomed, space.bounds)
            }
            None => {
                self.escaped = None;
                (painter, viewport)
            }
        };
        let area = match self.bounds.map(|bounds| area.intersect(self.inner(bounds))) {
            Some(bounded) if bounded.is_positive() => bounded,
            _ => area,
        };
        let anchor_rect = self.inner(window_anchor);
        let inside = self.placement.inside();
        let available = match (inside, self.placement) {
            (true, _) => anchor_rect.intersect(area).size().max(Vec2::ZERO),
            (false, Placement::Beside { .. }) => {
                beui_types::layer::room(area, anchor_rect, self.placement)
            }
            (false, _) => area.size(),
        };
        let measured = crate::layout::measure(doc, painter, content, available);
        let content_size = match inside {
            true => measured.min(available),
            false => measured,
        };
        let placement = match centred {
            true => Placement::CenterOn,
            false => self.placement,
        };
        let rect = beui_types::layer::resolve_rect(area, anchor_rect, placement, content_size);
        crate::layout::layout(doc, painter, content, rect, out);
        self.stand_off(doc, painter, content, rect, anchor_rect, area, out);
        self.point_at(doc, painter, anchor_rect, out);
        let painter = outer_painter;
        if self.kind() == LayerKind::BlocksParent
            && self.scrimmed
            && let Some(blocked) = anchored
        {
            crate::layout::layout(doc, painter, self.scrim.id(), blocked, out);
        }
    }

    fn pointer_frame(&self, doc: &Document) -> Option<NodeOf<FrameNode>> {
        self.pointer
            .as_ref()
            .and_then(NodeRef::try_get)
            .and_then(|id| doc.arena.kind_of::<FrameNode>(id))
    }

    fn stand_off(
        &self,
        doc: &mut Document,
        painter: &Painter,
        content: NodeId,
        rect: Rect,
        anchor: Rect,
        area: Rect,
        out: &Rects,
    ) {
        if !self.points() {
            return;
        }
        let Some(frame) = self
            .pointer_frame(doc)
            .and_then(|frame| out.get(&frame.id()))
            .map(|frame| self.inner(frame))
        else {
            return;
        };
        let shift = match (rect.top() >= anchor.bottom(), rect.bottom() <= anchor.top()) {
            (true, _) => rect.top() - frame.top(),
            (false, true) => rect.bottom() - frame.bottom(),
            (false, false) => 0.0,
        };
        let shift = match rect.height() <= area.height() {
            true => shift.clamp(area.top() - rect.top(), area.bottom() - rect.bottom()),
            false => 0.0,
        };
        if shift != 0.0 {
            crate::layout::layout(doc, painter, content, rect.translate(vec2(0.0, shift)), out);
        }
    }

    fn point_at(&self, doc: &mut Document, painter: &Painter, anchor: Rect, out: &Rects) {
        let beak = self.beak;
        let frame = self.pointer_frame(doc);
        let placed = frame
            .and_then(|frame| out.get(&frame.id()))
            .map(|frame| self.inner(frame));
        let style = frame.map_or_else(FrameStyle::default, |frame| {
            doc.arena.get_as::<FrameNode>(frame).style.clone()
        });
        let reach = doc.arena.get_as::<BeakNode>(beak).reach;
        let pointing = placed.and_then(|rect| {
            if !self.points() {
                return None;
            }
            let (lowest, highest) = beak_room(reach, &style, rect);
            let centre = anchor.center().x;
            if centre < lowest || centre > highest {
                return None;
            }
            let side = match (rect.top() >= anchor.bottom(), rect.bottom() <= anchor.top()) {
                (true, _) => BeakSide::Top,
                (false, true) => BeakSide::Bottom,
                (false, false) => return None,
            };
            Some(Pointing {
                side,
                at: centre - rect.left(),
            })
        });
        let held = doc.arena.get_as::<BeakNode>(beak);
        if held.pointing != pointing || held.style != style {
            let node = doc.arena.paint_mut_as::<BeakNode>(beak);
            node.pointing = pointing;
            node.style = style;
        }
        if let Some(rect) = placed {
            crate::layout::layout(doc, painter, beak.id(), rect, out);
        }
    }

    /// Whether the content stands off its anchor by its pointer frame and points a beak at it:
    /// above or below its anchor, where the beak can point.
    fn points(&self) -> bool {
        matches!(
            self.placement,
            Placement::Beside { side, .. } if side.vertical()
        )
    }

    /// Whether a scrim covers what it covers, a clear one too (`Document::set_overlay_scrim`).
    pub fn scrimmed(&self) -> bool {
        self.scrimmed
    }

    /// Whether its scrim dims what it covers.
    pub fn dims(&self) -> bool {
        self.dims
    }

    pub(crate) fn scrim_covers(&self) -> bool {
        match self.kind() {
            LayerKind::BlocksAll => true,
            LayerKind::BlocksParent | LayerKind::Pass | LayerKind::Inert => self.scrimmed,
        }
    }

    fn anchor_moved(&self, out: &Rects) -> bool {
        self.anchor_node()
            .and_then(|id| out.get(&id))
            .is_some_and(|rect| self.anchored != Some(rect))
    }
}

impl Element for OverlayNode {
    fn paints_from_layout(&self) -> bool {
        false
    }

    fn collapsed(&self) -> bool {
        true
    }

    fn measure(&self, _doc: &mut Document, _painter: &Painter, _available: Vec2) -> Vec2 {
        Vec2::ZERO
    }

    fn layout(&mut self, doc: &mut Document, painter: &Painter, _rect: Rect, out: &Rects) {
        if !self.open {
            return;
        }
        let Some(content) = self.content else {
            return;
        };
        let real = self
            .window
            .as_ref()
            .filter(|window| doc.hosts_window(window));
        let shown_in = self.shown_in.and_then(|window| doc.shown_window(window));
        let painter = &painter.ctx().window_painter(match (real, shown_in) {
            (Some(window), _) => window.id,
            (None, Some(window)) => window,
            (None, None) => doc.viewport_window(),
        });
        if let Some(window) = real {
            let size = match window.fit {
                Some(max) => doc.fitted_size_of(window.id).unwrap_or(max),
                None => painter
                    .ctx()
                    .windows()
                    .size(window.id)
                    .unwrap_or(window.size),
            };
            let rect = doc.clear_within(window.id, Rect::from_min_size(Pos2::ZERO, size));
            self.placed_in = None;
            doc.laying_out_window(window.id, rect, |doc| {
                crate::layout::layout(doc, painter, content, rect, out);
            });
            return;
        }
        let outer = shown_in.map(|window| {
            let viewport = doc.window_viewport(window);
            doc.swap_window_viewport(viewport)
        });
        let viewport = doc.viewport_rect();
        // One that dims goes on dimming once it blocks nothing, as it leaves.
        if self.scrim_covers() && self.kind() != LayerKind::BlocksParent {
            let window = doc.viewport_window();
            let space = doc.escape_space(self.placement, window);
            let covered = match (self.placement, space) {
                // One held to an edge of all its host shows covers all of that.
                (Placement::Edge(_), Some(space)) => {
                    space.to_host.inverse_rect(space.reach(self.placement))
                }
                _ => doc.with_insets(window, viewport),
            };
            crate::layout::layout(doc, painter, self.scrim.id(), covered, out);
        }
        self.place_content(doc, painter, content, out);
        if let Some(outer) = outer {
            doc.swap_window_viewport(outer);
        }
    }

    fn paint(&self, _doc: &Document, _painter: &Painter, _rects: &Rects, _rect: Rect) {}

    fn paints(&self) -> bool {
        false
    }

    fn children(&self) -> Vec<NodeId> {
        let mut children = vec![self.scrim.id()];
        children.extend(self.content);
        children.push(self.beak.id());
        children
    }

    /// A window of its own offers what it holds what it keeps clear beside that, and one held to an
    /// edge the insets of what it is held to the edge of.
    fn pass_insets(&self, doc: &Document, _offered: Sides, offer: &mut dyn FnMut(NodeId, Sides)) {
        let Some(content) = self.content else {
            return;
        };
        let held = match &self.window {
            Some(window) => doc.hosts_window(window),
            None => matches!(self.placement, Placement::Edge(_)),
        };
        if !held {
            return;
        }
        offer(
            content,
            match self.escaped {
                Some((space, _, _)) => space.insets,
                None => doc.insets_of(doc.window_of(content)),
            },
        );
    }

    fn remove_child(&mut self, child: NodeId) {
        if self.content == Some(child) {
            self.content = None;
        }
    }

    fn pointer_children(&self, _doc: &Document) -> Vec<NodeId> {
        Vec::new()
    }

    fn live_children(&self) -> Vec<NodeId> {
        match self.open {
            true => self.children(),
            false => Vec::new(),
        }
    }

    fn kind(&self) -> &'static str {
        "overlay"
    }

    fn detail(&self) -> Option<String> {
        Some(if self.open { "open" } else { "closed" }.to_owned())
    }

    fn properties(&self) -> Vec<(&'static str, String)> {
        vec![
            ("open", self.open.to_string()),
            ("kind", format!("{:?}", self.kind())),
            ("level", format!("{:?}", self.level)),
            ("placement", format!("{:?}", self.placement)),
            (
                "anchor",
                match &self.anchor {
                    OverlayAnchor::Node(_) => "node".to_owned(),
                    OverlayAnchor::Pinned { rect, .. } => format!(
                        "pinned to a node from {}, {} to {}, {}",
                        rect.min.x, rect.min.y, rect.max.x, rect.max.y
                    ),
                    OverlayAnchor::Point(point) => format!("{}, {}", point.x, point.y),
                    OverlayAnchor::Rect(rect) | OverlayAnchor::Control(rect) => format!(
                        "{}, {} to {}, {}",
                        rect.min.x, rect.min.y, rect.max.x, rect.max.y
                    ),
                },
            ),
            ("contains focus", self.contains_focus.to_string()),
            (
                "window",
                self.window
                    .as_ref()
                    .map_or_else(|| "none".to_owned(), |window| format!("{:?}", window.id)),
            ),
            ("reports", (!self.on_press_outside.is_empty()).to_string()),
        ]
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Document {
    fn overlay_anchor_moved(&self, overlay: NodeOf<OverlayNode>, out: &Rects) -> bool {
        out.contains_key(&overlay.id())
            && !self.is_culled(overlay.id())
            && self.arena.get_as(overlay).anchor_moved(out)
    }

    pub(crate) fn relay_moved_overlays(&mut self) -> bool {
        let rects = Rc::clone(&self.rects);
        let moved: Vec<NodeOf<OverlayNode>> = self
            .open_overlays()
            .into_iter()
            .filter(|overlay| self.overlay_anchor_moved(*overlay, &rects))
            .collect();
        for overlay in &moved {
            self.arena.invalidate_node(*overlay);
        }
        !moved.is_empty()
    }

    pub(crate) fn place_moved_overlays(&mut self, ctx: &crate::context::Context, out: &Rects) {
        for overlay in self.open_overlays() {
            if !self.overlay_anchor_moved(overlay, out) {
                continue;
            }
            let window = self.window_of(overlay.id());
            let painter = ctx.window_painter(window);
            let Some(content) = self.arena.get_as(overlay).content else {
                continue;
            };
            let viewport = self.window_viewport(window);
            let mut element = self.arena.take(overlay);
            let outer = self.enter_measure(overlay.id());
            let held = self.swap_window_viewport(viewport);
            if let Some(node) = element.as_any_mut().downcast_mut::<OverlayNode>() {
                node.place_content(self, &painter, content, out);
            }
            self.swap_window_viewport(held);
            self.leave_measure(outer);
            self.arena.put_back(overlay, element);
            self.forget_placing();
        }
    }

    pub fn create_overlay(
        &mut self,
        anchor: OverlayAnchor,
        placement: Placement,
    ) -> NodeOf<OverlayNode> {
        let scrim = self.create_frame();
        let beak = self.arena.insert(BeakNode {
            reach: 0.0,
            style: FrameStyle::default(),
            pointing: None,
        });
        self.arena
            .insert(OverlayNode::new(scrim, beak, anchor, placement))
    }

    pub fn set_overlay_content(&mut self, overlay: NodeOf<OverlayNode>, content: Option<NodeId>) {
        if self.arena.get_as::<OverlayNode>(overlay).content != content {
            self.arena.get_mut_as::<OverlayNode>(overlay).content = content;
            self.layers_changed();
        }
    }

    pub fn set_overlay_window(&mut self, overlay: NodeOf<OverlayNode>, window: Option<WindowSpec>) {
        if self.arena.get_as::<OverlayNode>(overlay).window == window {
            return;
        }
        let reshaped = self
            .arena
            .get_as::<OverlayNode>(overlay)
            .window
            .as_ref()
            .map(|held| held.id)
            != window.as_ref().map(|window| window.id);
        if let Some(window) = &window {
            self.windows.note(window.id, overlay);
        }
        self.arena.get_mut_as::<OverlayNode>(overlay).window = window;
        if reshaped {
            self.layers_changed();
        }
    }

    pub fn set_overlay_on_report(
        &mut self,
        overlay: NodeOf<OverlayNode>,
        on_report: Callback<WindowReport>,
    ) {
        self.arena.state_mut_as::<OverlayNode>(overlay).on_report = on_report;
    }

    pub fn content_of_overlay(&self, node: NodeId) -> Option<NodeId> {
        let overlay = self.overlay_of(node)?;
        self.overlay_content(overlay)
    }

    pub fn overlay_of(&self, node: NodeId) -> Option<NodeOf<OverlayNode>> {
        let node = match self.arena.kind_of::<crate::base::portal::PortalNode>(node) {
            Some(portal) => {
                self.arena
                    .get_as::<crate::base::portal::PortalNode>(portal)
                    .child?
            }
            None => node,
        };
        self.arena.kind_of::<OverlayNode>(node)
    }

    pub(crate) fn overlay_window(&self, overlay: NodeOf<OverlayNode>) -> Option<&WindowSpec> {
        self.arena.get_as::<OverlayNode>(overlay).window.as_ref()
    }

    pub fn set_overlay_anchor(&mut self, overlay: NodeOf<OverlayNode>, anchor: OverlayAnchor) {
        if self.arena.get_as::<OverlayNode>(overlay).anchor != anchor {
            let node = self.arena.get_mut_as::<OverlayNode>(overlay);
            node.anchor = anchor;
            node.pinned = None;
        }
    }

    pub fn set_overlay_bounds(&mut self, overlay: NodeOf<OverlayNode>, bounds: Option<Rect>) {
        if self.arena.get_as::<OverlayNode>(overlay).bounds != bounds {
            self.arena.get_mut_as::<OverlayNode>(overlay).bounds = bounds;
        }
    }

    pub fn set_overlay_pointer(&mut self, overlay: NodeOf<OverlayNode>, pointer: Option<NodeRef>) {
        if self.arena.get_as::<OverlayNode>(overlay).pointer != pointer {
            self.arena.get_mut_as::<OverlayNode>(overlay).pointer = pointer;
        }
    }

    pub fn set_overlay_beak(&mut self, overlay: NodeOf<OverlayNode>, reach: f32) {
        let beak = self.arena.get_as::<OverlayNode>(overlay).beak;
        if self.arena.get_as::<BeakNode>(beak).reach != reach {
            self.arena.paint_mut_as::<BeakNode>(beak).reach = reach;
        }
    }

    pub fn overlay_beak(&self, overlay: NodeOf<OverlayNode>) -> Option<NodeId> {
        Some(self.arena.get_as::<OverlayNode>(overlay).beak.id())
    }

    /// Where the beak paints its tip, from the left of its pointer frame, or `None` while it
    /// points at nothing: what the next paint draws, not what layout last asked for.
    pub fn overlay_beak_points_at(&self, overlay: NodeOf<OverlayNode>) -> Option<f32> {
        let beak = self.arena.get_as::<OverlayNode>(overlay).beak;
        let node = self.arena.get_as::<BeakNode>(beak);
        node.pointing
            .filter(|_| node.reach > 0.0)
            .map(|pointing| pointing.at)
    }

    /// The colour of its scrim, `None` for an overlay with none. A clear one still keeps input
    /// from what it covers and makes the layer modal, as any does, and is not painted.
    pub fn set_overlay_scrim(&mut self, overlay: NodeOf<OverlayNode>, color: Option<Color>) {
        let scrimmed = color.is_some();
        let color = color.unwrap_or(Color::TRANSPARENT);
        let node = self.arena.get_as::<OverlayNode>(overlay);
        let (scrim, dims) = (node.scrim, !color.is_clear());
        // Its frame paints it: only whether there is one, and it dims, has the overlay laid out
        // again.
        if (node.scrimmed, node.dims) != (scrimmed, dims) {
            let node = self.arena.get_mut_as::<OverlayNode>(overlay);
            (node.scrimmed, node.dims) = (scrimmed, dims);
            self.layers_changed();
        }
        self.set_frame_color(scrim, color);
    }

    pub fn set_overlay_scrim_radius(&mut self, overlay: NodeOf<OverlayNode>, radius: f32) {
        let scrim = self.arena.get_as::<OverlayNode>(overlay).scrim;
        let style = self.arena.get_as::<FrameNode>(scrim).style.clone();
        self.set_frame_style(
            scrim,
            FrameStyle {
                radius: Corners::all(radius),
                ..style
            },
        );
    }

    pub fn set_overlay_placement(&mut self, overlay: NodeOf<OverlayNode>, placement: Placement) {
        let held = self.arena.get_as::<OverlayNode>(overlay).placement;
        if held != placement {
            self.arena.get_mut_as::<OverlayNode>(overlay).placement = placement;
            if held.escapes() != placement.escapes() {
                self.layers_changed();
            }
        }
    }

    pub fn set_overlay_contains_focus(
        &mut self,
        overlay: NodeOf<OverlayNode>,
        contains_focus: bool,
    ) {
        if self.arena.get_as::<OverlayNode>(overlay).contains_focus != contains_focus {
            self.arena
                .state_mut_as::<OverlayNode>(overlay)
                .contains_focus = contains_focus;
            // An open layer that starts or stops trapping keeps the focus it gives back.
            if self.arena.get_as::<OverlayNode>(overlay).open {
                self.set_layer_scope_traps(overlay.id(), contains_focus);
            }
            self.layers_changed();
        }
    }

    pub fn set_overlay_inert_below(
        &mut self,
        overlay: NodeOf<OverlayNode>,
        inert_below: InertBelow,
    ) {
        if self.arena.get_as::<OverlayNode>(overlay).inert_below != inert_below {
            self.arena.get_mut_as::<OverlayNode>(overlay).inert_below = inert_below;
            self.layers_changed();
        }
    }

    pub fn set_overlay_takes_input(&mut self, overlay: NodeOf<OverlayNode>, takes_input: bool) {
        if self.arena.get_as::<OverlayNode>(overlay).takes_input != takes_input {
            self.arena.get_mut_as::<OverlayNode>(overlay).takes_input = takes_input;
            self.layers_changed();
        }
    }

    /// A layer on its way out gives the focus back at once, not as it is gone, and takes it again
    /// if it opens again first.
    pub fn set_overlay_shuts_out(&mut self, overlay: NodeOf<OverlayNode>, node: Option<NodeRef>) {
        let held = self.arena.get_as::<OverlayNode>(overlay);
        if held.shuts_out != node {
            let (open, traps) = (held.open, held.contains_focus);
            let turned = held.shuts_out.is_some() != node.is_some();
            let leaves = node.is_some();
            self.arena.get_mut_as::<OverlayNode>(overlay).shuts_out = node;
            self.layers_changed();
            match leaves {
                _ if !(open && turned) => {}
                true => self.leave_scope(overlay.id()),
                false => {
                    self.return_to_scope(overlay.id(), traps);
                    self.redirect_blocked_focus();
                }
            }
        }
    }

    pub fn set_overlay_pieces(
        &mut self,
        overlay: NodeOf<OverlayNode>,
        pieces: Option<Vec<NodeRef>>,
    ) {
        if self.arena.get_as::<OverlayNode>(overlay).pieces != pieces {
            self.arena.get_mut_as::<OverlayNode>(overlay).pieces = pieces;
            self.layers_changed();
        }
    }

    pub fn set_overlay_shown_in(&mut self, overlay: NodeOf<OverlayNode>, window: Option<WindowId>) {
        if self.arena.get_as::<OverlayNode>(overlay).shown_in != window {
            self.arena.get_mut_as::<OverlayNode>(overlay).shown_in = window;
            self.layers_changed();
        }
    }

    pub fn set_overlay_level(&mut self, overlay: NodeOf<OverlayNode>, level: LayerLevel) {
        if self.arena.get_as::<OverlayNode>(overlay).level != level {
            self.arena.get_mut_as::<OverlayNode>(overlay).level = level;
            self.layers_changed();
        }
    }

    pub fn set_overlay_trigger(&mut self, overlay: NodeOf<OverlayNode>, trigger: Option<NodeRef>) {
        self.arena.get_mut_as::<OverlayNode>(overlay).trigger = trigger;
    }

    pub fn set_overlay_on_closed_with_parent(
        &mut self,
        overlay: NodeOf<OverlayNode>,
        closed: Callback<()>,
    ) {
        self.arena
            .state_mut_as::<OverlayNode>(overlay)
            .on_closed_with_parent = closed;
    }

    pub fn set_overlay_on_escape(
        &mut self,
        overlay: NodeOf<OverlayNode>,
        on_escape: Callback<(), bool>,
    ) {
        self.arena.state_mut_as::<OverlayNode>(overlay).on_escape = on_escape;
    }

    pub fn set_overlay_on_press_outside(
        &mut self,
        overlay: NodeOf<OverlayNode>,
        on_press_outside: Callback<bool>,
    ) {
        self.arena
            .state_mut_as::<OverlayNode>(overlay)
            .on_press_outside = on_press_outside;
    }

    pub fn is_overlay_open(&self, overlay: NodeId) -> bool {
        self.overlay_of(overlay)
            .is_some_and(|overlay| self.arena.get_as(overlay).open)
    }

    /// The colour it dims what it covers in, if it does.
    pub(crate) fn overlay_dims(&self, overlay: NodeOf<OverlayNode>) -> Option<Color> {
        let node = self.arena.get_as::<OverlayNode>(overlay);
        (node.dims).then(|| self.arena.get_as::<FrameNode>(node.scrim).style.fill)
    }

    /// The frame over what the overlay covers, which `set_overlay_scrim` colours.
    pub fn overlay_scrim(&self, overlay: NodeOf<OverlayNode>) -> NodeId {
        self.arena.get_as::<OverlayNode>(overlay).scrim.id()
    }

    pub fn overlay_content(&self, overlay: NodeOf<OverlayNode>) -> Option<NodeId> {
        self.arena.get_as::<OverlayNode>(overlay).content
    }

    pub(crate) fn on_overlay_trigger(&self, overlay: NodeOf<OverlayNode>, pos: Pos2) -> bool {
        self.overlay_trigger_rect(overlay)
            .is_some_and(|rect| rect.contains_half_open(pos))
    }

    pub(crate) fn overlay_trigger_rect(&self, overlay: NodeOf<OverlayNode>) -> Option<Rect> {
        let held = self.arena.get_as::<OverlayNode>(overlay);
        if let OverlayAnchor::Control(rect) = held.anchor {
            return Some(rect);
        }
        let trigger = held.trigger.as_ref().and_then(NodeRef::try_get)?;
        self.node_rect(trigger)
    }
}
