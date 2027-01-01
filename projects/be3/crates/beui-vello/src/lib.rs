//! beui's shapes drawn with Vello. Each shape has one encoding here, which beui-renderer-wgpu
//! writes into a vello_gpu scene and beui-paint-raster into a vello_cpu context, so the GPU and
//! the rasterizer paint the same pixels. Every coordinate is a pixel of the target.

pub use vello_common;
use vello_common::kurbo::{
    Affine, BezPath, Cap, Circle, Join, Line, PathEl, Point, Rect, RoundedRect, RoundedRectRadii,
    Shape, Stroke,
};
use vello_common::paint::{Image, ImageSource, PaintType, Tint, TintMode};
use vello_common::peniko::{
    BlendMode, Color, Compose, Extend, Fill, Gradient, ImageQuality, ImageSampler, Mix,
};

/// How closely curves are flattened, in pixels.
pub const TOLERANCE: f64 = 0.1;

/// What a shape is drawn onto: the calls vello_gpu's `Scene` and vello_cpu's `RenderContext`
/// share, which each caller forwards from a wrapper of its own.
pub trait Canvas {
    fn set_transform(&mut self, transform: Affine);
    fn set_paint(&mut self, paint: PaintType);
    fn set_paint_transform(&mut self, transform: Affine);
    fn set_tint(&mut self, tint: Option<Tint>);
    fn set_fill_rule(&mut self, rule: Fill);
    fn set_stroke(&mut self, stroke: Stroke);
    fn fill_path(&mut self, path: &BezPath);
    fn stroke_path(&mut self, path: &BezPath);
    fn fill_rect(&mut self, rect: &Rect);
    fn push_clip_rect(&mut self, rect: &Rect);
    fn push_clip_path(&mut self, path: &BezPath);
    fn pop_clip(&mut self);
    fn push_layer(&mut self, blend: Option<BlendMode>, opacity: Option<f32>);
    fn pop_layer(&mut self);
}

/// A straight-alpha sRGB colour, as beui's `Color32` holds it.
pub fn color([red, green, blue, alpha]: [u8; 4]) -> Color {
    Color::from_rgba8(red, green, blue, alpha)
}

/// The rotation about `pivot` by the angle whose cosine and sine are given.
pub fn turn(pivot: [f32; 2], cos: f32, sin: f32) -> Affine {
    if sin == 0.0 && cos == 1.0 {
        return Affine::IDENTITY;
    }
    Affine::rotate_about(
        f64::from(sin).atan2(f64::from(cos)),
        Point::new(f64::from(pivot[0]), f64::from(pivot[1])),
    )
}

pub fn rect([left, top, right, bottom]: [f32; 4]) -> Rect {
    Rect::new(
        f64::from(left),
        f64::from(top),
        f64::from(right),
        f64::from(bottom),
    )
}

fn plain(canvas: &mut impl Canvas, transform: Affine, paint: [u8; 4]) {
    canvas.set_transform(transform);
    canvas.set_paint(color(paint).into());
    canvas.set_paint_transform(Affine::IDENTITY);
    canvas.set_tint(None);
    canvas.set_fill_rule(Fill::NonZero);
}

/// The rounded rect `bounds` with each corner's radius (top left, top right, bottom right,
/// bottom left) no larger than half its shorter side.
pub fn rounded(bounds: Rect, radii: [f32; 4]) -> RoundedRect {
    let limit = bounds.width().min(bounds.height()).max(0.0) / 2.0;
    let [top_left, top_right, bottom_right, bottom_left] =
        radii.map(|radius| f64::from(radius).clamp(0.0, limit));
    RoundedRect::from_rect(
        bounds,
        RoundedRectRadii::new(top_left, top_right, bottom_right, bottom_left),
    )
}

/// The largest radius kurbo draws a quarter arc as one cubic at `TOLERANCE`
/// (`Arc::append_iter`'s subdivisions, `(1.1163 * radius / tolerance)^(1/6) / 4`, reach 1),
/// less a hair, so a radius that rounds either way at the edge is left to kurbo.
const ONE_CUBIC_RADIUS: f64 = 4096.0 * TOLERANCE / 1.1163 - 1e-6;

/// `rounded(bounds, radii)` as a path flattened at `TOLERANCE`: the path kurbo makes of it, each
/// corner one cubic whose arms are 4/3·tan(π/8) of its radius, built without kurbo's arc
/// sampling, whose sines and cosines for every corner of every rounded rect (a canvas's grid of
/// dots, every button) were a fifth of an app's frame while it drew. A corner kurbo would split
/// into more cubics is left to kurbo.
pub fn rounded_path(bounds: Rect, radii: [f32; 4]) -> BezPath {
    let shape = rounded(bounds, radii);
    let RoundedRectRadii {
        top_left,
        top_right,
        bottom_right,
        bottom_left,
    } = shape.radii();
    if [top_left, top_right, bottom_right, bottom_left]
        .iter()
        .any(|radius| *radius >= ONE_CUBIC_RADIUS)
    {
        return shape.to_path(TOLERANCE);
    }
    let arm = (4.0 / 3.0) * (0.25 * std::f64::consts::FRAC_PI_2).tan();
    let Rect { x0, y0, x1, y1 } = shape.rect();
    let mut path = BezPath::with_capacity(10);
    let (r, k) = (top_left, top_left * arm);
    path.move_to((x0, y0 + r));
    path.curve_to((x0, y0 + r - k), (x0 + r - k, y0), (x0 + r, y0));
    let (r, k) = (top_right, top_right * arm);
    path.line_to((x1 - r, y0));
    path.curve_to((x1 - r + k, y0), (x1, y0 + r - k), (x1, y0 + r));
    let (r, k) = (bottom_right, bottom_right * arm);
    path.line_to((x1, y1 - r));
    path.curve_to((x1, y1 - r + k), (x1 - r + k, y1), (x1 - r, y1));
    let (r, k) = (bottom_left, bottom_left * arm);
    path.line_to((x0 + r, y1));
    path.curve_to((x0 + r - k, y1), (x0, y1 - r + k), (x0, y1 - r));
    path.close_path();
    path
}

/// A rect filled, or outlined `stroke_width` wide inside its edge, with rounded corners.
pub fn filled_rect(
    canvas: &mut impl Canvas,
    bounds: [f32; 4],
    radii: [f32; 4],
    stroke_width: f32,
    paint: [u8; 4],
    transform: Affine,
) {
    let bounds = rect(bounds);
    plain(canvas, transform, paint);
    let width = f64::from(stroke_width);
    if width <= 0.0 || 2.0 * width >= bounds.width().min(bounds.height()) {
        match radii.iter().all(|radius| *radius <= 0.0) {
            true => canvas.fill_rect(&bounds),
            false => canvas.fill_path(&rounded_path(bounds, radii)),
        }
        return;
    }
    let inset = bounds.inset(-width / 2.0);
    let radii = radii.map(|radius| (radius - stroke_width / 2.0).max(0.0));
    canvas.set_stroke(Stroke::new(width).with_join(Join::Miter));
    canvas.stroke_path(&rounded_path(inset, radii));
}

/// A segment `width` wide with round caps.
pub fn segment(
    canvas: &mut impl Canvas,
    [x0, y0, x1, y1]: [f32; 4],
    width: f32,
    paint: [u8; 4],
    transform: Affine,
) {
    plain(canvas, transform, paint);
    let (from, to) = (
        Point::new(f64::from(x0), f64::from(y0)),
        Point::new(f64::from(x1), f64::from(y1)),
    );
    let width = f64::from(width);
    if from == to {
        canvas.fill_path(&Circle::new(from, width / 2.0).to_path(TOLERANCE));
        return;
    }
    canvas.set_stroke(Stroke::new(width).with_caps(Cap::Round));
    canvas.stroke_path(&Line::new(from, to).to_path(TOLERANCE));
}

/// A path filled with `rule`.
pub fn filled_path(
    canvas: &mut impl Canvas,
    path: &BezPath,
    rule: Fill,
    paint: [u8; 4],
    transform: Affine,
) {
    plain(canvas, transform, paint);
    canvas.set_fill_rule(rule);
    canvas.fill_path(path);
}

/// A path stroked with `stroke`: one of level and upright lines alone on whole pixels, as a rect's
/// edges are, so that none of them blurs over the pixels beside it.
pub fn stroked_path(
    canvas: &mut impl Canvas,
    path: &BezPath,
    stroke: Stroke,
    paint: [u8; 4],
    transform: Affine,
) {
    plain(canvas, transform, paint);
    match on_pixels(path, stroke.width, transform) {
        Some((path, width)) => {
            canvas.set_stroke(Stroke { width, ..stroke });
            canvas.stroke_path(&path);
        }
        None => {
            canvas.set_stroke(stroke);
            canvas.stroke_path(path);
        }
    }
}

/// How far below a half a pixel may be for it to round up still, as a scale puts it there.
const HALF_SHORT: f64 = 1.0e-3;

/// `path` with each of its lines moved across itself, by less than a pixel, so that a stroke `width`
/// wide covers whole pixels, and that stroke's width: none for what has a line that is neither level
/// nor upright in `transform`, or a stroke thinner than a pixel, which is fainter for it.
fn on_pixels(path: &BezPath, width: f64, transform: Affine) -> Option<(BezPath, f64)> {
    let [scale, across, down, scale_y, left, top] = transform.as_coeffs();
    let pixels = width * scale;
    if across != 0.0 || down != 0.0 || scale != scale_y || pixels < 1.0 {
        return None;
    }
    let whole = pixels.round();
    let moved = |at: f64, shift: f64| {
        let edge = (at * scale + shift - pixels / 2.0 + 0.5 + HALF_SHORT).floor();
        (edge + whole / 2.0 - shift) / scale
    };
    // Each subpath's points, and whether it closes.
    let mut lines: Vec<(Vec<Point>, bool)> = Vec::new();
    for element in path.elements() {
        match *element {
            PathEl::MoveTo(to) => lines.push((vec![to], false)),
            PathEl::LineTo(to) => lines.last_mut()?.0.push(to),
            PathEl::ClosePath => lines.last_mut()?.1 = true,
            PathEl::QuadTo(..) | PathEl::CurveTo(..) => return None,
        }
    }
    let mut out = BezPath::new();
    for (points, closed) in lines {
        let count = points.len();
        let mut placed = points.clone();
        let ends = match closed {
            true => count,
            false => count - 1,
        };
        for from in 0..ends {
            let to = (from + 1) % count;
            let (level, upright) = (
                points[from].y == points[to].y,
                points[from].x == points[to].x,
            );
            if !level && !upright {
                return None;
            }
            for at in [from, to] {
                if level && !upright {
                    placed[at].y = moved(points[at].y, top);
                }
                if upright && !level {
                    placed[at].x = moved(points[at].x, left);
                }
            }
        }
        for (index, point) in placed.into_iter().enumerate() {
            match index {
                0 => out.move_to(point),
                _ => out.line_to(point),
            }
        }
        if closed {
            out.close_path();
        }
    }
    Some((out, whole / scale))
}

/// How a texture is sampled: nearest where each texel lands on one pixel, smooth otherwise.
pub fn quality(smooth: bool) -> ImageQuality {
    match smooth {
        true => ImageQuality::Medium,
        false => ImageQuality::Low,
    }
}

/// The paint that lays `texels` (the size of `source`'s region) over `bounds`.
fn laid(
    canvas: &mut impl Canvas,
    source: ImageSource,
    texels: [f32; 2],
    bounds: Rect,
    quality: ImageQuality,
    alpha: f32,
) {
    canvas.set_paint(PaintType::Image(Image {
        image: source,
        sampler: ImageSampler {
            x_extend: Extend::Pad,
            y_extend: Extend::Pad,
            quality,
            alpha,
        },
    }));
    canvas.set_paint_transform(
        Affine::translate((bounds.x0, bounds.y0))
            * Affine::scale_non_uniform(
                bounds.width() / f64::from(texels[0].max(1.0)),
                bounds.height() / f64::from(texels[1].max(1.0)),
            ),
    );
}

/// A glyph: its texels laid over `bounds`. A coverage glyph is tinted in `paint`, reading the
/// texels' alpha; a colour glyph keeps its own colours, at `paint`'s alpha.
pub fn glyph(
    canvas: &mut impl Canvas,
    bounds: [f32; 4],
    source: ImageSource,
    texels: [f32; 2],
    colored: bool,
    paint: [u8; 4],
    transform: Affine,
) {
    let bounds = rect(bounds);
    canvas.set_transform(transform);
    canvas.set_fill_rule(Fill::NonZero);
    let exact = (bounds.width() - f64::from(texels[0])).abs() < 1.0e-3
        && (bounds.height() - f64::from(texels[1])).abs() < 1.0e-3
        && transform == Affine::IDENTITY;
    let alpha = match colored {
        true => f32::from(paint[3]) / 255.0,
        false => 1.0,
    };
    laid(canvas, source, texels, bounds, quality(!exact), alpha);
    canvas.set_tint((!colored).then(|| Tint {
        color: color(paint),
        mode: TintMode::AlphaMask,
    }));
    canvas.fill_rect(&bounds);
    canvas.set_tint(None);
}

/// An image: `source`'s region of `texels` laid over `bounds`, its corners rounded by `radius`,
/// each texel multiplied by `tint`.
#[allow(clippy::too_many_arguments)]
pub fn image(
    canvas: &mut impl Canvas,
    bounds: [f32; 4],
    source: ImageSource,
    texels: [f32; 2],
    tint: [u8; 4],
    radius: f32,
    smooth: bool,
    transform: Affine,
) {
    let bounds = rect(bounds);
    canvas.set_transform(transform);
    canvas.set_fill_rule(Fill::NonZero);
    laid(canvas, source, texels, bounds, quality(smooth), 1.0);
    canvas.set_tint((tint != [255; 4]).then(|| Tint {
        color: color(tint),
        mode: TintMode::Multiply,
    }));
    match radius > 0.0 {
        true => canvas.fill_path(&rounded_path(bounds, [radius; 4])),
        false => canvas.fill_rect(&bounds),
    }
    canvas.set_tint(None);
}

/// Erases what lies under the rounded rect, by its coverage, at `strength`: a layer blended
/// destination-out.
pub fn punch(
    canvas: &mut impl Canvas,
    bounds: [f32; 4],
    radius: f32,
    strength: f32,
    transform: Affine,
) {
    canvas.push_layer(
        Some(BlendMode::new(Mix::Normal, Compose::DestOut)),
        (strength < 1.0).then_some(strength),
    );
    hole(canvas, bounds, radius, transform);
    canvas.pop_layer();
}

fn hole(canvas: &mut impl Canvas, bounds: [f32; 4], radius: f32, transform: Affine) {
    plain(canvas, transform, [0, 0, 0, 255]);
    match radius > 0.0 {
        true => canvas.fill_path(&rounded_path(rect(bounds), [radius; 4])),
        false => canvas.fill_rect(&rect(bounds)),
    }
}

/// A `punch`: its bounds, corner radius and transform, and the clip it is within.
pub type Hole = ([f32; 4], f32, Affine, [f32; 4]);

/// Erases `holes` from what lies beneath a layer yet to begin that `fade` fades within `bounds`,
/// as much as it leaves of the layer: a punch in the layer reaches nothing beneath it.
pub fn punch_beneath(
    canvas: &mut impl Canvas,
    holes: impl IntoIterator<Item = Hole>,
    strength: f32,
    fade: Fade,
    bounds: [f32; 4],
) {
    canvas.push_layer(
        Some(BlendMode::new(Mix::Normal, Compose::DestOut)),
        (strength < 1.0).then_some(strength),
    );
    for (rect_of, radius, transform, clip) in holes {
        canvas.set_transform(Affine::IDENTITY);
        canvas.push_clip_rect(&rect(clip));
        hole(canvas, rect_of, radius, transform);
        canvas.pop_clip();
    }
    end_fade(canvas, fade, bounds);
}

/// Where a fade ramps what it holds from transparent to opaque: across `widths` (left, top,
/// right, bottom) inward from each edge of `rect`. A zero width does not fade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    pub rect: [f32; 4],
    pub widths: [f32; 4],
}

impl Fade {
    pub fn fades(&self) -> bool {
        self.widths.iter().any(|width| *width > 0.0)
    }
}

/// Begins what `end_fade` fades: an isolated layer.
pub fn begin_fade(canvas: &mut impl Canvas) {
    canvas.push_layer(None, None);
}

/// Ends the layer `begin_fade` began, fading it by `fade` within `bounds`: for each faded edge
/// that ramps there, a layer blended destination-in holding the edge's ramp.
pub fn end_fade(canvas: &mut impl Canvas, fade: Fade, bounds: [f32; 4]) {
    for ramp in ramps(fade, bounds) {
        canvas.push_layer(Some(BlendMode::new(Mix::Normal, Compose::DestIn)), None);
        ramped(canvas, ramp, [[0, 0, 0, 0], [0, 0, 0, 255]], bounds);
        canvas.pop_layer();
    }
    canvas.pop_layer();
}

/// Fades what is drawn within `bounds` by `fade` into `beneath`, the opaque colour that all of
/// it was drawn on: the colour over it, as strong as the fade is weak. Shows what a layer faded
/// and composed onto the colour shows, without the layer.
pub fn fade_into(canvas: &mut impl Canvas, fade: Fade, bounds: [f32; 4], beneath: [u8; 4]) {
    let [red, green, blue, _] = beneath;
    for ramp in ramps(fade, bounds) {
        let across = std::array::from_fn(|axis| match axis {
            0 | 1 => bounds[axis].max(ramp.within[axis]),
            _ => bounds[axis].min(ramp.within[axis]),
        });
        ramped(canvas, ramp, [beneath, [red, green, blue, 0]], across);
    }
}

/// What a fill of `color` is painted in for `fade` to fade it within `bounds`, or nothing where
/// more than one of its edges ramps there.
pub fn faded_paint(fade: Fade, bounds: [f32; 4], color: [u8; 4]) -> Option<PaintType> {
    let mut ramps = ramps(fade, bounds);
    let (Some(ramp), None) = (ramps.next(), ramps.next()) else {
        return None;
    };
    let [red, green, blue, _] = color;
    Some(PaintType::Gradient(
        Gradient::new_linear(ramp.from, ramp.to)
            .with_stops([[red, green, blue, 0], color].map(self::color)),
    ))
}

/// An edge's ramp: from where nothing shows to where all does, and the whole pixels it reaches.
#[derive(Clone, Copy)]
struct Ramp {
    from: (f64, f64),
    to: (f64, f64),
    within: [f32; 4],
}

/// The ramps of `fade` that `bounds` reach: an edge whose ramp ends before them leaves them as
/// they are.
fn ramps(Fade { rect, widths }: Fade, bounds: [f32; 4]) -> impl Iterator<Item = Ramp> {
    (0..4).filter_map(move |edge| {
        let far = edge >= 2;
        let inward = if far { -widths[edge] } else { widths[edge] };
        let (start, end) = (rect[edge], rect[edge] + inward);
        let reaches = match far {
            true => bounds[edge] > end,
            false => bounds[edge] < end,
        };
        let point = |at: f32| match edge % 2 {
            0 => (f64::from(at), 0.0),
            _ => (0.0, f64::from(at)),
        };
        let mut within = [
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::INFINITY,
        ];
        match far {
            true => within[edge - 2] = end.floor(),
            false => within[edge + 2] = end.ceil(),
        }
        (widths[edge] > 0.0 && reaches).then(|| Ramp {
            from: point(start),
            to: point(end),
            within,
        })
    })
}

/// Fills `bounds` with a gradient across `ramp` of the straight sRGB `colors`.
fn ramped(canvas: &mut impl Canvas, ramp: Ramp, colors: [[u8; 4]; 2], bounds: [f32; 4]) {
    canvas.set_transform(Affine::IDENTITY);
    canvas.set_tint(None);
    canvas.set_paint(PaintType::Gradient(
        Gradient::new_linear(ramp.from, ramp.to).with_stops(colors.map(color)),
    ));
    // The ramp lies in the target's pixels: not through what a glyph or image drawn before it
    // left as the paint's transform.
    canvas.set_paint_transform(Affine::IDENTITY);
    canvas.fill_rect(&rect(bounds));
}

/// Which level of a texture's mip chain (each level half the one before, level 0 the texture)
/// draws `texels` onto `pixels`: the largest whose texels are still no fewer than the pixels.
pub fn mip_level(texels: [f32; 2], pixels: [f32; 2]) -> u32 {
    let spread = |axis: usize| texels[axis] / pixels[axis].abs().max(1.0e-3);
    let spread = spread(0).max(spread(1));
    match spread > 1.0 && spread.is_finite() {
        true => spread.log2().floor() as u32,
        false => 0,
    }
}

#[cfg(test)]
mod tests;
