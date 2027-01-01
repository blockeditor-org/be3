use crate::drawing::Drawing;
use crate::frame_output::WindowOutput;
use crate::painter::Shape;
use crate::pictured::Pictured;
use beui_text_layout::Glyph;
use beui_types::Color32;
use beui_types::{Rect, Rotation, vec2};

pub enum Quad {
    Rect {
        rect: [f32; 4],
        clip: [f32; 4],
        color: Color32,
        corner_radius: [f32; 4],
        stroke_width: f32,
        turn: Turn,
    },
    Glyph {
        rect: [f32; 4],
        clip: [f32; 4],
        color: Color32,
        glyph: Glyph,
        turn: Turn,
    },
    Image {
        rect: [f32; 4],
        clip: [f32; 4],
        source: [f32; 4],
        image: Pictured,
        tint: Color32,
        corner_radius: f32,
        smooth: bool,
        turn: Turn,
    },
    Line {
        rect: [f32; 4],
        clip: [f32; 4],
        segment: [f32; 4],
        width: f32,
        color: Color32,
    },
    Punch {
        rect: [f32; 4],
        clip: [f32; 4],
        corner_radius: f32,
        turn: Turn,
    },
    Drawing {
        rect: [f32; 4],
        clip: [f32; 4],
        drawing: Drawing,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    pub pivot: [f32; 2],
    pub cos: f32,
    pub sin: f32,
}

impl Turn {
    pub const NONE: Self = Self {
        pivot: [0.0, 0.0],
        cos: 1.0,
        sin: 0.0,
    };

    pub fn of(rotation: Rotation, pixels_per_point: f32) -> Self {
        if !rotation.turns() {
            return Self::NONE;
        }
        let (sin, cos) = rotation.angle.sin_cos();
        Self {
            pivot: [
                rotation.pivot.x * pixels_per_point,
                rotation.pivot.y * pixels_per_point,
            ],
            cos,
            sin,
        }
    }

    fn apply(self, [x, y]: [f32; 2]) -> [f32; 2] {
        if self == Self::NONE {
            return [x, y];
        }
        let (x, y) = (x - self.pivot[0], y - self.pivot[1]);
        [
            self.pivot[0] + x * self.cos - y * self.sin,
            self.pivot[1] + x * self.sin + y * self.cos,
        ]
    }

    /// The rect around `rect` turned.
    pub fn swept(self, rect: [f32; 4]) -> [f32; 4] {
        if self == Self::NONE {
            return rect;
        }
        let corners = [
            self.apply([rect[0], rect[1]]),
            self.apply([rect[2], rect[1]]),
            self.apply([rect[2], rect[3]]),
            self.apply([rect[0], rect[3]]),
        ];
        corners.into_iter().fold(
            [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
            |bounds, [x, y]| {
                [
                    bounds[0].min(x),
                    bounds[1].min(y),
                    bounds[2].max(x),
                    bounds[3].max(y),
                ]
            },
        )
    }
}

pub struct Quads {
    pub list: Vec<Quad>,
}

pub fn quads(output: &WindowOutput, pixels_per_point: f32) -> Quads {
    quads_within(output, pixels_per_point, None)
}

pub fn quads_within(
    output: &WindowOutput,
    pixels_per_point: f32,
    damaged: Option<&[[f32; 4]]>,
) -> Quads {
    let mut quads = Vec::new();
    for shape in output.shapes() {
        push_quads(&shape, pixels_per_point, damaged, &mut quads);
    }
    Quads { list: quads }
}

pub fn push_quads(
    shape: &Shape,
    pixels_per_point: f32,
    damaged: Option<&[[f32; 4]]>,
    quads: &mut Vec<Quad>,
) {
    match shape {
        Shape::Rect {
            rect,
            corner_radius,
            stroke_width,
            color,
            rotation,
            clip,
        } => {
            if !rect.is_positive() {
                return;
            }
            let turn = Turn::of(*rotation, pixels_per_point);
            let rect = snapped(*rect, pixels_per_point);
            let clip = bounds(*clip, pixels_per_point);
            let stroke_width = stroke(*stroke_width, pixels_per_point);
            if skipped(damaged, turn.swept(expand(rect, stroke_width)), clip) {
                return;
            }
            quads.push(Quad::Rect {
                rect,
                clip,
                color: *color,
                corner_radius: corner_radius.scaled(pixels_per_point).to_array(),
                stroke_width,
                turn,
            });
        }
        Shape::Text {
            origin,
            galley,
            scale,
            color,
            rotation,
            clip,
        } => {
            let turn = Turn::of(*rotation, pixels_per_point);
            let clip = bounds(*clip, pixels_per_point);
            let origin = vec2(
                (origin.x * pixels_per_point).round(),
                (origin.y * pixels_per_point).round(),
            );
            let stretch = match pixels_per_point * scale / galley.pixels_per_point() {
                near if (near - 1.0).abs() < 1.0e-4 => 1.0,
                stretch => stretch,
            };
            let stretched = |[left, top, right, bottom]: [f32; 4]| {
                [
                    origin.x + left * stretch,
                    origin.y + top * stretch,
                    origin.x + right * stretch,
                    origin.y + bottom * stretch,
                ]
            };
            if skipped(damaged, turn.swept(stretched(galley.pixel_bounds())), clip) {
                return;
            }
            for glyph in galley.glyphs() {
                if skipped(damaged, turn.swept(stretched(glyph.bounds())), clip) {
                    continue;
                }
                let (Some(image), Some(offset)) = (glyph.image(), glyph.offset()) else {
                    continue;
                };
                if image.width == 0 || image.height == 0 {
                    continue;
                }
                let rect = stretched([
                    offset.x,
                    offset.y,
                    offset.x + image.width as f32,
                    offset.y + image.height as f32,
                ]);
                if skipped(damaged, turn.swept(rect), clip) {
                    continue;
                }
                quads.push(Quad::Glyph {
                    rect,
                    clip,
                    color: *color,
                    glyph: glyph.clone(),
                    turn,
                });
            }
        }
        Shape::Image {
            rect,
            source,
            image,
            tint,
            corner_radius,
            smooth,
            rotation,
            clip,
        } => {
            if !rect.is_positive() {
                return;
            }
            let turn = Turn::of(*rotation, pixels_per_point);
            let rect = match image {
                Pictured::Image(_) => snapped(*rect, pixels_per_point),
                Pictured::Texture(texture) => pictured(*rect, texture.size(), pixels_per_point),
            };
            let clip = bounds(*clip, pixels_per_point);
            if skipped(damaged, turn.swept(rect), clip) {
                return;
            }
            quads.push(Quad::Image {
                rect,
                clip,
                source: [source.min.x, source.min.y, source.max.x, source.max.y],
                image: image.clone(),
                tint: *tint,
                corner_radius: corner_radius * pixels_per_point,
                smooth: *smooth,
                turn,
            });
        }
        Shape::Line {
            from,
            to,
            width,
            color,
            clip,
        } => {
            let clip = bounds(*clip, pixels_per_point);
            let segment = [
                from.x * pixels_per_point,
                from.y * pixels_per_point,
                to.x * pixels_per_point,
                to.y * pixels_per_point,
            ];
            let width = (width * pixels_per_point).max(1.0);
            let rect = [
                segment[0].min(segment[2]) - width / 2.0 - 1.0,
                segment[1].min(segment[3]) - width / 2.0 - 1.0,
                segment[0].max(segment[2]) + width / 2.0 + 1.0,
                segment[1].max(segment[3]) + width / 2.0 + 1.0,
            ];
            if skipped(damaged, rect, clip) {
                return;
            }
            quads.push(Quad::Line {
                rect,
                clip,
                segment,
                width,
                color: *color,
            });
        }
        Shape::Punch {
            rect,
            corner_radius,
            rotation,
            clip,
        } => {
            if !rect.is_positive() {
                return;
            }
            let turn = Turn::of(*rotation, pixels_per_point);
            let rect = snapped(*rect, pixels_per_point);
            let clip = bounds(*clip, pixels_per_point);
            if skipped(damaged, turn.swept(rect), clip) {
                return;
            }
            quads.push(Quad::Punch {
                rect,
                clip,
                corner_radius: corner_radius * pixels_per_point,
                turn,
            });
        }
        Shape::Drawing {
            rect,
            drawing,
            clip,
        } => {
            if !rect.is_positive() {
                return;
            }
            let rect = snapped(*rect, pixels_per_point);
            let clip = bounds(*clip, pixels_per_point);
            if skipped(damaged, rect, clip) {
                return;
            }
            quads.push(Quad::Drawing {
                rect,
                clip,
                drawing: drawing.clone(),
            });
        }
        // A path is no quad: the renderer and the paintings draw it as a path.
        Shape::Path { .. } => {}
    }
}

fn expand(rect: [f32; 4], amount: f32) -> [f32; 4] {
    [
        rect[0] - amount,
        rect[1] - amount,
        rect[2] + amount,
        rect[3] + amount,
    ]
}

fn skipped(damaged: Option<&[[f32; 4]]>, rect: [f32; 4], clip: [f32; 4]) -> bool {
    let Some(damaged) = damaged else {
        return false;
    };
    !damaged.iter().any(|damaged| {
        let left = rect[0].max(clip[0]).max(damaged[0]);
        let top = rect[1].max(clip[1]).max(damaged[1]);
        let right = rect[2].min(clip[2]).min(damaged[2]);
        let bottom = rect[3].min(clip[3]).min(damaged[3]);
        left < right && top < bottom
    })
}

fn bounds(rect: Rect, pixels_per_point: f32) -> [f32; 4] {
    [
        (rect.min.x * pixels_per_point).round(),
        (rect.min.y * pixels_per_point).round(),
        (rect.max.x * pixels_per_point).round(),
        (rect.max.y * pixels_per_point).round(),
    ]
}

fn snapped(rect: Rect, pixels_per_point: f32) -> [f32; 4] {
    let [left, top, right, bottom] = bounds(rect, pixels_per_point);
    [left, top, right.max(left + 1.0), bottom.max(top + 1.0)]
}

/// The pixels a texture of `size` is shown over, its place being `rect`: as many wherever that is.
/// With each edge at its nearest pixel, as `snapped` has it, a place that moves is now a pixel
/// wider and now narrower, and what it shows is sharp in one frame and soft in the next. One drawn
/// for a place this large, which a last pixel may cover only in part, is shown pixel for pixel.
fn pictured(rect: Rect, size: [u32; 2], pixels_per_point: f32) -> [f32; 4] {
    let [left, top, ..] = bounds(rect, pixels_per_point);
    let place = [rect.width(), rect.height()].map(|side| side * pixels_per_point);
    let own = size.map(|side| side as f32);
    let drawn_for = (own.iter().zip(place)).all(|(own, place)| (own - place).abs() < 1.0);
    let [width, height] = match drawn_for {
        true => own,
        false => place.map(|side| side.round().max(1.0)),
    };
    [left, top, left + width, top + height]
}

fn stroke(width: f32, pixels_per_point: f32) -> f32 {
    if width <= 0.0 {
        return 0.0;
    }
    (width * pixels_per_point).round().max(1.0)
}
