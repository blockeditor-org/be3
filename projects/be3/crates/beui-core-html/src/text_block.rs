use std::ops::Range;
use std::rc::Rc;

use beui_types::text::{DEFAULT_FONT_SIZE, FontId, LineBox, TextAlign, TextLayout, TextRun};
use beui_types::{Pos2, Rect, Vec2, pos2, vec2};

#[cfg(not(target_arch = "wasm32"))]
mod faces;
#[cfg(not(target_arch = "wasm32"))]
use faces::{covers, extents, width};
#[cfg(target_arch = "wasm32")]
mod canvas;
#[cfg(target_arch = "wasm32")]
use canvas::{covers, extents, width};

const WRAP_SLACK: f32 = 1.0 / 1024.0;

#[derive(Clone, PartialEq, Debug)]
pub struct TextBlock(Rc<Block>);

#[derive(PartialEq, Debug)]
struct Block {
    text: Joined,
    size: Vec2,
    lines: Vec<Line>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    bytes: Range<usize>,
    /// What it draws of each run, without the spaces it ends with.
    pub parts: Vec<Part>,
    left: f32,
    width: f32,
    top: f32,
    height: f32,
    baseline: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Part {
    pub bytes: Range<usize>,
    pub font: FontId,
    pub at: Pos2,
    pub width: f32,
}

/// The runs' text as one, with the bytes each has of it.
#[derive(PartialEq, Debug)]
struct Joined {
    text: String,
    runs: Vec<(Range<usize>, FontId)>,
}

impl Joined {
    fn new(runs: &[TextRun]) -> Self {
        let mut text = String::new();
        let runs = runs
            .iter()
            .map(|run| {
                let start = text.len();
                text.push_str(run.text);
                (start..text.len(), run.font)
            })
            .collect();
        Self { text, runs }
    }

    /// The first run's.
    fn font(&self) -> FontId {
        let own = FontId::proportional(DEFAULT_FONT_SIZE);
        self.runs.first().map_or(own, |(_, font)| *font)
    }

    fn parts(&self, range: Range<usize>) -> impl Iterator<Item = (Range<usize>, FontId)> {
        self.runs
            .iter()
            .map(move |(run, font)| (run.start.max(range.start)..run.end.min(range.end), *font))
            .filter(|(part, _)| part.start < part.end)
    }

    fn shown(&self, range: Range<usize>) -> Range<usize> {
        range.start..range.start + self.text[range].trim_end().len()
    }

    fn width(&self, range: Range<usize>) -> Option<f32> {
        self.parts(range)
            .map(|(part, font)| width(&self.text[part], font))
            .sum()
    }
}

impl TextBlock {
    pub fn empty(runs: &[TextRun], layout: TextLayout) -> Self {
        let text = Joined::new(runs);
        Self(Rc::new(Block {
            size: vec2(0.0, line_height_of(text.font(), layout)),
            text,
            lines: Vec::new(),
        }))
    }

    pub fn text(&self) -> &str {
        &self.0.text.text
    }

    pub fn font(&self) -> FontId {
        self.0.text.font()
    }

    pub fn size(&self) -> Vec2 {
        self.0.size
    }

    pub fn lines(&self) -> &[Line] {
        &self.0.lines
    }

    pub fn line_boxes(&self) -> Vec<LineBox> {
        self.0
            .lines
            .iter()
            .map(|line| LineBox {
                bytes: line.bytes.clone(),
                rect: Rect::from_min_size(pos2(line.left, line.top), vec2(line.width, line.height)),
                baseline: line.top + line.baseline,
            })
            .collect()
    }

    pub fn has_every_glyph(&self) -> bool {
        let Joined { text, runs } = &self.0.text;
        runs.iter()
            .all(|(run, font)| covers(&text[run.clone()], *font))
    }
}

fn line_height_of(font: FontId, layout: TextLayout) -> f32 {
    let line = layout
        .line_height
        .unwrap_or_else(|| crate::text::line_height(font.size))
        .round()
        .max(1.0);
    (line * layout.line_spacing.max(0.1)).round().max(1.0)
}

/// How far a line of `font` reaches above and below where its letters stand.
fn reach(font: FontId, layout: TextLayout) -> Option<(f32, f32)> {
    let (ascent, descent) = extents(font)?;
    let height = line_height_of(font, layout);
    let above = ((height - (ascent + descent)) / 2.0).round() + ascent;
    Some((above, height - above))
}

pub fn lay_out_text(runs: &[TextRun], layout: TextLayout) -> Option<TextBlock> {
    let text = Joined::new(runs);
    let own = reach(text.font(), layout)?;
    let wrap = layout.wrap_width + WRAP_SLACK;
    let mut lines: Vec<Line> = Vec::new();
    let (mut start, mut top) = (0, 0.0);
    loop {
        let end = text.text[start..]
            .find('\n')
            .map_or(text.text.len(), |at| start + at);
        let mut from = start;
        loop {
            let (to, width) = match text.width(text.shown(from..end))? {
                whole if whole <= wrap => (end, whole),
                _ => broken(&text, from..end, wrap)?,
            };
            let (mut above, mut below) = own;
            for (_, font) in text.parts(from..to) {
                let reach = reach(font, layout)?;
                (above, below) = (above.max(reach.0), below.max(reach.1));
            }
            lines.push(Line {
                bytes: from..to,
                parts: Vec::new(),
                left: 0.0,
                width,
                top,
                height: above + below,
                baseline: above,
            });
            top += above + below;
            from = to;
            if from >= end {
                break;
            }
        }
        if end == text.text.len() {
            break;
        }
        start = end + 1;
    }
    let widest = lines.iter().map(|line| line.width).fold(0.0, f32::max);
    for line in &mut lines {
        line.left = match layout.align {
            TextAlign::Start => 0.0,
            TextAlign::Center => ((widest - line.width) / 2.0).round(),
            TextAlign::End => (widest - line.width).round(),
        };
        let mut at = pos2(line.left, line.top + line.baseline);
        for (bytes, font) in text.parts(text.shown(line.bytes.clone())) {
            let width = width(&text.text[bytes.clone()], font)?;
            line.parts.push(Part {
                bytes,
                font,
                at,
                width,
            });
            at.x += width;
        }
    }
    Some(TextBlock(Rc::new(Block {
        text,
        size: vec2(widest.ceil(), top),
        lines,
    })))
}

fn broken(text: &Joined, range: Range<usize>, wrap: f32) -> Option<(usize, f32)> {
    let mut chosen = None;
    for at in good_breaks(&text.text, range.clone()) {
        let width = text.width(text.shown(range.start..at))?;
        if width > wrap {
            break;
        }
        chosen = Some((at, width));
    }
    if chosen.is_some() {
        return chosen;
    }
    for (at, ch) in text.text[range.clone()].char_indices() {
        let to = range.start + at + ch.len_utf8();
        let width = text.width(range.start..to)?;
        if width > wrap && chosen.is_some() {
            break;
        }
        chosen = Some((to, width));
    }
    chosen
}

fn good_breaks(text: &str, range: Range<usize>) -> impl Iterator<Item = usize> + '_ {
    text[range.clone()]
        .char_indices()
        .filter(|(_, ch)| ch.is_whitespace() || matches!(ch, '-' | '/' | '\\'))
        .map(move |(at, ch)| range.start + at + ch.len_utf8())
        .filter(move |at| *at < range.end)
}

#[cfg(test)]
mod tests;
