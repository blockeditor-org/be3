use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::context::Context;
use crate::display::{Display, Group};
use crate::document::Document;
use crate::drawing::Drawing;
use crate::fade::Fade;
use crate::node::{SpaceId, SpaceTransform};
use crate::path::PathPaint;
use crate::pictured::{Pictured, TextureImage};
use crate::round::Round;
use beui_text_layout::Galley;
use beui_text_layout::rich::{RichLayout, RichRun, Shaper, SpanKind};
use beui_types::Color32;
use beui_types::Image;
use beui_types::NodeId;
use beui_types::Palette;
use beui_types::PixelGrid;
use beui_types::{FillRule, Path, PathStyle, Stroke};
use beui_types::{FontId, TextLayout, TextRun};
use beui_types::{Piece, RichOptions};
use beui_types::{Pos2, Rect, Rotation, Vec2, pos2};

use beui_types::Corners;

/// Where a run's underline sits below its baseline, its strikethrough above it, and how thick
/// each is, in ems of the run's font.
const SPAN_UNDERLINE_OFFSET: f32 = 0.12;
const SPAN_STRIKE_OFFSET: f32 = 0.32;
const SPAN_LINE_THICKNESS: f32 = 1.0 / 16.0;

#[derive(Clone, PartialEq)]
pub enum Shape {
    Rect {
        rect: Rect,
        corner_radius: Corners,
        stroke_width: f32,
        color: Color32,
        rotation: Rotation,
        clip: Rect,
    },
    Text {
        origin: Pos2,
        galley: Galley,
        scale: f32,
        color: Color32,
        rotation: Rotation,
        clip: Rect,
    },
    Image {
        rect: Rect,
        source: Rect,
        image: Pictured,
        tint: Color32,
        corner_radius: f32,
        smooth: bool,
        rotation: Rotation,
        clip: Rect,
    },
    Line {
        from: Pos2,
        to: Pos2,
        width: f32,
        color: Color32,
        clip: Rect,
    },
    Punch {
        rect: Rect,
        corner_radius: f32,
        rotation: Rotation,
        clip: Rect,
    },
    Drawing {
        rect: Rect,
        drawing: Drawing,
        clip: Rect,
    },
    Path {
        path: Rc<PathPaint>,
        scale: f32,
        offset: Vec2,
        color: Color32,
        rotation: Rotation,
        clip: Rect,
    },
}

impl Shape {
    pub fn same_look(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Text {
                    origin,
                    galley,
                    scale,
                    color,
                    rotation,
                    clip,
                },
                Self::Text {
                    origin: other_origin,
                    galley: other_galley,
                    scale: other_scale,
                    color: other_color,
                    rotation: other_rotation,
                    clip: other_clip,
                },
            ) => {
                origin == other_origin
                    && scale == other_scale
                    && color == other_color
                    && rotation == other_rotation
                    && clip == other_clip
                    && galley.same_layout(other_galley)
            }
            _ => self == other,
        }
    }
}

pub struct Scope {
    pub parent: Option<Rc<Scope>>,
    pub group: Group,
    pub id: u64,
}

impl Scope {
    pub fn chain(scope: &Option<Rc<Scope>>) -> Vec<&Scope> {
        let mut chain = Vec::new();
        let mut current = scope.as_deref();
        while let Some(scope) = current {
            chain.push(scope);
            current = scope.parent.as_deref();
        }
        chain.reverse();
        chain
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Zoom {
    pub scale: f32,
    pub raster: f32,
}

impl Zoom {
    pub const NONE: Self = Self {
        scale: 1.0,
        raster: 1.0,
    };
}

static SCOPES: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PainterState {
    pub clip: Rect,
    pub space_clip: Rect,
    pub origin: Vec2,
    pub scale: f32,
    pub raster: f32,
    /// What the window it draws in is laid out at.
    pub pixels_per_point: f32,
    pub space: Option<SpaceId>,
    pub scroll: Option<SpaceId>,
    pub rotation: Rotation,
    /// What it draws colour variables as, where that is not what the document says.
    pub palette: Option<Palette>,
    /// The effect the host draws under what it draws on.
    pub effect: Option<&'static str>,
}

impl PainterState {
    pub fn settles(self, other: Self) -> bool {
        self.clip == other.clip
            && self.space == other.space
            && self.rotation == other.rotation
            && self.pixels_per_point == other.pixels_per_point
            && self.palette == other.palette
            && self.effect == other.effect
    }

    pub fn sees(self, other: Self) -> bool {
        self.space_clip == other.space_clip
            && self.origin == other.origin
            && self.scale == other.scale
    }

    pub fn to_screen(self, rect: Rect) -> Rect {
        SpaceTransform {
            offset: self.origin,
            scale: self.scale,
        }
        .rect(rect)
    }

    pub fn to_local(self, rect: Rect) -> Rect {
        SpaceTransform {
            offset: self.origin,
            scale: self.scale,
        }
        .local_rect(rect)
    }

    fn inside(self, clip: Rect, space_clip: Rect, offset: Vec2, scale: f32) -> Self {
        let local = |rect: Rect| match scale == 1.0 {
            true => rect.translate(-offset),
            false => rect.translate(-offset).scaled(scale.recip()),
        };
        let rotation = match scale == 1.0 {
            true => self.rotation.translate(-offset),
            false => self.rotation.translate(-offset).scaled(scale.recip()),
        };
        Self {
            clip: local(clip),
            space_clip: local(space_clip),
            origin: self.origin + offset * self.scale,
            scale: self.scale * scale,
            rotation,
            ..self
        }
    }

    pub fn within(self, group: &Group) -> Self {
        match *group {
            Group::Clip(clip) => Self {
                clip: self.clip.intersect(clip),
                ..self
            },
            Group::Round(round) => Self {
                clip: self.clip.intersect(round.bounds()),
                ..self
            },
            Group::Scroll {
                space,
                viewport,
                offset,
                scale,
                raster,
            } => Self {
                space: Some(space),
                scroll: Some(space),
                raster: self.raster * raster,
                ..self.inside(
                    Rect::EVERYTHING,
                    self.space_clip.intersect(viewport),
                    offset,
                    scale,
                )
            },
            Group::Transform { offset, scale } => Self {
                space: None,
                ..self.inside(
                    self.clip,
                    self.space_clip.intersect(self.clip),
                    offset,
                    scale,
                )
            },
            Group::Mask { .. } | Group::Filter(_) => self,
        }
    }
}

thread_local! {
    static COLORS: std::cell::RefCell<Option<(Rc<beui_types::ColorSheet>, beui_types::ColorScheme)>> =
        const { std::cell::RefCell::new(None) };
}

pub(crate) fn with_colors<R>(
    colors: Rc<beui_types::ColorSheet>,
    scheme: beui_types::ColorScheme,
    run: impl FnOnce() -> R,
) -> R {
    let held = COLORS.with(|current| current.replace(Some((colors, scheme))));
    let result = run();
    COLORS.with(|colors| *colors.borrow_mut() = held);
    result
}

#[derive(Clone)]
pub struct Painter {
    context: Context,
    state: PainterState,
    scope: Option<Rc<Scope>>,
}

/// What lays out and paints a window, whose own pixels per point apply while it is held
/// (`Context::window_painter`).
pub(crate) struct WindowPainter {
    pub(crate) painter: Painter,
    pub(crate) outer: Option<f32>,
}

impl std::ops::Deref for WindowPainter {
    type Target = Painter;

    fn deref(&self) -> &Painter {
        &self.painter
    }
}

impl Drop for WindowPainter {
    fn drop(&mut self) {
        self.painter.context.leave_window(self.outer);
    }
}

impl Painter {
    pub fn resolve_color(&self, color: beui_types::Color) -> Color32 {
        if let Some(color) = color.as_literal() {
            return color;
        }
        COLORS.with(|colors| match &*colors.borrow() {
            Some((colors, scheme)) => colors.resolve(color, self.state.palette, *scheme),
            None => color.resolve(|_| None),
        })
    }

    /// What `color` is drawn as here, in `doc`.
    pub(crate) fn color(&self, doc: &Document, color: beui_types::Color) -> Color32 {
        doc.preferences().resolve_color(color, self.state.palette)
    }

    pub fn new(context: Context, clip: Rect) -> Self {
        let pixels_per_point = context.pixels_per_point();
        Self {
            context,
            state: PainterState {
                clip,
                space_clip: Rect::EVERYTHING,
                origin: Vec2::ZERO,
                scale: 1.0,
                raster: 1.0,
                pixels_per_point,
                space: None,
                scroll: None,
                rotation: Rotation::NONE,
                palette: None,
                effect: None,
            },
            scope: None,
        }
    }

    pub fn resumed(context: Context, state: PainterState) -> Self {
        Self {
            context,
            state,
            scope: None,
        }
    }

    pub fn state(&self) -> PainterState {
        self.state
    }

    fn with(&self, state: PainterState) -> Self {
        Self {
            context: self.context.clone(),
            state,
            scope: self.scope.clone(),
        }
    }

    fn grouped(&self, group: Group) -> Self {
        Self {
            context: self.context.clone(),
            state: self.state.within(&group),
            scope: Some(Rc::new(Scope {
                parent: self.scope.clone(),
                group,
                id: SCOPES.fetch_add(1, Ordering::Relaxed),
            })),
        }
    }

    pub fn entered(&self, node: NodeId, rect: Rect) -> Self {
        let translation = rect.min.to_vec2();
        let state = self.state;
        Self {
            context: self.context.clone(),
            state: PainterState {
                clip: Rect::EVERYTHING,
                space_clip: state
                    .space_clip
                    .intersect(state.clip)
                    .translate(-translation),
                origin: state.origin + translation * state.scale,
                space: Some(SpaceId::of(node)),
                rotation: state.rotation.translate(-translation),
                ..state
            },
            scope: None,
        }
    }

    pub fn shifted(&self, space: SpaceId, by: Vec2, clip: Rect) -> Self {
        self.zoomed(space, by, Zoom::NONE, clip)
    }

    pub fn zoomed(&self, space: SpaceId, by: Vec2, zoom: Zoom, clip: Rect) -> Self {
        self.grouped(Group::Scroll {
            space,
            viewport: self.state.clip.intersect(self.state.rotation.bounds(clip)),
            offset: by,
            scale: zoom.scale,
            raster: zoom.raster,
        })
    }

    pub fn faded(&self, space: SpaceId, rect: Rect, widths: [f32; 4], opacity: f32) -> Self {
        self.grouped(Group::Mask {
            space,
            fade: Fade::new(rect, widths),
            opacity: match opacity.is_finite() {
                true => opacity.clamp(0.0, 1.0),
                false => 1.0,
            },
        })
    }

    pub fn transformed(&self, offset: Vec2, scale: f32) -> Self {
        self.grouped(Group::Transform { offset, scale })
    }

    /// For a drawing that paints in document coordinates (through a camera, as the
    /// infinite canvas does) rather than relative to the rect it was handed.
    pub fn in_document(&self) -> Self {
        self.context.note_space_read();
        let scale = self.state.scale.recip();
        self.grouped(Group::Transform {
            offset: -self.state.origin * scale,
            scale,
        })
    }

    pub fn ctx(&self) -> &Context {
        &self.context
    }

    /// What of the node's space is visible, in that space. Asking marks the node as
    /// depending on its place, so it is laid out or painted again when that changes.
    pub fn clip_rect(&self) -> Rect {
        self.context.note_space_read();
        self.state.clip.intersect(self.state.space_clip)
    }

    /// Where the node's space starts in document coordinates. Asking marks the node
    /// as depending on its place, as `clip_rect` does.
    pub fn origin(&self) -> Vec2 {
        self.context.note_space_read();
        self.state.origin
    }

    pub fn to_screen(&self, rect: Rect) -> Rect {
        self.context.note_space_read();
        self.state.to_screen(rect)
    }

    pub fn to_local(&self, rect: Rect) -> Rect {
        self.context.note_space_read();
        self.state.to_local(rect)
    }

    pub fn pixel_grid(&self) -> PixelGrid {
        PixelGrid::new(self.state.pixels_per_point)
    }

    pub fn with_clip_rect(&self, clip: Rect) -> Self {
        match clip == Rect::EVERYTHING {
            true => self.with(self.state),
            false => self.grouped(Group::Clip(self.state.rotation.bounds(clip))),
        }
    }

    /// Clips to `rect` with its corners rounded, and turned as what is painted is.
    pub fn with_round_clip(&self, rect: Rect, corners: Corners) -> Self {
        let (corners, rotation) = (corners.fitted(rect), self.state.rotation);
        match corners == Corners::ZERO && !rotation.turns() {
            true => self.with_clip_rect(rect),
            false => self.grouped(Group::Round(Round {
                rect,
                corners,
                rotation,
            })),
        }
    }

    pub fn rotated(&self, pivot: Pos2, angle: f32) -> Self {
        self.with(PainterState {
            rotation: self.state.rotation.then(Rotation::new(pivot, angle)),
            ..self.state
        })
    }

    /// For what its host draws `effect` under.
    pub(crate) fn over_effect(&self, effect: Option<&'static str>) -> Self {
        self.with(PainterState {
            effect,
            ..self.state
        })
    }

    /// For what lies on a surface that has `palette`.
    pub fn in_palette(&self, palette: Palette) -> Self {
        self.with(PainterState {
            palette: Some(palette),
            ..self.state
        })
    }

    pub fn rotation(&self) -> Rotation {
        self.state.rotation
    }

    /// Draws `display`, what a node drew before, as it was, moved `at`.
    pub(crate) fn picture(&self, display: &Rc<Display>, at: Vec2) {
        self.context.paint_picture(&self.scope, display, at);
    }

    pub fn paint_child(&self, id: NodeId, at: Vec2) {
        self.context.paint_child(&self.scope, id, at);
    }

    fn push(&self, shape: Shape) {
        self.context.push_in(&self.scope, shape);
    }

    pub fn layout(&self, text: impl Into<String>, font: FontId, wrap_width: f32) -> Galley {
        self.context
            .layout(&text.into(), font, TextLayout::wrapped(wrap_width))
    }

    pub fn layout_runs(&self, runs: &[TextRun], layout: TextLayout) -> Galley {
        let scale = self.context.pixels_per_point();
        self.context.layout_runs(runs, layout, scale)
    }

    pub fn rich_layout(&self, pieces: &[Piece], options: RichOptions) -> RichLayout {
        RichLayout::new(pieces, options, &mut PainterShaper(self))
    }

    /// Paints `layout`'s text runs at `origin`, each in the colour and decorations (underline,
    /// strikethrough) `paint_of` gives it.
    pub fn rich_runs(
        &self,
        layout: &RichLayout,
        origin: Vec2,
        paint_of: impl Fn(&RichRun) -> (Color32, bool, bool),
    ) {
        for line in &layout.lines {
            for run in &line.runs {
                let Some(galley) = run
                    .galley
                    .as_ref()
                    .filter(|_| !matches!(run.kind, SpanKind::Blank(_)))
                else {
                    continue;
                };
                let left = origin.x + line.run_left(run);
                let (color, underline, strikethrough) = paint_of(run);
                let decorated = run.kind == SpanKind::Text;
                self.galley(
                    pos2(left, origin.y + line.run_top(run)),
                    galley.clone(),
                    color,
                );
                let size = run.style.font.size;
                let thickness = (size * SPAN_LINE_THICKNESS).max(1.0);
                let baseline = origin.y + line.top + line.baseline;
                let decorate = |y: f32| {
                    self.rect_filled(
                        Rect::from_min_size(pos2(left, y), Vec2::new(run.width, thickness)),
                        0.0,
                        color,
                    );
                };
                if underline && decorated {
                    decorate(baseline + (size * SPAN_UNDERLINE_OFFSET).max(1.0));
                }
                if strikethrough && decorated {
                    decorate(baseline - size * SPAN_STRIKE_OFFSET);
                }
            }
        }
    }

    pub fn rect_filled(
        &self,
        rect: Rect,
        corner_radius: impl Into<Corners>,
        color: impl Into<beui_types::Color>,
    ) {
        let color = self.resolve_color(color.into());
        if color.alpha() == 0 {
            return;
        }
        self.push(Shape::Rect {
            rect,
            corner_radius: corner_radius.into().fitted(rect),
            stroke_width: 0.0,
            color,
            rotation: self.state.rotation,
            clip: Rect::EVERYTHING,
        });
    }

    pub fn rect_stroke(
        &self,
        rect: Rect,
        corner_radius: impl Into<Corners>,
        width: f32,
        color: impl Into<beui_types::Color>,
    ) {
        let color = self.resolve_color(color.into());
        if color.alpha() == 0 || width <= 0.0 {
            return;
        }
        self.push(Shape::Rect {
            rect,
            corner_radius: corner_radius.into().fitted(rect.expand(width)),
            stroke_width: width,
            color,
            rotation: self.state.rotation,
            clip: Rect::EVERYTHING,
        });
    }

    pub fn line(&self, from: Pos2, to: Pos2, width: f32, color: impl Into<beui_types::Color>) {
        let color = self.resolve_color(color.into());
        if color.alpha() == 0 || width <= 0.0 {
            return;
        }
        self.push(Shape::Line {
            from: self.state.rotation.apply(from),
            to: self.state.rotation.apply(to),
            width,
            color,
            clip: Rect::EVERYTHING,
        });
    }

    pub fn image(
        &self,
        rect: Rect,
        source: Rect,
        image: &Image,
        tint: impl Into<beui_types::Color>,
        corner_radius: f32,
        smooth: bool,
    ) {
        let tint = self.resolve_color(tint.into());
        if tint.alpha() == 0 || !rect.is_positive() || image.width() == 0 || image.height() == 0 {
            return;
        }
        self.push(Shape::Image {
            rect,
            source,
            image: Pictured::Image(image.clone()),
            tint,
            corner_radius,
            smooth,
            rotation: self.state.rotation,
            clip: Rect::EVERYTHING,
        });
    }

    /// `texture`, all of it, over `rect`, its corners round by `corner_radius`.
    pub fn texture(&self, rect: Rect, texture: &TextureImage, corner_radius: f32) {
        if !rect.is_positive() {
            return;
        }
        self.push(Shape::Image {
            rect,
            source: Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            image: Pictured::Texture(texture.clone()),
            tint: Color32::WHITE,
            corner_radius,
            smooth: true,
            rotation: self.state.rotation,
            clip: Rect::EVERYTHING,
        });
    }

    pub fn punch(&self, rect: Rect, corner_radius: f32) {
        if !rect.is_positive() {
            return;
        }
        self.push(Shape::Punch {
            rect,
            corner_radius,
            rotation: self.state.rotation,
            clip: Rect::EVERYTHING,
        });
    }

    pub fn drawing(&self, rect: Rect, drawing: &Drawing) {
        if !rect.is_positive() {
            return;
        }
        self.push(Shape::Drawing {
            rect,
            drawing: drawing.clone(),
            clip: Rect::EVERYTHING,
        });
    }

    pub fn fill_path(&self, path: &Path, rule: FillRule, color: impl Into<beui_types::Color>) {
        self.path(
            path,
            PathStyle::Fill(rule),
            self.resolve_color(color.into()),
        );
    }

    pub fn stroke_path(&self, path: &Path, stroke: &Stroke, color: impl Into<beui_types::Color>) {
        if stroke.width.is_nan() || stroke.width <= 0.0 {
            return;
        }
        self.path(
            path,
            PathStyle::Stroke(stroke.clone()),
            self.resolve_color(color.into()),
        );
    }

    fn path(&self, path: &Path, style: PathStyle, color: Color32) {
        if color.alpha() == 0 || path.is_empty() {
            return;
        }
        self.paint_path(&Rc::new(PathPaint::new(path.clone(), style)), color);
    }

    pub fn paint_path(&self, path: &Rc<PathPaint>, color: Color32) {
        if color.alpha() == 0 || path.path().is_empty() {
            return;
        }
        self.push(Shape::Path {
            path: Rc::clone(path),
            scale: 1.0,
            offset: Vec2::ZERO,
            color,
            rotation: self.state.rotation,
            clip: Rect::EVERYTHING,
        });
    }

    pub fn galley(&self, origin: Pos2, galley: Galley, color: Color32) {
        if color.alpha() == 0 || galley.is_blank() {
            return;
        }
        let galley = match self.state.raster == 1.0 {
            true => galley,
            false => self.context.rastered(&galley, self.state.raster),
        };
        self.push(Shape::Text {
            origin,
            galley,
            scale: 1.0,
            color,
            rotation: self.state.rotation,
            clip: Rect::EVERYTHING,
        });
    }

    pub fn text(
        &self,
        origin: Pos2,
        text: impl Into<String>,
        font: FontId,
        color: impl Into<beui_types::Color>,
    ) {
        let color = self.resolve_color(color.into());
        let galley = self.layout(text, font, f32::INFINITY);
        self.galley(origin, galley, color);
    }
}

pub fn placed_shape(shape: &Shape, offset: Vec2, space_clip: Rect) -> Shape {
    let mut shape = shape.clone();
    match &mut shape {
        Shape::Rect {
            rect,
            rotation,
            clip,
            ..
        }
        | Shape::Image {
            rect,
            rotation,
            clip,
            ..
        }
        | Shape::Punch {
            rect,
            rotation,
            clip,
            ..
        } => {
            *rect = rect.translate(offset);
            *rotation = rotation.translate(offset);
            *clip = clip.translate(offset).intersect(space_clip);
        }
        Shape::Text {
            origin,
            rotation,
            clip,
            ..
        } => {
            *origin += offset;
            *rotation = rotation.translate(offset);
            *clip = clip.translate(offset).intersect(space_clip);
        }
        Shape::Line { from, to, clip, .. } => {
            *from += offset;
            *to += offset;
            *clip = clip.translate(offset).intersect(space_clip);
        }
        Shape::Drawing { rect, clip, .. } => {
            *rect = rect.translate(offset);
            *clip = clip.translate(offset).intersect(space_clip);
        }
        Shape::Path {
            offset: at,
            rotation,
            clip,
            ..
        } => {
            *at += offset;
            *rotation = rotation.translate(offset);
            *clip = clip.translate(offset).intersect(space_clip);
        }
    }
    shape
}

struct PainterShaper<'a>(&'a Painter);

impl Shaper for PainterShaper<'_> {
    fn galley(&mut self, text: &str, font: FontId) -> Galley {
        self.0.layout(text, font, f32::INFINITY)
    }
}
