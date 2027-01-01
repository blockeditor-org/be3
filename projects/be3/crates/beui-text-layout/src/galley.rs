//! Text shaped in one font: its glyphs and how to rasterize them, its lines and where its
//! cursors fall.

use std::cell::OnceCell;
use std::ops::Range;
use std::rc::{Rc, Weak};

use be_lib_graphemes::is_grapheme_boundary;
use beui_types::{FontId, LineBox, Pos2, Rect, Vec2, Weight, pos2, vec2};

use crate::rich::{RichLayout, SpanKind};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GlyphId {
    pub face: usize,
    pub glyph: u32,
    pub pixel_size: u32,
    pub subpixel: u32,
    pub weight: Weight,
    pub italic: bool,
    pub raster: u32,
}

impl GlyphId {
    pub const LAID_OUT: u32 = 0x3f80_0000;

    pub fn raster(self) -> f32 {
        f32::from_bits(self.raster)
    }
}

pub struct GlyphImage {
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub pixels: Vec<u8>,
    pub color: bool,
}

pub trait GlyphRasterizer {
    fn rasterize(&self, id: GlyphId) -> Option<GlyphImage>;
}

struct Rasterized;

impl GlyphRasterizer for Rasterized {
    fn rasterize(&self, _: GlyphId) -> Option<GlyphImage> {
        None
    }
}

pub struct GlyphRaster {
    bounds: [f32; 4],
    image: OnceCell<Option<GlyphImage>>,
    rasterizer: Weak<dyn GlyphRasterizer>,
}

impl GlyphRaster {
    pub fn lazy(bounds: [f32; 4], rasterizer: Weak<dyn GlyphRasterizer>) -> Self {
        Self {
            bounds,
            image: OnceCell::new(),
            rasterizer,
        }
    }

    pub fn ready(image: GlyphImage) -> Self {
        let (left, top) = (image.left as f32, -image.top as f32);
        Self {
            bounds: [
                left,
                top,
                left + image.width as f32,
                top + image.height as f32,
            ],
            image: OnceCell::from(Some(image)),
            rasterizer: Weak::<Rasterized>::new(),
        }
    }

    fn image(&self, id: GlyphId) -> Option<&GlyphImage> {
        self.image
            .get_or_init(|| self.rasterizer.upgrade()?.rasterize(id))
            .as_ref()
    }
}

#[derive(Clone)]
pub struct Glyph {
    pub id: GlyphId,
    pub origin: Vec2,
    pub raster: Rc<GlyphRaster>,
}

impl Glyph {
    pub fn image(&self) -> Option<&GlyphImage> {
        self.raster.image(self.id)
    }

    pub fn offset(&self) -> Option<Vec2> {
        let image = self.image()?;
        Some(self.origin + vec2(image.left as f32, -image.top as f32))
    }

    pub fn bounds(&self) -> [f32; 4] {
        let [left, top, right, bottom] = self.raster.bounds;
        let Vec2 { x, y } = self.origin;
        [x + left, y + top, x + right, y + bottom]
    }
}

#[derive(Clone)]
pub struct Galley {
    inner: Rc<GalleyData>,
}

struct GalleyData {
    text: Rc<str>,
    font: FontId,
    size: Vec2,
    line_height: f32,
    baseline: f32,
    pixel_bounds: [f32; 4],
    pixels_per_point: f32,
    glyphs: Vec<Glyph>,
    lines: Vec<GalleyLine>,
    wraps: Wraps,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Wraps {
    fits: f32,
    overflows: f32,
}

impl Wraps {
    pub const ANY: Self = Self {
        fits: f32::NEG_INFINITY,
        overflows: f32::INFINITY,
    };

    pub(crate) fn between(fits: f32, overflows: f32) -> Self {
        Self { fits, overflows }
    }

    pub fn contains(self, wrap: f32) -> bool {
        self.fits <= wrap && (wrap < self.overflows || self.overflows == f32::INFINITY)
    }
}

pub struct GalleyLine {
    pub top: f32,
    pub range: Range<usize>,
    pub cursors: Vec<(usize, f32)>,
}

impl GalleyLine {
    fn split_clusters(mut self, text: &str) -> Self {
        let mut cursors = Vec::with_capacity(self.cursors.len());
        for pair in self.cursors.windows(2) {
            let ((start, left), (end, right)) = (pair[0], pair[1]);
            cursors.push((start, left));
            if end <= start || text.get(start..end).is_none_or(single_character) {
                continue;
            }
            let inside: Vec<usize> = (start + 1..end)
                .filter(|&at| is_grapheme_boundary(text.as_bytes(), at))
                .collect();
            let parts = inside.len() + 1;
            for (step, at) in inside.into_iter().enumerate() {
                let share = (step + 1) as f32 / parts as f32;
                cursors.push((at, left + (right - left) * share));
            }
        }
        cursors.extend(self.cursors.last().copied());
        self.cursors = cursors;
        self
    }

    fn x(&self, index: usize) -> f32 {
        let after = self.cursors.partition_point(|(at, _)| *at <= index);
        after
            .checked_sub(1)
            .map_or(0.0, |found| self.cursors[found].1)
    }
}

impl Galley {
    pub fn new(
        text: &str,
        font: FontId,
        size: Vec2,
        line_height: f32,
        baseline: f32,
        glyphs: Vec<Glyph>,
        lines: Vec<GalleyLine>,
        pixels_per_point: f32,
    ) -> Self {
        let lines = lines
            .into_iter()
            .map(|line| line.split_clusters(text))
            .collect();
        Self::split(
            text,
            font,
            size,
            line_height,
            baseline,
            glyphs,
            lines,
            Wraps::ANY,
            pixels_per_point,
        )
    }

    /// The galley a rich layout of one string in one font made, laid over `strut`'s line.
    pub fn of_rich(text: &str, strut: &Galley, rich: &RichLayout, pixels_per_point: f32) -> Self {
        let mut glyphs = Vec::new();
        let mut lines = Vec::with_capacity(rich.lines.len());
        for line in &rich.lines {
            let mut cursors: Vec<(usize, f32)> = Vec::new();
            for run in &line.runs {
                let Some(galley) = run
                    .galley
                    .as_ref()
                    .filter(|_| !matches!(run.kind, SpanKind::Blank(_)))
                else {
                    continue;
                };
                let (left, top) = (line.run_left(run), line.run_top(run));
                let shift = vec2(
                    (left * pixels_per_point).round(),
                    (top * pixels_per_point).round(),
                );
                glyphs.extend(galley.glyphs().iter().map(|glyph| Glyph {
                    origin: glyph.origin + shift,
                    ..glyph.clone()
                }));
                for (at, x) in galley.lines().iter().flat_map(|shaped| &shaped.cursors) {
                    let at = run.range.start + at;
                    if cursors.last().is_none_or(|(previous, _)| *previous != at) {
                        cursors.push((at, left + x));
                    }
                }
            }
            if cursors.is_empty() {
                cursors.push((line.range.start, line.left));
            }
            lines.push(GalleyLine {
                top: line.top,
                range: line.range.clone(),
                cursors,
            });
        }
        Self::split(
            text,
            strut.font(),
            rich.size,
            strut.line_height(),
            strut.baseline(),
            glyphs,
            lines,
            rich.wraps(),
            pixels_per_point,
        )
    }

    fn split(
        text: &str,
        font: FontId,
        size: Vec2,
        line_height: f32,
        baseline: f32,
        glyphs: Vec<Glyph>,
        lines: Vec<GalleyLine>,
        wraps: Wraps,
        pixels_per_point: f32,
    ) -> Self {
        Self {
            inner: Rc::new(GalleyData {
                text: text.into(),
                font,
                size,
                line_height,
                baseline,
                pixel_bounds: pixel_bounds(&glyphs),
                pixels_per_point,
                glyphs,
                lines,
                wraps,
            }),
        }
    }
}

impl PartialEq for Galley {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Galley {
    pub fn with_glyphs(&self, glyphs: Vec<Glyph>, pixels_per_point: f32) -> Galley {
        let inner = &self.inner;
        Galley {
            inner: Rc::new(GalleyData {
                text: Rc::clone(&inner.text),
                font: inner.font,
                size: inner.size,
                line_height: inner.line_height,
                baseline: inner.baseline,
                pixel_bounds: pixel_bounds(&glyphs),
                pixels_per_point,
                glyphs,
                lines: inner
                    .lines
                    .iter()
                    .map(|line| GalleyLine {
                        top: line.top,
                        range: line.range.clone(),
                        cursors: line.cursors.clone(),
                    })
                    .collect(),
                wraps: inner.wraps,
            }),
        }
    }

    pub fn same_layout(&self, other: &Self) -> bool {
        let (left, right) = (&self.inner, &other.inner);
        Rc::ptr_eq(left, right)
            || (left.text == right.text
                && left.font == right.font
                && left.size == right.size
                && left.line_height == right.line_height
                && left.baseline == right.baseline
                && left.pixels_per_point == right.pixels_per_point
                && left.glyphs.len() == right.glyphs.len()
                && left
                    .glyphs
                    .iter()
                    .zip(&right.glyphs)
                    .all(|(glyph, other)| glyph.id == other.id && glyph.origin == other.origin))
    }

    pub fn text(&self) -> &str {
        &self.inner.text
    }

    pub fn font(&self) -> FontId {
        self.inner.font
    }

    pub fn is_blank(&self) -> bool {
        self.inner.text.chars().all(char::is_whitespace)
    }

    pub fn lines(&self) -> &[GalleyLine] {
        &self.inner.lines
    }

    pub fn size(&self) -> Vec2 {
        self.inner.size
    }

    pub fn line_height(&self) -> f32 {
        self.inner.line_height
    }

    pub fn baseline(&self) -> f32 {
        self.inner.baseline
    }

    pub fn line_rects(&self, origin: Pos2) -> Vec<Rect> {
        self.inner
            .lines
            .iter()
            .map(|line| {
                let top = origin.y + line.top;
                Rect::from_min_max(
                    pos2(origin.x + line.x(line.range.start), top),
                    pos2(
                        origin.x + line.x(line.range.end),
                        top + self.inner.line_height,
                    ),
                )
            })
            .filter(|rect| rect.width() > 0.0)
            .collect()
    }

    pub fn line_boxes(&self) -> Vec<LineBox> {
        self.inner
            .lines
            .iter()
            .map(|line| {
                let left = line.x(line.range.start);
                LineBox {
                    bytes: line.range.clone(),
                    rect: Rect::from_min_max(
                        pos2(left, line.top),
                        pos2(
                            line.x(line.range.end).max(left),
                            line.top + self.inner.line_height,
                        ),
                    ),
                    baseline: line.top + self.inner.baseline,
                }
            })
            .collect()
    }

    pub fn has_every_glyph(&self) -> bool {
        self.inner.glyphs.iter().all(|glyph| glyph.id.glyph != 0)
    }

    pub fn cursor_pos(&self, origin: Pos2, index: usize) -> Pos2 {
        match self.line_of(index) {
            Some(line) => origin + vec2(line.x(index), line.top),
            None => origin,
        }
    }

    pub fn cursor_at(&self, origin: Pos2, pos: Pos2) -> usize {
        let Some(line) = self.line_at(pos.y - origin.y) else {
            return 0;
        };
        let target = pos.x - origin.x;
        let mut closest = line.range.start;
        let mut distance = f32::INFINITY;
        for (index, x) in &line.cursors {
            let candidate = (*x - target).abs();
            if candidate < distance {
                distance = candidate;
                closest = *index;
            }
        }
        closest
    }

    pub fn selection_rects(&self, origin: Pos2, range: Range<usize>) -> Vec<Rect> {
        self.inner
            .lines
            .iter()
            .filter_map(|line| {
                let start = range.start.max(line.range.start);
                let end = range.end.min(line.range.end);
                if start >= end {
                    return None;
                }
                let top = origin.y + line.top;
                Some(Rect::from_min_max(
                    pos2(origin.x + line.x(start), top),
                    pos2(origin.x + line.x(end), top + self.inner.line_height),
                ))
            })
            .collect()
    }

    pub fn wraps(&self) -> Wraps {
        self.inner.wraps
    }

    pub fn glyphs(&self) -> &[Glyph] {
        &self.inner.glyphs
    }

    pub fn pixel_bounds(&self) -> [f32; 4] {
        self.inner.pixel_bounds
    }

    pub fn pixels_per_point(&self) -> f32 {
        self.inner.pixels_per_point
    }

    fn line_of(&self, index: usize) -> Option<&GalleyLine> {
        self.inner
            .lines
            .iter()
            .find(|line| index <= line.range.end)
            .or_else(|| self.inner.lines.last())
    }

    fn line_at(&self, y: f32) -> Option<&GalleyLine> {
        self.inner
            .lines
            .iter()
            .find(|line| y < line.top + self.inner.line_height)
            .or_else(|| self.inner.lines.last())
    }
}

fn pixel_bounds(glyphs: &[Glyph]) -> [f32; 4] {
    let mut bounds = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for glyph in glyphs {
        let [left, top, right, bottom] = glyph.bounds();
        bounds[0] = bounds[0].min(left);
        bounds[1] = bounds[1].min(top);
        bounds[2] = bounds[2].max(right);
        bounds[3] = bounds[3].max(bottom);
    }
    bounds
}

fn single_character(text: &str) -> bool {
    let mut characters = text.chars();
    characters.next();
    characters.next().is_none()
}
