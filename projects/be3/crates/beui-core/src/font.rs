use be_lib_stable_hash::HashMap;
use std::hash::{BuildHasher, Hash, Hasher};

use foldhash::fast::FixedState;

use beui_text_layout::Galley;
use beui_text_layout::rich::{RichLayout, Shaper};
use beui_types::Color32;
use beui_types::{DEFAULT_FONT_SIZE, Piece, RichOptions, SpanStyle, TextRun};
use beui_types::{FontFamily, FontId, TextAlign, TextLayout, Weight};

const LINE_HEIGHT_RATIO: f32 = 1.15;

pub fn line_height(font_size: f32) -> f32 {
    (font_size * LINE_HEIGHT_RATIO).max(1.0)
}

#[derive(Clone, PartialEq, Eq)]
struct GalleyKey {
    text: String,
    size: u32,
    family: FontFamily,
    shape: Shaping,
    align: TextAlign,
    scale: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Shaping {
    line: u32,
    pub weight: Weight,
    pub italic: bool,
}

impl Shaping {
    fn of(font: FontId, layout: TextLayout, pixels_per_point: f32) -> Self {
        let line = layout.line_height.unwrap_or_else(|| line_height(font.size));
        let line = (line * pixels_per_point).round().max(1.0);
        Self {
            line: (line * layout.line_spacing.max(0.1))
                .round()
                .max(1.0)
                .to_bits(),
            weight: font.weight,
            italic: font.italic,
        }
    }

    pub fn line(self) -> f32 {
        f32::from_bits(self.line)
    }
}

#[derive(Clone, Copy)]
struct Request<'a> {
    text: &'a str,
    size: u32,
    family: FontFamily,
    shape: Shaping,
    align: TextAlign,
    scale: u32,
}

impl Request<'_> {
    fn matches(&self, key: &GalleyKey) -> bool {
        key.size == self.size
            && key.family == self.family
            && key.shape == self.shape
            && key.align == self.align
            && key.scale == self.scale
            && key.text == self.text
    }

    fn hash(&self) -> u64 {
        let mut hasher = FixedState::with_seed(0).build_hasher();
        self.text.hash(&mut hasher);
        self.size.hash(&mut hasher);
        self.family.hash(&mut hasher);
        self.shape.hash(&mut hasher);
        self.align.hash(&mut hasher);
        self.scale.hash(&mut hasher);
        hasher.finish()
    }

    fn key(&self) -> GalleyKey {
        GalleyKey {
            text: self.text.to_owned(),
            size: self.size,
            family: self.family,
            shape: self.shape,
            align: self.align,
            scale: self.scale,
        }
    }
}

/// How much a cache of layouts holds of what was asked for lately, and as much of what was before
/// that, in glyphs (`weight`) rather than in layouts: a line typed on is laid out anew for each
/// letter, and thousands of copies of a long one would be held by their number. `Fonts` has two
/// such caches, of whole lines and of wrapped texts, so it holds up to four times as much.
pub const GALLEY_CACHE_GLYPHS: usize = 1 << 16;
const GALLEY_WIDTHS_PER_TEXT: usize = 4;

pub trait FontBackend {
    fn shape(
        &mut self,
        line: &str,
        family: FontFamily,
        pixel_size: u32,
        shape: Shaping,
        pixels_per_point: f32,
    ) -> Galley;

    fn raster(&mut self, galley: &Galley, _raster: f32) -> Galley {
        galley.clone()
    }

    fn generation(&self) -> u64 {
        0
    }
}

type Buckets = HashMap<u64, Vec<(GalleyKey, Galley)>>;

#[derive(Default)]
struct GalleyCache {
    recent: Buckets,
    cooling: Buckets,
    /// The `weight` of what `recent` holds.
    held: usize,
}

/// What holding `galley` counts for: its glyphs, or the places of its carets where those are more,
/// as blanks have no glyph, and a few for what any takes.
fn weight(galley: &Galley) -> usize {
    let carets = galley.lines().iter().map(|line| line.cursors.len()).sum();
    galley.glyphs().len().max(carets) + 8
}

impl GalleyCache {
    fn find(&mut self, hash: u64, fits: impl Fn(&GalleyKey, &Galley) -> bool) -> Option<Galley> {
        let fits = |(key, galley): &(GalleyKey, Galley)| fits(key, galley);
        if let Some(bucket) = self.recent.get_mut(&hash)
            && let Some(found) = bucket.iter().position(fits)
        {
            let entry = bucket.remove(found);
            let galley = entry.1.clone();
            bucket.push(entry);
            return Some(galley);
        }
        let bucket = self.cooling.get_mut(&hash)?;
        let found = bucket.iter().position(fits)?;
        let (key, galley) = bucket.swap_remove(found);
        self.remember(hash, key, galley.clone());
        Some(galley)
    }

    fn remember(&mut self, hash: u64, key: GalleyKey, galley: Galley) {
        let adds = weight(&galley);
        if self.held + adds > GALLEY_CACHE_GLYPHS {
            self.cooling = std::mem::take(&mut self.recent);
            self.held = 0;
        }
        let bucket = self.recent.entry(hash).or_default();
        let widths = bucket.iter().filter(|(other, _)| *other == key).count();
        if widths >= GALLEY_WIDTHS_PER_TEXT
            && let Some(oldest) = bucket.iter().position(|(other, _)| *other == key)
        {
            self.held -= weight(&bucket.remove(oldest).1);
        }
        self.held += adds;
        bucket.push((key, galley));
    }

    fn clear(&mut self) {
        *self = Self::default();
    }
}

pub struct Fonts {
    backend: Box<dyn FontBackend>,
    lines: GalleyCache,
    wrapped: GalleyCache,
    backend_generation: u64,
    generation: u64,
}

struct LineShaper<'a> {
    fonts: &'a mut Fonts,
    layout: TextLayout,
    pixels_per_point: f32,
}

impl Shaper for LineShaper<'_> {
    fn galley(&mut self, text: &str, font: FontId) -> Galley {
        self.fonts
            .layout(text, font, self.layout, self.pixels_per_point)
    }
}

impl Fonts {
    pub fn new(backend: impl FontBackend + 'static) -> Self {
        Self::boxed(Box::new(backend))
    }

    pub fn boxed(backend: Box<dyn FontBackend>) -> Self {
        Self {
            backend_generation: backend.generation(),
            backend,
            lines: GalleyCache::default(),
            wrapped: GalleyCache::default(),
            generation: 0,
        }
    }

    pub fn replace(&mut self, backend: Box<dyn FontBackend>) -> Box<dyn FontBackend> {
        self.backend_generation = backend.generation();
        self.forget();
        std::mem::replace(&mut self.backend, backend)
    }

    pub fn generation(&mut self) -> u64 {
        let backend = self.backend.generation();
        if backend != self.backend_generation {
            self.backend_generation = backend;
            self.forget();
        }
        self.generation
    }

    fn forget(&mut self) {
        self.generation += 1;
        self.lines.clear();
        self.wrapped.clear();
    }

    pub fn layout(
        &mut self,
        text: &str,
        font: FontId,
        layout: TextLayout,
        pixels_per_point: f32,
    ) -> Galley {
        self.generation();
        let request = Request {
            text,
            size: ((font.size * pixels_per_point).round() as u32).max(1),
            family: font.family,
            shape: Shaping::of(font, layout, pixels_per_point),
            align: TextAlign::Start,
            scale: pixels_per_point.to_bits(),
        };
        if !text.contains('\n') {
            let line = self.line(request, pixels_per_point);
            if line.size().x <= layout.wrap_width {
                return line;
            }
        }
        let request = Request {
            align: layout.align,
            ..request
        };
        let hash = request.hash();
        let wrap = layout.wrap_width;
        if let Some(galley) = self.wrapped.find(hash, |key, galley| {
            request.matches(key) && galley.wraps().contains(wrap)
        }) {
            return galley;
        }
        let galley = self.lay_out(&[TextRun::new(text, font)], layout, pixels_per_point);
        self.wrapped.remember(hash, request.key(), galley.clone());
        galley
    }

    /// As `layout`, for a text of several runs, whose own font is the first's: a `Text` whose
    /// `Span`s are the others has the same lines.
    pub fn layout_runs(
        &mut self,
        runs: &[TextRun],
        layout: TextLayout,
        pixels_per_point: f32,
    ) -> Galley {
        if let [run] = runs {
            return self.layout(run.text, run.font, layout, pixels_per_point);
        }
        self.generation();
        self.lay_out(runs, layout, pixels_per_point)
    }

    pub fn rastered(&mut self, galley: &Galley, raster: f32) -> Galley {
        if raster == 1.0 || !raster.is_finite() || raster <= 0.0 || galley.glyphs().is_empty() {
            return galley.clone();
        }
        self.generation();
        self.backend.raster(galley, raster)
    }

    fn line(&mut self, request: Request, pixels_per_point: f32) -> Galley {
        let hash = request.hash();
        if let Some(galley) = self.lines.find(hash, |key, _| request.matches(key)) {
            return galley;
        }
        let galley = self.backend.shape(
            request.text,
            request.family,
            request.size,
            request.shape,
            pixels_per_point,
        );
        self.lines.remember(hash, request.key(), galley.clone());
        galley
    }

    fn lay_out(&mut self, runs: &[TextRun], layout: TextLayout, pixels_per_point: f32) -> Galley {
        let own = FontId::proportional(DEFAULT_FONT_SIZE);
        let font = runs.first().map_or(own, |run| run.font);
        let style = |font| SpanStyle::new(font, Color32::TRANSPARENT);
        let options = RichOptions {
            wrap_width: layout.wrap_width,
            padding: (0.0, 0.0),
            style: style(font),
            hang: 0,
            anywhere: false,
        };
        let mut shaper = LineShaper {
            fonts: self,
            layout: TextLayout {
                wrap_width: f32::INFINITY,
                align: TextAlign::Start,
                ..layout
            },
            pixels_per_point,
        };
        let pieces: Vec<Piece> = runs
            .iter()
            .map(|run| Piece::text(run.text, style(run.font)))
            .collect();
        let mut rich = RichLayout::new(&pieces, options, &mut shaper);
        let width = rich.size.x;
        rich.align(width, layout.align, |x| {
            (x * pixels_per_point).round() / pixels_per_point
        });
        let text: String = runs.iter().map(|run| run.text).collect();
        Galley::of_rich(&text, font, &rich, pixels_per_point)
    }
}
