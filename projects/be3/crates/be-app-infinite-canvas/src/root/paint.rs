use be_sdk_beui::beui::icons::Glyph;
use be_sdk_beui::beui::native::{core_painter, wrap_painter};
use std::rc::Rc;

use be_sdk_beui::beui::{
    CanvasView, Color32, Corners, FontId, Image, LineCap, LineJoin, Pos2, Rect, Stroke, TextLayout,
    Vec2, pos2,
    reactive::{Painter, TextBlock},
};
use be_type_infinite_canvas::{
    CanvasArrowhead, CanvasColor, CanvasEntity, CanvasFill, CanvasLook, CanvasPoint, CanvasShape,
    CanvasStrokeStyle, CanvasStyle,
};

use crate::geometry::*;

use super::sketch::{Ink, Mark, Sketch, rough_reach};
use super::text::{WrittenText, text_region, text_turn};

const ARROW_SPREAD: f32 = 0.45;

pub(crate) fn with_opacity(color: Color32, opacity: f32) -> Color32 {
    let [red, green, blue, alpha] = color.to_array();
    Color32::from_rgba_unmultiplied(
        red,
        green,
        blue,
        (alpha as f32 * opacity.clamp(0.0, 1.0)).round() as u8,
    )
}

pub(crate) fn resolve_color(color: CanvasColor, auto: Color32) -> Color32 {
    match color {
        CanvasColor::Auto => auto,
        CanvasColor::Rgba {
            red,
            green,
            blue,
            alpha,
        } => Color32::from_rgba_unmultiplied(red, green, blue, alpha),
        CanvasColor::Palette { hue, tone } => super::style::shade(hue, tone, auto),
    }
}

/// What a frame's background is drawn in.
pub(crate) fn frame_fill(fill: Option<CanvasColor>, palette: &Palette) -> Color32 {
    match fill.unwrap_or_default() {
        CanvasColor::Auto => palette.background,
        color => resolve_color(color, palette.auto),
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct Palette {
    pub(crate) auto: Color32,
    pub(crate) background: Color32,
    pub(crate) surface: Color32,
    pub(crate) control: Color32,
    pub(crate) border: Color32,
    pub(crate) muted: Color32,
    pub(crate) shade: Color32,
    /// Lines that tell of the selection.
    pub(crate) selection: Color32,
    /// Inside the box or lasso being drawn.
    pub(crate) selecting: Color32,
}

/// What is drawn where the picture of a block goes, which the host lays over it.
#[derive(Clone, PartialEq)]
pub(crate) enum Beneath {
    Nothing,
    /// The colour of a page (`CanvasState::has_page`). A picture that fades has it with it, so that
    /// the two fade as one (`EntityEmbed`).
    Page(Rect),
    /// There is no picture yet, but the blur of it.
    Blur(Image),
    /// There is no picture.
    Name {
        name: String,
        glyph: Option<Glyph>,
    },
}

#[derive(Clone)]
pub(crate) struct EntityPaint {
    pub(crate) entity: CanvasEntity,
    pub(crate) camera: CanvasView,
    pub(crate) palette: Palette,
    pub(crate) beneath: Beneath,
    /// Whether its text is painted here, not by a text area over it.
    pub(crate) written: bool,
    pub(crate) raster: Option<Image>,
    pub(crate) sketch: Rc<Sketch>,
    /// Its text laid out, kept by the entity.
    pub(crate) words: Rc<WrittenText>,
}

impl PartialEq for EntityPaint {
    fn eq(&self, other: &Self) -> bool {
        self.entity == other.entity
            && self.camera == other.camera
            && self.palette == other.palette
            && self.beneath == other.beneath
            && self.written == other.written
            && self.raster == other.raster
            && Rc::ptr_eq(&self.sketch, &other.sketch)
    }
}

impl EntityPaint {
    pub(crate) fn draw(&self, painter: &Painter) {
        if self.entity.is_hidden() {
            return;
        }
        let style = self.entity.style;
        let opacity = style.opacity.clamp(0.0, 1.0);
        let color = with_opacity(
            resolve_color(style.stroke_color, self.palette.auto),
            opacity,
        );
        let width = (style.stroke_width.max(0.0) * self.camera.scale).max(0.1);
        let fill = with_opacity(resolve_color(style.fill_color, self.palette.auto), opacity);
        let clean = style.look == CanvasLook::Clean;
        match self.entity.shape {
            CanvasShape::Rectangle if clean => self.draw_rectangle(painter, color, fill, width),
            CanvasShape::Rectangle
            | CanvasShape::Ellipse
            | CanvasShape::Diamond
            | CanvasShape::Path
            | CanvasShape::Freehand => self.sketch.draw(painter, color, fill),
            CanvasShape::Text | CanvasShape::Frame | CanvasShape::Group => {}
            CanvasShape::Raster => self.draw_raster(painter, opacity),
            CanvasShape::Block => {
                let painter = self.turned(painter);
                match &self.beneath {
                    Beneath::Nothing => {}
                    Beneath::Page(place) => {
                        let place = self.camera.rect_to_screen(*place);
                        painter.rect_filled(place, 0.0, self.palette.background);
                    }
                    Beneath::Blur(blur) => painter.image(
                        self.box_rect(),
                        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                        blur,
                        with_opacity(Color32::WHITE, opacity),
                        0.0,
                        true,
                    ),
                    Beneath::Name { name, glyph } => {
                        self.draw_named(&painter, name, *glyph, opacity);
                    }
                }
            }
        }
        if self.written {
            let center = self.at(self.entity.transform().center);
            let turned = painter.rotated(center, text_turn(&self.entity));
            self.words.paint(&turned, &self.entity, color, self.camera);
        }
    }

    fn at(&self, at: CanvasPoint) -> Pos2 {
        self.camera.to_screen(point(at))
    }

    fn box_rect(&self) -> Rect {
        self.camera.rect_to_screen(unturned(&self.entity))
    }

    fn turned(&self, painter: &Painter) -> Painter {
        painter.rotated(
            self.at(self.entity.transform().center),
            self.entity.transform().rotation,
        )
    }

    fn draw_rectangle(&self, painter: &Painter, color: Color32, fill: Color32, width: f32) {
        let turned = self.turned(painter);
        let rect = self.box_rect();
        let radius = (self.entity.style.corner_radius * self.camera.scale).max(0.0);
        let solid = self.entity.style.stroke_style == CanvasStrokeStyle::Solid;
        if self.entity.style.fill == CanvasFill::Solid {
            turned.rect_filled(rect, radius, fill);
        }
        self.sketch
            .draw_only(painter, color, fill, |part| match part.mark {
                Mark::Fill(_) | Mark::Painted(..) => false,
                Mark::Stroke(..) => part.ink == Ink::Fill || !solid,
            });
        if solid {
            // Centred on the edge and joined round, as every other outline is: `rect_stroke`
            // draws within its rect.
            let half = width / 2.0;
            turned.rect_stroke(rect.expand(half), radius + half, width, color);
        }
    }

    fn draw_raster(&self, painter: &Painter, opacity: f32) {
        if let Some(image) = &self.raster {
            painter.image(
                self.box_rect(),
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                image,
                with_opacity(Color32::WHITE, opacity),
                0.0,
                false,
            );
        }
    }

    /// A block of which there is no picture: a box with its name, in colours of the canvas's own.
    fn draw_named(&self, painter: &Painter, name: &str, glyph: Option<Glyph>, opacity: f32) {
        let (place, scale) = (self.box_rect(), self.camera.scale);
        painter.rect_filled(place, 0.0, with_opacity(self.palette.surface, opacity));
        painter.rect_stroke(
            place,
            0.0,
            scale,
            with_opacity(self.palette.border, opacity),
        );
        let (lines, clip) = named_lines(painter, name, glyph, place, scale);
        let painter = &cut_off(painter, clip);
        for (at, line) in &lines {
            painter.draw_text(*at, line, with_opacity(self.palette.auto, opacity));
        }
    }
}

/// `painter`, drawing in `clip` alone, turned as it is.
pub(crate) fn cut_off(painter: &Painter, clip: Option<Rect>) -> Painter {
    match clip {
        Some(clip) => wrap_painter(&core_painter(painter).with_round_clip(clip, Corners::ZERO)),
        None => wrap_painter(core_painter(painter)),
    }
}

/// The name of a block of which there is no picture, below its icon, in the middle of its box at
/// `place`, and what to clip it to if it has no room there.
pub(crate) fn named_lines(
    painter: &Painter,
    name: &str,
    glyph: Option<Glyph>,
    place: Rect,
    scale: f32,
) -> (Vec<(Pos2, TextBlock)>, Option<Rect>) {
    let size = UNPICTURED_TEXT * scale;
    let icon = glyph.map(|glyph| {
        painter.lay_out_text(glyph.as_str(), FontId::icons(size), TextLayout::DEFAULT)
    });
    let name = painter.lay_out_text(
        name,
        FontId::proportional(size),
        TextLayout::wrapped((place.width() - size).max(1.0)),
    );
    let lines: Vec<TextBlock> = icon.into_iter().chain([name]).collect();
    let height: f32 = lines.iter().map(|line| line.size().y).sum();
    let widest = lines.iter().map(|line| line.size().x).fold(0.0, f32::max);
    let mut top = (place.center().y - height / 2.0).max(place.top());
    let lines = lines
        .into_iter()
        .map(|line| {
            let at = pos2(place.center().x - line.size().x / 2.0, top);
            top += line.size().y;
            (at, line)
        })
        .collect();
    let fits = height <= place.height() && widest <= place.width();
    (lines, (!fits).then_some(place))
}

/// How large the name of a block of which there is no picture is written.
pub(crate) const UNPICTURED_TEXT: f32 = 16.0;

pub(crate) fn path_middle(line: &[CanvasPoint]) -> CanvasPoint {
    let lengths: Vec<f32> = line
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .collect();
    let mut left = lengths.iter().sum::<f32>() / 2.0;
    for (pair, length) in line.windows(2).zip(&lengths) {
        if left <= *length {
            let t = left / length.max(f32::EPSILON);
            return CanvasPoint::new(
                pair[0].x + (pair[1].x - pair[0].x) * t,
                pair[0].y + (pair[1].y - pair[0].y) * t,
            );
        }
        left -= length;
    }
    line.first().copied().unwrap_or_default()
}

pub(crate) fn path_stroke(style: CanvasStrokeStyle, width: f32) -> Stroke {
    let stroke = Stroke::new(width).join(LineJoin::Round).cap(LineCap::Round);
    match style {
        CanvasStrokeStyle::Solid => stroke,
        CanvasStrokeStyle::Dashed => stroke.dashed([width * 3.0, width * 3.0], 0.0),
        CanvasStrokeStyle::Dotted => stroke.dashed([width * 0.01, width * 2.5], 0.0),
    }
}

pub(crate) fn arrowhead_size(stroke_width: f32) -> f32 {
    (stroke_width * 4.0).max(8.0)
}

/// How far from the line it ends an arrowhead's wings are drawn, with the width of their stroke.
fn arrowhead_reach(style: &CanvasStyle) -> f32 {
    let size = arrowhead_size(style.stroke_width);
    size * ARROW_SPREAD + style.stroke_width.max(size * 0.25) * 0.5
}

/// What an entity draws: its shape's bounds, and what reaches past them, its stroke, arrowheads,
/// hand-drawn wobble and a line's label. An export and a preview cover this.
pub(crate) fn drawn_bounds(entity: &CanvasEntity) -> WorldRect {
    let style = &entity.style;
    let half = style.stroke_width.max(0.0) * 0.5;
    let past = match entity.shape {
        CanvasShape::Rectangle | CanvasShape::Ellipse | CanvasShape::Diamond => half,
        CanvasShape::Freehand => half * MOST_PRESSED_WIDTH,
        CanvasShape::Path => {
            match [style.start_arrowhead, style.end_arrowhead].contains(&CanvasArrowhead::Arrow) {
                true => arrowhead_reach(style),
                false => half,
            }
        }
        _ => 0.0,
    };
    let bounds = entity_bounds(entity).expanded(past + rough_reach(entity));
    match entity.text.is_empty() || entity.shape != CanvasShape::Path {
        true => bounds,
        false => {
            let label = text_region(entity);
            bounds.union(WorldRect::from_points(
                CanvasPoint::new(label.min.x, label.min.y),
                CanvasPoint::new(label.max.x, label.max.y),
            ))
        }
    }
}

pub(crate) fn arrow_ends(style: &CanvasStyle, line: &[Pos2]) -> Vec<(Pos2, Vec2, f32)> {
    let size = arrowhead_size(style.stroke_width);
    [
        (style.start_arrowhead, line.first(), line.get(1)),
        (
            style.end_arrowhead,
            line.last(),
            line.len().checked_sub(2).map(|at| &line[at]),
        ),
    ]
    .into_iter()
    .filter_map(|(head, tip, before)| {
        let (CanvasArrowhead::Arrow, Some(tip), Some(before)) = (head, tip, before) else {
            return None;
        };
        let delta = *before - *tip;
        let length = delta.length();
        (length > f32::EPSILON).then(|| (*tip, delta / length, size.min(length)))
    })
    .collect()
}

pub(crate) fn arrow_wings(tip: Pos2, inward: Vec2, size: f32) -> [Pos2; 2] {
    let base = pos2(tip.x + inward.x * size, tip.y + inward.y * size);
    let across = Vec2::new(-inward.y, inward.x);
    let spread = size * ARROW_SPREAD;
    [
        pos2(base.x + across.x * spread, base.y + across.y * spread),
        pos2(base.x - across.x * spread, base.y - across.y * spread),
    ]
}

pub(crate) fn arrowhead(
    painter: &Painter,
    tip: Pos2,
    inward: Vec2,
    size: f32,
    width: f32,
    color: Color32,
) {
    let width = width.max(size * 0.25);
    for wing in arrow_wings(tip, inward, size) {
        painter.line(tip, wing, width, color);
    }
}

pub(crate) fn outline(painter: &Painter, corners: [Pos2; 4], width: f32, color: Color32) {
    for index in 0..corners.len() {
        painter.line(
            corners[index],
            corners[(index + 1) % corners.len()],
            width,
            color,
        );
    }
}

pub(crate) fn handle(painter: &Painter, at: Pos2, color: Color32) {
    let rect = Rect::from_min_max(
        pos2(at.x - HANDLE_RADIUS, at.y - HANDLE_RADIUS),
        pos2(at.x + HANDLE_RADIUS, at.y + HANDLE_RADIUS),
    );
    painter.rect_filled(rect, HANDLE_RADIUS, color);
}
