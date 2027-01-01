use std::any::Any;

use crate::base::overlay::OverlayNode;
use crate::document::Document;
use crate::node::{Element, NodeOf, Outlined, Rects, SpaceId};
use crate::painter::Painter;
use beui_types::Align;
use beui_types::Color;
use beui_types::Corners;
use beui_types::Direction;
use beui_types::NodeId;
use beui_types::Palette;
use beui_types::PixelGrid;
use beui_types::{Rect, Vec2, pos2, vec2};

use beui_types::insets::FrameInsets;
use beui_types::{Align2, Extent, InsetSides, Outline, Sides};
use beui_types::{Effect, EffectPane, EffectPart, WindowId};

#[derive(Clone, PartialEq, Debug)]
pub struct FrameStyle {
    pub fill: Color,
    /// What it is in an effect its host draws in place of its fill and outline, where the window
    /// has one that does (`Windows::hosted_effect`).
    pub effect: Option<Effect>,
    pub radius: Corners,
    pub outline: Option<Outline>,
}

impl Default for FrameStyle {
    fn default() -> Self {
        Self {
            fill: Color::TRANSPARENT,
            effect: None,
            radius: Corners::all(0.0),
            outline: None,
        }
    }
}

pub struct FrameNode {
    pub child: Option<NodeId>,
    pub width: Extent,
    pub height: Extent,
    pub aspect_ratio: Option<f32>,
    pub padding: Sides,
    pub align: Align2,
    pub style: FrameStyle,
    pub translate: Vec2,
    /// Whether it was given a translation, so that it moves its child, by none too.
    moves: bool,
    /// The translation its child was last laid out by.
    laid_by: Vec2,
    /// How far in its padding put its child when it was laid out.
    laid_inset: Vec2,
    pub rotate: f32,
    pub opacity: f32,
    /// What the colour variables of what it holds are drawn as.
    palette: Option<Palette>,
    pub fade_edges: Sides,
    /// Whether it clips what it holds to itself, by its corners.
    pub clip: bool,
    /// Laid out at no size, drawing nothing, and given no spacing in a list (`Element::collapsed`).
    pub collapsed: bool,
    /// Left out of the accessibility tree, with all it holds.
    pub inert: bool,
    /// Whether it passes on no insets from outside it (`FrameInsets::surface`).
    pub(crate) surface: bool,
    /// The sides it takes the insets it is offered on.
    pub(crate) takes_insets: InsetSides,
    /// What it takes of them, as last worked out (`document/insets.rs`).
    pub(crate) insets_taken: Sides,
    mask: Option<SpaceId>,
    /// Holds control flow's one child (`create_host`): focusing it focuses that child.
    host: bool,
}

impl FrameNode {
    fn floor_width(&self, doc: &Document, inner: f32) -> f32 {
        self.floor(doc, Direction::Horizontal, inner)
    }

    fn floor(&self, doc: &Document, direction: Direction, inner: f32) -> f32 {
        let padding = self.padding(doc.pixel_grid()).amount();
        let (width, padding) = match direction {
            Direction::Horizontal => (self.width, padding.x),
            Direction::Vertical => (self.height, padding.y),
        };
        let length = (inner + padding).max(0.0);
        let length = match (width.exact, width.fraction) {
            (Some(exact), _) => length.min(exact),
            (None, Some(_)) => 0.0,
            (None, None) => length,
        };
        let length = width.max.map_or(length, |max| length.min(max));
        let length = width.min.map_or(length, |min| length.max(min));
        (length - direction.main(self.insets_taken.amount())).max(0.0)
    }

    fn insets(&self, grid: PixelGrid) -> FrameInsets {
        FrameInsets {
            padding: self.padding(grid),
            takes: self.takes_insets,
            surface: self.surface,
            width: self.width,
            height: self.height,
        }
    }

    pub(crate) fn moved(&self, grid: PixelGrid) -> Vec2 {
        grid.snap_vec(self.translate)
    }

    fn off_screen(&self, painter: &Painter, rects: &Rects, rect: Rect) -> bool {
        let clip = painter.clip_rect();
        !rect.intersects(clip)
            && self.child.is_none_or(|child| {
                rects
                    .placed(&child)
                    .is_none_or(|placed| !placed.rect.intersects(clip))
            })
    }

    /// Whether it is a pane that is the edge of what the frame around it holds.
    pub(crate) fn is_edge(&self) -> bool {
        let effect = self.style.effect.as_ref();
        effect.is_some_and(|effect| matches!(effect.part, EffectPart::Pane { edge: true, .. }))
    }

    /// Whether it draws nothing, itself or what it holds.
    pub(crate) fn shows_nothing(&self) -> bool {
        self.opacity <= 0.0 || self.collapsed
    }

    fn faded(&self) -> bool {
        self.opacity < 1.0 || self.fade_edges != Sides::ZERO
    }

    fn paint_box(&self, doc: &Document, painter: &Painter, rects: &Rects, rect: Rect) {
        let effect = self.style.effect.as_ref();
        if let Some(effect) = effect.filter(|effect| painter.state().effect == Some(effect.name)) {
            // The effect shows through its window from under it, whatever the window drew there,
            // and so does what lies between panes of it.
            match &effect.part {
                EffectPart::Gap if self.style.fill.is_clear() => {}
                // As its fill would be: rounded at some of its corners only.
                EffectPart::Gap if self.style.radius != Corners::all(self.style.radius.least()) => {
                    painter
                        .with_round_clip(rect, self.style.radius)
                        .punch(rect, 0.0);
                }
                EffectPart::Pane { .. } | EffectPart::Gap => {
                    painter.punch(rect, self.style.radius.least());
                }
            }
            self.paint_child(doc, painter, rects, rect);
            self.paint_outline(doc, painter, rect, |outline| outline.over_effect);
            return;
        }
        if !self.style.fill.is_clear() {
            painter.rect_filled(rect, self.style.radius, painter.color(doc, self.style.fill));
        }
        self.paint_child(doc, painter, rects, rect);
        self.paint_outline(doc, painter, rect, |_| true);
    }

    fn paint_child(&self, doc: &Document, painter: &Painter, rects: &Rects, rect: Rect) {
        let Some(child) = self.child else {
            return;
        };
        let held;
        let painter = match self
            .palette
            .filter(|palette| doc.preferences().has(*palette))
        {
            Some(palette) => {
                held = painter.in_palette(palette);
                &held
            }
            None => painter,
        };
        let cut;
        let painter = match self.clip {
            true => {
                cut = painter.with_round_clip(rect, self.style.radius);
                &cut
            }
            false => painter,
        };
        crate::paint::paint(doc, painter, rects, child);
    }

    fn paint_outline(
        &self,
        doc: &Document,
        painter: &Painter,
        rect: Rect,
        drawn: impl FnOnce(&Outline) -> bool,
    ) {
        if let Some(outline) = self.style.outline.filter(drawn) {
            painter.rect_stroke(
                rect.expand(outline.offset),
                self.style.radius,
                outline.width,
                painter.color(doc, outline.color),
            );
        }
    }

    /// The pane of an effect with `params` it is, going `reach` past its edges, the frame being at
    /// `rect` in its window, `shown` of it seen and what it lies on in `palette`.
    fn pane(
        &self,
        doc: &Document,
        params: &[u8],
        reach: Sides,
        rect: Rect,
        shown: Rect,
        palette: Option<Palette>,
    ) -> EffectPane {
        let grid = doc.pixel_grid();
        let whole = self.box_rect(grid, rect).translate(self.moved(grid));
        let shown = whole.intersect(shown);
        // A side cut off reaches no further, and its corners are square.
        let [left, top, right, bottom] = [
            shown.min.x <= whole.min.x,
            shown.min.y <= whole.min.y,
            shown.max.x >= whole.max.x,
            shown.max.y >= whole.max.y,
        ];
        let past = reach;
        let reach = |whole: bool, reach: f32| if whole { reach } else { 0.0 };
        let radius = self.style.radius;
        let fill = doc.preferences().resolve_color(self.style.fill, palette);
        EffectPane {
            rect: Rect::from_min_max(
                shown.min - vec2(reach(left, past.left), reach(top, past.top)),
                shown.max + vec2(reach(right, past.right), reach(bottom, past.bottom)),
            ),
            radii: [
                reach(left && top, radius.top_left),
                reach(right && top, radius.top_right),
                reach(right && bottom, radius.bottom_right),
                reach(left && bottom, radius.bottom_left),
            ],
            fill: fill.to_array(),
            params: params.to_vec(),
        }
    }

    fn padding(&self, grid: PixelGrid) -> Sides {
        snapped(self.padding, grid)
    }

    fn size(&self, grid: PixelGrid, available: Vec2) -> Vec2 {
        let size = grid.snap_vec(vec2(
            self.width.offered(available.x),
            self.height.offered(available.y),
        ));
        match self.aspect_ratio {
            Some(ratio) if ratio > 0.0 => {
                let least = vec2(
                    self.width.min.unwrap_or(0.0),
                    self.height.min.unwrap_or(0.0),
                );
                let least = cover(least, ratio);
                // Rounded to pixels it is a little off the ratio, and would lose some of its width.
                let across = grid.snap(size.x / ratio) == size.y;
                let down = grid.snap(size.y * ratio) == size.x;
                match across || down {
                    true => size.max(grid.snap_vec(least)),
                    false => grid.snap_vec(contain(size, ratio).max(least)),
                }
            }
            _ => size,
        }
    }

    fn box_rect(&self, grid: PixelGrid, rect: Rect) -> Rect {
        let size = self.size(grid, rect.size());
        match self.aspect_ratio {
            Some(ratio) if ratio > 0.0 => centered(grid, rect, size),
            _ => Rect::from_min_size(rect.min, size),
        }
    }

    fn content_rect(
        &self,
        doc: &mut Document,
        painter: &Painter,
        child: NodeId,
        inner: Rect,
    ) -> Rect {
        let grid = doc.pixel_grid();
        if self.align == Align2::STRETCH {
            return crate::layout::stretched(doc, painter, child, inner, true, true);
        }
        // One measure at the whole inner size serves both axes: a stretched axis whose
        // child sizes itself takes its measured length, as `layout::stretched` would,
        // without measuring again at a shrunk rect the cache has never seen.
        let measured = crate::layout::measure(doc, painter, child, inner.size());
        let own_width = crate::layout::sizes_itself(doc, child, Direction::Horizontal);
        let own_height = crate::layout::sizes_itself(doc, child, Direction::Vertical);
        let place = |align: Align, room: f32, length: f32, own: bool| -> (f32, f32) {
            let length = length.min(room);
            match align {
                Align::Stretch if own => (0.0, length),
                Align::Stretch => (0.0, room),
                Align::Start | Align::Baseline => (0.0, length),
                Align::Center => (grid.snap((room - length) / 2.0), length),
                Align::End => (room - length, length),
            }
        };
        let (x, width) = place(self.align.horizontal, inner.width(), measured.x, own_width);
        let (y, height) = place(self.align.vertical, inner.height(), measured.y, own_height);
        Rect::from_min_size(inner.min + vec2(x, y), vec2(width, height))
    }
}

fn contain(size: Vec2, ratio: f32) -> Vec2 {
    let width = size.x.min(size.y * ratio);
    vec2(width, width / ratio)
}

fn cover(size: Vec2, ratio: f32) -> Vec2 {
    let width = size.x.max(size.y * ratio);
    vec2(width, width / ratio)
}

fn centered(grid: PixelGrid, rect: Rect, size: Vec2) -> Rect {
    let offset = grid.snap_vec((rect.size() - size) * 0.5);
    Rect::from_min_size(rect.min + offset, size)
}

impl Default for FrameNode {
    fn default() -> Self {
        Self {
            child: None,
            width: Extent::default(),
            height: Extent::default(),
            aspect_ratio: None,
            padding: Sides::default(),
            align: Align2::STRETCH,
            style: FrameStyle::default(),
            translate: Vec2::ZERO,
            moves: false,
            laid_by: Vec2::ZERO,
            laid_inset: Vec2::ZERO,
            rotate: 0.0,
            opacity: 1.0,
            palette: None,
            fade_edges: Sides::ZERO,
            clip: false,
            collapsed: false,
            inert: false,
            surface: false,
            takes_insets: InsetSides::NONE,
            insets_taken: Sides::ZERO,
            mask: None,
            host: false,
        }
    }
}

impl FrameNode {
    fn child_available(&self, available: Vec2, padding: Vec2) -> Vec2 {
        let constrained = vec2(
            self.width.offered_to_content(available.x),
            self.height.offered_to_content(available.y),
        );
        (constrained - padding).max(Vec2::ZERO)
    }
}

impl Element for FrameNode {
    fn paints_from_layout(&self) -> bool {
        false
    }

    fn collapsed(&self) -> bool {
        self.collapsed
    }

    fn measure(&self, doc: &mut Document, painter: &Painter, available: Vec2) -> Vec2 {
        if self.collapsed {
            return Vec2::ZERO;
        }
        let taken = self.insets_taken.amount();
        let available = available + taken;
        if self.width.scales_with(available.x) || self.height.scales_with(available.y) {
            doc.note_offer_dependent();
        }
        let grid = doc.pixel_grid();
        let padding = self.padding(grid).amount();
        let inner = match self.child {
            Some(child) => {
                let available = self.child_available(available, padding);
                crate::layout::measure(doc, painter, child, available)
            }
            None => Vec2::ZERO,
        };
        let padded = (inner + padding).max(Vec2::ZERO);
        let size = grid.snap_vec(vec2(
            self.width.within(available.x, padded.x),
            self.height.within(available.y, padded.y),
        ));
        let size = match self.aspect_ratio {
            Some(ratio) if ratio > 0.0 => grid.snap_vec(cover(size, ratio)),
            _ => size,
        };
        (size - taken).max(Vec2::ZERO)
    }

    fn min_width(&self, doc: &mut Document, painter: &Painter) -> f32 {
        if self.collapsed {
            return 0.0;
        }
        let inner = self
            .child
            .map_or(0.0, |child| crate::layout::min_width(doc, painter, child));
        self.floor_width(doc, inner)
    }

    fn least_length(
        &self,
        doc: &mut Document,
        painter: &Painter,
        direction: Direction,
        cross: f32,
    ) -> Option<f32> {
        if self.collapsed {
            return Some(0.0);
        }
        let extent = match direction {
            Direction::Horizontal => self.width,
            Direction::Vertical => self.height,
        };
        if extent.exact.is_some() || extent.fraction.is_some() {
            return None;
        }
        let grid = doc.pixel_grid();
        let padding = self.padding(grid).amount();
        let inner = self.child.map_or(0.0, |child| {
            let available = direction.axes(f32::INFINITY, cross) + self.insets_taken.amount();
            let offered = self.child_available(available, padding);
            let (_, cross) = direction.main_and_cross(offered);
            crate::layout::least_length(doc, painter, child, direction, cross)
        });
        Some(self.floor(doc, direction, inner))
    }

    fn baseline(&self, doc: &mut Document, painter: &Painter, available: Vec2) -> Option<f32> {
        if self.collapsed {
            return None;
        }
        let child = self.child?;
        let grid = doc.pixel_grid();
        let padding = self.padding(grid);
        let taken = self.insets_taken;
        let offered = self.child_available(available + taken.amount(), padding.amount());
        let baseline = crate::layout::baseline(doc, painter, child, offered)?;
        let offset = match self.align.vertical {
            Align::Center | Align::End => {
                let size = crate::layout::measure(doc, painter, child, offered);
                let height = self.measure(doc, painter, available).y + taken.amount().y;
                let room = height - padding.amount().y;
                let spare = (room - size.y).max(0.0);
                match self.align.vertical {
                    Align::Center => grid.snap(spare / 2.0),
                    _ => spare,
                }
            }
            _ => 0.0,
        };
        Some(padding.top + offset + baseline - taken.top)
    }

    fn layout(&mut self, doc: &mut Document, painter: &Painter, rect: Rect, out: &Rects) {
        if self.collapsed {
            return;
        }
        if let Some(child) = self.child {
            let grid = doc.pixel_grid();
            let padding = self.padding(grid);
            self.laid_inset = padding.start();
            self.laid_by = self.moved(grid);
            let outer = self.box_rect(grid, rect);
            let inner = Rect::from_min_max(
                outer.min + padding.start(),
                outer.max - vec2(padding.right, padding.bottom),
            );
            let content = self.content_rect(doc, painter, child, inner);
            if self.moves {
                doc.hold_child(child, content.min);
            }
            let content = content.translate(self.laid_by);
            match self.clip {
                true => {
                    let within = painter.with_clip_rect(outer.translate(self.laid_by));
                    crate::layout::layout(doc, &within, child, content, out);
                }
                false => crate::layout::layout(doc, painter, child, content, out),
            }
        }
    }

    fn shows(&self, doc: &Document) -> bool {
        !self.collapsed && (!self.host || doc.any_shows(self.child))
    }

    fn pass_insets(&self, doc: &Document, offered: Sides, offer: &mut dyn FnMut(NodeId, Sides)) {
        if let Some(child) = self.child {
            offer(child, self.insets(doc.pixel_grid()).passed(offered));
        }
    }

    fn taken_insets(&self) -> Sides {
        match self.collapsed {
            true => Sides::ZERO,
            false => self.insets_taken,
        }
    }

    fn relayout_boundary(&self) -> bool {
        self.width.exact.is_some() && self.height.exact.is_some()
    }

    fn sizes_itself(&self, _doc: &Document, axis: Direction) -> bool {
        let extent = match axis {
            Direction::Horizontal => self.width,
            Direction::Vertical => self.height,
        };
        extent.exact.is_none() && extent.fraction.is_some()
    }

    fn paint(&self, doc: &Document, painter: &Painter, rects: &Rects, rect: Rect) {
        if self.shows_nothing() {
            return;
        }
        let grid = doc.pixel_grid();
        let moved = self.moved(grid);
        let rect = self.box_rect(grid, rect).translate(moved);
        if moved != Vec2::ZERO && self.off_screen(painter, rects, rect) {
            return;
        }
        let turned;
        let painter = match self.rotate == 0.0 {
            true => painter,
            false => {
                turned = painter.rotated(rect.center(), self.rotate);
                &turned
            }
        };
        let faded;
        let painter = match (self.faded(), self.mask) {
            (true, Some(mask)) => {
                let Sides {
                    left,
                    top,
                    right,
                    bottom,
                } = self.fade_edges;
                faded = painter.faded(mask, rect, [left, top, right, bottom], self.opacity);
                &faded
            }
            _ => painter,
        };
        self.paint_box(doc, painter, rects, rect);
    }

    fn turns_children(&self) -> bool {
        self.rotate != 0.0
    }

    fn children(&self) -> Vec<NodeId> {
        self.child.into_iter().collect()
    }

    fn for_each_child(&self, visit: &mut dyn FnMut(NodeId)) {
        if let Some(child) = self.child {
            visit(child);
        }
    }

    fn remove_child(&mut self, child: NodeId) {
        if self.child == Some(child) {
            self.child = None;
        }
    }

    fn pointer_children(&self, _doc: &Document) -> Vec<NodeId> {
        self.child.into_iter().collect()
    }

    fn scroll_anchor_shift(&self) -> Option<Vec2> {
        (self.rotate == 0.0).then_some(self.laid_by)
    }

    fn scroll_anchor_inset(&self) -> Vec2 {
        self.laid_inset
    }

    fn kind(&self) -> &'static str {
        "frame"
    }

    fn outline(&self, grid: PixelGrid, rect: Rect) -> Option<Outlined> {
        let outline = self.style.outline.filter(|outline| {
            outline.offset > 0.0 && outline.width > 0.0 && !outline.color.is_clear()
        })?;
        let inner = self.box_rect(grid, rect).translate(self.moved(grid));
        Some(Outlined {
            inner,
            outer: inner.expand(outline.offset),
        })
    }

    fn detail(&self) -> Option<String> {
        if self.style.fill.is_clear() {
            return None;
        }
        let Some(fill) = self.style.fill.as_literal() else {
            return Some(self.style.fill.describe());
        };
        let [red, green, blue, _] = fill.to_array();
        Some(format!("#{red:02x}{green:02x}{blue:02x}"))
    }

    fn properties(&self) -> Vec<(&'static str, String)> {
        let padding = self.padding;
        let radius = self.style.radius;
        vec![
            ("width", extent_label(self.width)),
            ("height", extent_label(self.height)),
            (
                "aspect ratio",
                self.aspect_ratio
                    .map_or_else(|| "none".to_owned(), |ratio| ratio.to_string()),
            ),
            ("padding", sides_label(padding)),
            (
                "align",
                format!("{:?} {:?}", self.align.horizontal, self.align.vertical),
            ),
            ("fill", self.style.fill.describe()),
            (
                "outline",
                self.style.outline.map_or_else(
                    || "none".to_owned(),
                    |outline| {
                        format!(
                            "{} {} offset {}",
                            outline.width,
                            outline.color.describe(),
                            outline.offset
                        )
                    },
                ),
            ),
            (
                "radius",
                format!(
                    "{} {} {} {}",
                    radius.top_left, radius.top_right, radius.bottom_right, radius.bottom_left
                ),
            ),
            ("takes insets", format!("{:?}", self.takes_insets)),
            ("insets taken", sides_label(self.insets_taken)),
            (
                "translate",
                format!("{} {}", self.translate.x, self.translate.y),
            ),
            ("rotate", self.rotate.to_string()),
            ("opacity", self.opacity.to_string()),
            (
                "palette",
                (self.palette).map_or("none", Palette::name).to_owned(),
            ),
            ("fade edges", sides_label(self.fade_edges)),
            ("clip", self.clip.to_string()),
        ]
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn sides_label(sides: Sides) -> String {
    format!(
        "{} {} {} {}",
        sides.left, sides.top, sides.right, sides.bottom
    )
}

fn extent_label(extent: Extent) -> String {
    let parts: Vec<String> = [
        extent.exact.map(|exact| exact.to_string()),
        extent
            .fraction
            .map(|fraction| format!("{}%", fraction * 100.0)),
        extent.min.map(|min| format!("min {min}")),
        extent.max.map(|max| format!("max {max}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    match parts.is_empty() {
        true => "intrinsic".to_owned(),
        false => parts.join(" "),
    }
}

impl Document {
    pub fn create_frame(&mut self) -> NodeOf<FrameNode> {
        let frame = self.arena.insert(FrameNode::default());
        if let Some(node) = self
            .arena
            .state_mut(frame)
            .as_any_mut()
            .downcast_mut::<FrameNode>()
        {
            node.mask = Some(SpaceId::of(frame.id()));
        }
        frame
    }

    pub(crate) fn create_host_frame(&mut self) -> NodeOf<FrameNode> {
        let frame = self.create_frame();
        self.arena.downcast_mut(frame).host = true;
        frame
    }

    /// The node that takes focus for `node`: the child a host frame holds, through any hosts
    /// nested in it, or `node` itself.
    pub fn hosted(&self, mut node: NodeId) -> NodeId {
        while let Some(frame) = self.arena.made_as::<FrameNode>(node) {
            let frame = self.arena.get_as(frame);
            match (frame.host, frame.child) {
                (true, Some(child)) => node = child,
                _ => break,
            }
        }
        node
    }

    pub fn set_frame_child(&mut self, frame: NodeOf<FrameNode>, child: Option<NodeId>) {
        if self.contains(frame) && self.arena.get_as::<FrameNode>(frame).child != child {
            self.arena.get_mut_as::<FrameNode>(frame).child = child;
        }
    }

    pub fn set_frame_width(&mut self, frame: NodeOf<FrameNode>, width: Extent) {
        if self.arena.get_as::<FrameNode>(frame).width != width {
            self.arena.get_mut_as::<FrameNode>(frame).width = width;
        }
    }

    pub fn set_frame_height(&mut self, frame: NodeOf<FrameNode>, height: Extent) {
        if self.arena.get_as::<FrameNode>(frame).height != height {
            self.arena.get_mut_as::<FrameNode>(frame).height = height;
        }
    }

    pub fn set_frame_aspect_ratio(&mut self, frame: NodeOf<FrameNode>, ratio: Option<f32>) {
        if self.arena.get_as::<FrameNode>(frame).aspect_ratio != ratio {
            self.arena.get_mut_as::<FrameNode>(frame).aspect_ratio = ratio;
        }
    }

    pub fn set_frame_padding(&mut self, frame: NodeOf<FrameNode>, padding: Sides) {
        if self.arena.get_as::<FrameNode>(frame).padding != padding {
            self.arena.get_mut_as::<FrameNode>(frame).padding = padding;
        }
    }

    pub fn set_frame_align(&mut self, frame: NodeOf<FrameNode>, align: Align2) {
        if self.arena.get_as::<FrameNode>(frame).align != align {
            self.arena.get_mut_as::<FrameNode>(frame).align = align;
        }
    }

    /// The panes in `window` of the effect its host draws, as last painted, by their frames and in
    /// its points: what the host draws under it. In no order. An opacity or a turn of what a pane
    /// is in reaches none of it, but one in what shows nothing is not there, nor one in a layer that
    /// escapes the window.
    pub(crate) fn effect_panes(&self, window: WindowId) -> Vec<(NodeId, EffectPane)> {
        let Some(hosted) = self.painted_effects.windows.get(&window) else {
            return Vec::new();
        };
        self.panes_where(hosted, |node| {
            let escaped = |overlay| self.escapes.paint_window(overlay).is_some();
            self.window_of(node) == window
                && self
                    .shows_in(node)
                    .is_some_and(|layer| !layer.is_some_and(escaped))
        })
    }

    /// `effect_panes` of the layer of `overlay`, which escapes its window.
    pub(crate) fn escaped_panes(
        &self,
        hosted: &str,
        overlay: NodeOf<OverlayNode>,
    ) -> Vec<(NodeId, EffectPane)> {
        self.panes_where(hosted, |node| self.shows_in(node) == Some(Some(overlay)))
    }

    fn panes_where(
        &self,
        hosted: &str,
        shows: impl Fn(NodeId) -> bool,
    ) -> Vec<(NodeId, EffectPane)> {
        let panes = self.effect_panes.iter().filter_map(|frame| {
            let node = self.arena.kind_of::<FrameNode>(*frame)?;
            let shown = self.rects.visible(frame)?;
            if !shown.is_positive() || !shows(*frame) {
                return None;
            }
            let frame = self.arena.get_as::<FrameNode>(node);
            let effect = frame.style.effect.as_ref()?;
            if effect.name != hosted {
                return None;
            }
            let EffectPart::Pane { params, reach, .. } = &effect.part else {
                return None;
            };
            let rect = self.node_rect(node)?;
            let palette = self.paint_cache.borrow().palette(node.id());
            let pane = frame.pane(self, params, *reach, rect, shown, palette);
            Some((node.id(), pane))
        });
        panes.collect()
    }

    /// The overlay whose layer `node` shows in, or none of the window's own. None at all if it is,
    /// or is within its layer in, a frame that shows nothing.
    fn shows_in(&self, node: NodeId) -> Option<Option<NodeOf<OverlayNode>>> {
        let mut at = Some(node);
        while let Some(node) = at {
            if let Some(overlay) = self.arena.kind_of::<OverlayNode>(node) {
                return Some(Some(overlay));
            }
            let frame = self.arena.kind_of::<FrameNode>(node);
            if frame.is_some_and(|frame| self.arena.get_as(frame).shows_nothing()) {
                return None;
            }
            at = self.arena.parent(node);
        }
        Some(None)
    }

    pub fn set_frame_style(&mut self, frame: NodeOf<FrameNode>, style: FrameStyle) {
        if self.arena.get_as::<FrameNode>(frame).style != style {
            match &style.effect {
                Some(Effect {
                    part: EffectPart::Pane { .. },
                    ..
                }) => self.effect_panes.insert(frame.id()),
                _ => self.effect_panes.remove(&frame.id()),
            };
            self.arena.paint_mut_as::<FrameNode>(frame).style = style;
        }
    }

    pub fn set_frame_translate(&mut self, frame: NodeOf<FrameNode>, translate: Vec2) {
        let held = self.arena.get_as::<FrameNode>(frame);
        if !held.moves || held.translate != translate {
            // A translate moves the frame's child within the frame's own rect, so a frame laid
            // out already lays out again alone; one not yet placed has no rect to do it in.
            let node = match self.arena.unplaced(frame.id()) {
                true => self.arena.get_mut_as::<FrameNode>(frame),
                false => self.arena.relayout_alone_mut_as::<FrameNode>(frame),
            };
            node.moves = true;
            node.translate = translate;
        }
    }

    pub fn set_frame_rotate(&mut self, frame: NodeOf<FrameNode>, rotate: f32) {
        if self.arena.get_as::<FrameNode>(frame).rotate != rotate {
            self.arena.paint_mut_as::<FrameNode>(frame).rotate = rotate;
        }
    }

    pub fn set_frame_opacity(&mut self, frame: NodeOf<FrameNode>, opacity: f32) {
        let opacity = match opacity.is_finite() {
            true => opacity.clamp(0.0, 1.0),
            false => 1.0,
        };
        if self.arena.get_as::<FrameNode>(frame).opacity != opacity {
            self.arena.paint_mut_as::<FrameNode>(frame).opacity = opacity;
        }
    }

    pub fn set_frame_palette(&mut self, frame: NodeOf<FrameNode>, palette: Option<Palette>) {
        if self.arena.get_as::<FrameNode>(frame).palette != palette {
            self.arena.paint_mut_as::<FrameNode>(frame).palette = palette;
        }
    }

    /// Whether `node` is a frame kept with what it holds from being read, reached with Tab or
    /// pressed.
    pub fn is_inert(&self, node: NodeId) -> bool {
        let node = self.arena.get(node).as_any();
        let frame = node.downcast_ref::<FrameNode>();
        frame.is_some_and(|frame| frame.inert)
    }

    /// Whether `node` is within such a frame.
    /// The radii of the corners of `node` that lie on a round corner of what clips it (`Frame clip`),
    /// so that what a host shows there is rounded as what the document paints is.
    pub fn round_clip_of(&self, node: NodeId) -> Corners {
        let ends = |rect: Rect| {
            let Rect { min, max } = rect;
            [min, pos2(max.x, min.y), max, pos2(min.x, max.y)]
        };
        let Some(own) = self.node_rect(node).map(ends) else {
            return Corners::ZERO;
        };
        let mut radii = [0.0_f32; 4];
        for above in std::iter::successors(self.arena.parent(node), |node| self.arena.parent(*node))
        {
            let frame = self.arena.kind_of::<FrameNode>(above);
            let frame = frame.map(|frame| self.arena.get_as::<FrameNode>(frame));
            let Some((frame, rect)) = frame.filter(|frame| frame.clip).zip(self.node_rect(above))
            else {
                continue;
            };
            let clip = frame.style.radius.fitted(rect).to_array();
            for (corner, at) in ends(rect).into_iter().enumerate() {
                if own[corner].distance(at) < 0.5 {
                    radii[corner] = radii[corner].max(clip[corner]);
                }
            }
        }
        let [top_left, top_right, bottom_right, bottom_left] = radii;
        Corners::new(top_left, top_right, bottom_right, bottom_left)
    }

    pub fn is_in_inert(&self, node: NodeId) -> bool {
        std::iter::successors(Some(node), |node| self.arena.parent(*node))
            .any(|node| self.is_inert(node))
    }

    pub fn set_frame_inert(&mut self, frame: NodeOf<FrameNode>, inert: bool) {
        if self.arena.get_as::<FrameNode>(frame).inert != inert {
            self.arena.get_mut_as::<FrameNode>(frame).inert = inert;
            self.arena.changed_above(frame.id(), self.root);
        }
    }

    pub fn set_frame_collapsed(&mut self, frame: NodeOf<FrameNode>, collapsed: bool) {
        if self.arena.get_as::<FrameNode>(frame).collapsed != collapsed {
            self.arena.get_mut_as::<FrameNode>(frame).collapsed = collapsed;
        }
    }

    pub fn set_frame_fade_edges(&mut self, frame: NodeOf<FrameNode>, edges: Sides) {
        if self.arena.get_as::<FrameNode>(frame).fade_edges != edges {
            self.arena.paint_mut_as::<FrameNode>(frame).fade_edges = edges;
        }
    }

    pub fn set_frame_clip(&mut self, frame: NodeOf<FrameNode>, clip: bool) {
        if self.arena.get_as::<FrameNode>(frame).clip != clip {
            self.arena.get_mut_as::<FrameNode>(frame).clip = clip;
        }
    }

    pub fn set_frame_color(&mut self, frame: NodeOf<FrameNode>, color: impl Into<Color>) {
        let color = color.into();
        if self.arena.get_as::<FrameNode>(frame).style.fill != color {
            self.arena.paint_mut_as::<FrameNode>(frame).style.fill = color;
        }
    }

    /// Says that `frame` is a surface, which passes on no insets from outside it.
    pub fn set_frame_surface(&mut self, frame: NodeOf<FrameNode>, surface: bool) {
        if self.arena.get_as::<FrameNode>(frame).surface != surface {
            self.arena.get_mut_as::<FrameNode>(frame).surface = surface;
        }
    }
}

fn snapped(sides: Sides, grid: PixelGrid) -> Sides {
    Sides {
        left: grid.snap(sides.left),
        top: grid.snap(sides.top),
        right: grid.snap(sides.right),
        bottom: grid.snap(sides.bottom),
    }
}
