//! What a frame draws, as beui-vello's shapes written into a vello_gpu scene: the items each
//! display's list holds (placed in its space's pixels, as `beui_core::draw` places a shape),
//! and the textures they sample.

use std::rc::Rc;

use be_lib_stable_hash::HashMap;
use beui_core::draw::Turn;
use beui_core::pictured::Pictured;
use beui_types::geometry::Region;
use beui_types::{ImageId, Vec2};
use beui_vello::vello_common::kurbo::{
    Affine, BezPath, PathEl, Point, Rect, Shape, Stroke, flatten,
};
use beui_vello::vello_common::paint::{ImageSource, PaintType, TextureRegion, Tint};
use beui_vello::vello_common::peniko::{BlendMode, Fill};
use beui_vello::{Canvas, Fade};
use vello_gpu::{Scene, TextureBindings, TextureId, geometry::RectU16};

use crate::{Rounding, Space, joined};

/// The coverage glyph atlas, the colour glyph atlas, and the first of the images.
const COVERAGE: TextureId = TextureId(1);
const COLOURS: TextureId = TextureId(2);
/// A filter's scene, which Vello blurs (`blur`).
const FILTERED: TextureId = TextureId(3);
const PICTURES: u64 = 16;

/// A shape placed in its space's pixels: a display list's entry, kept while the display is.
#[derive(Clone)]
pub(crate) enum Item {
    Rect {
        rect: [f32; 4],
        clip: [f32; 4],
        color: [u8; 4],
        radii: [f32; 4],
        stroke: f32,
        turn: Turn,
    },
    Glyph {
        rect: [f32; 4],
        clip: [f32; 4],
        color: [u8; 4],
        /// Where it lies in its atlas, in texels: left, top, width, height.
        region: [u32; 4],
        colored: bool,
        /// Whether it is the first of its text.
        starts: bool,
        turn: Turn,
    },
    Image {
        rect: [f32; 4],
        clip: [f32; 4],
        source: [f32; 4],
        image: Pictured,
        /// The level of the image's mip chain it samples.
        level: u32,
        tint: [u8; 4],
        radius: f32,
        smooth: bool,
        turn: Turn,
    },
    Line {
        clip: [f32; 4],
        segment: [f32; 4],
        width: f32,
        color: [u8; 4],
    },
    Punch {
        rect: [f32; 4],
        clip: [f32; 4],
        radius: f32,
        turn: Turn,
    },
    Path {
        path: Rc<BezPath>,
        style: Painted,
        /// From the path's points to the space's pixels.
        transform: Affine,
        /// Where it paints in the space, stroke and all.
        reach: [f32; 4],
        clip: [f32; 4],
        color: [u8; 4],
        /// Whether the fill meets the fills beside it on seams (`PathPaint::seamed`): those
        /// that follow it, alike but for their path, are filled with it as one nonzero path, so
        /// the edges they share cancel rather than each blending its own antialiasing.
        seamed: bool,
    },
}

#[derive(Clone, PartialEq)]
pub(crate) enum Painted {
    Fill(Fill),
    Stroke(Stroke),
}

impl Item {
    pub(crate) fn clip(&self) -> [f32; 4] {
        match self {
            Self::Rect { clip, .. }
            | Self::Glyph { clip, .. }
            | Self::Image { clip, .. }
            | Self::Line { clip, .. }
            | Self::Punch { clip, .. }
            | Self::Path { clip, .. } => *clip,
        }
    }

    /// Where it may paint in its space: its bounds, with a pixel to spare but for a plain fill
    /// or a punch, within its clip.
    fn reach(&self) -> [f32; 4] {
        let bounds = match self {
            Self::Rect {
                rect,
                stroke: 0.0,
                turn: Turn::NONE,
                ..
            }
            | Self::Punch {
                rect,
                turn: Turn::NONE,
                ..
            } => return crate::overlap(*rect, self.clip()),
            Self::Rect { rect, turn, .. }
            | Self::Glyph { rect, turn, .. }
            | Self::Image { rect, turn, .. }
            | Self::Punch { rect, turn, .. } => turn.swept(*rect),
            Self::Line { segment, width, .. } => {
                let [x, y, end_x, end_y] = *segment;
                [
                    x.min(end_x) - width,
                    y.min(end_y) - width,
                    x.max(end_x) + width,
                    y.max(end_y) + width,
                ]
            }
            Self::Path { reach, .. } => *reach,
        };
        let [left, top, right, bottom] = bounds;
        let bounds = [left - 1.0, top - 1.0, right + 1.0, bottom + 1.0];
        crate::overlap(bounds, self.clip())
    }

    pub(crate) fn picture(&self) -> Option<(&Pictured, u32)> {
        match self {
            Self::Image { image, level, .. } => Some((image, *level)),
            _ => None,
        }
    }
}

/// The textures a frame's items sample, as they were when the frame was prepared: a renderer
/// draws with these even after the atlas they came from was renewed.
#[derive(Default)]
pub(crate) struct Textures {
    coverage: Option<wgpu::TextureView>,
    colours: Option<wgpu::TextureView>,
    /// Each image level drawn: its id, view and size.
    pictures: HashMap<(ImageId, u32), (TextureId, wgpu::TextureView, [u32; 2])>,
}

impl Textures {
    pub(crate) fn of(shared: &crate::resources::Shared, using: &[(ImageId, u32)]) -> Self {
        let mut pictures = HashMap::default();
        for (index, (id, level)) in using.iter().enumerate() {
            let Some(picture) = shared.pictures.get(id) else {
                continue;
            };
            let Some((view, size)) = picture
                .levels
                .get((*level as usize).min(picture.levels.len().saturating_sub(1)))
            else {
                continue;
            };
            pictures.insert(
                (*id, *level),
                (TextureId(PICTURES + index as u64), view.clone(), *size),
            );
        }
        Self {
            coverage: Some(shared.atlas.view.clone()),
            colours: shared.colors.as_ref().map(|colors| colors.view.clone()),
            pictures,
        }
    }

    /// The bindings of the frame's textures, and of the filter scene `filtered` blurs.
    pub(crate) fn bindings(&self, filtered: Option<&wgpu::TextureView>) -> TextureBindings {
        let mut bindings = TextureBindings::new();
        if let Some(view) = filtered {
            bindings.insert(FILTERED, view.clone());
        }
        if let Some(view) = &self.coverage {
            bindings.insert(COVERAGE, view.clone());
        }
        if let Some(view) = &self.colours {
            bindings.insert(COLOURS, view.clone());
        }
        for (id, view, _) in self.pictures.values() {
            bindings.insert(*id, view.clone());
        }
        bindings
    }
}

/// A filter's scene, `size` pixels, blurred by `sigma` within `region`: the blur takes nothing
/// from outside the region, clamping at its edges.
pub(crate) fn blur(scene: &mut Scene, size: (u32, u32), region: [f32; 4], sigma: f32) {
    use beui_vello::vello_common::filter_effects::{EdgeMode, Filter, FilterPrimitive};
    let region = beui_vello::rect(region);
    scene.set_transform(Affine::IDENTITY);
    scene.push_layer(
        Some(&region.to_path(beui_vello::TOLERANCE)),
        None,
        None,
        None,
        Some(Filter::from_primitive(FilterPrimitive::gaussian_blur(
            sigma,
            EdgeMode::Duplicate,
        ))),
    );
    let mut taken = false;
    let mut canvas = Gpu(scene, &mut taken);
    beui_vello::image(
        &mut canvas,
        [0.0, 0.0, size.0 as f32, size.1 as f32],
        ImageSource::external_texture(FILTERED, TextureRegion::Full, true),
        [size.0 as f32, size.1 as f32],
        [255; 4],
        0.0,
        false,
        Affine::IDENTITY,
    );
    canvas.0.pop_layer();
}

/// vello_gpu's scene as the canvas beui's shapes are drawn on, and whether a layer was.
pub(crate) struct Gpu<'a>(pub(crate) &'a mut Scene, pub(crate) &'a mut bool);

impl Canvas for Gpu<'_> {
    fn set_transform(&mut self, transform: Affine) {
        self.0.set_transform(transform);
    }
    fn set_paint(&mut self, paint: PaintType) {
        self.0.set_paint(paint);
    }
    fn set_paint_transform(&mut self, transform: Affine) {
        self.0.set_paint_transform(transform);
    }
    fn set_tint(&mut self, tint: Option<Tint>) {
        self.0.set_tint(tint);
    }
    fn set_fill_rule(&mut self, rule: Fill) {
        self.0.set_fill_rule(rule);
    }
    fn set_stroke(&mut self, stroke: Stroke) {
        self.0.set_stroke(stroke);
    }
    fn fill_path(&mut self, path: &BezPath) {
        self.0.fill_path(path);
    }
    fn stroke_path(&mut self, path: &BezPath) {
        self.0.stroke_path(path);
    }
    fn fill_rect(&mut self, rect: &Rect) {
        self.0.fill_rect(rect);
    }
    fn push_clip_rect(&mut self, rect: &Rect) {
        self.0.push_clip_rect(rect);
    }
    fn push_clip_path(&mut self, path: &BezPath) {
        self.0.push_clip_path(path);
    }
    fn pop_clip(&mut self) {
        self.0.pop_clip();
    }
    fn push_layer(&mut self, blend: Option<BlendMode>, opacity: Option<f32>) {
        #[cfg(test)]
        crate::tests::LAYERS.set(crate::tests::LAYERS.get() + 1);
        *self.1 = true;
        self.0.push_layer(None, blend, opacity, None, None);
    }
    fn pop_layer(&mut self) {
        self.0.pop_layer();
    }
}

pub(crate) fn shifted(rect: [f32; 4], [x, y]: [f32; 2]) -> [f32; 4] {
    [rect[0] + x, rect[1] + y, rect[2] + x, rect[3] + y]
}

/// Where in the document's pixels `item`, placed in `space`, may paint.
pub(crate) fn reach(space: &Space, item: &Item) -> [f32; 4] {
    crate::overlap(shifted(item.reach(), space.translation), space.clip)
}

/// `color`, straight sRGB, at `strength` of its own.
fn dimmed([red, green, blue, alpha]: [u8; 4], strength: f32) -> [u8; 4] {
    [
        red,
        green,
        blue,
        (f32::from(alpha) * strength).round() as u8,
    ]
}

/// The target's pixels a punch erases whole, or none for one that needs a layer: rounded, turned,
/// at less than full strength, off the pixels, or within a fade.
pub(crate) fn hole(space: &Space, item: &Item, origin: Vec2, size: (u32, u32)) -> Option<[u32; 4]> {
    let Item::Punch {
        rect, radius, turn, ..
    } = item
    else {
        return None;
    };
    if !erases(space) || *radius > 0.0 || *turn != Turn::NONE {
        return None;
    }
    let shift = [
        space.translation[0] - origin.x,
        space.translation[1] - origin.y,
    ];
    let [left, top, right, bottom] =
        crate::overlap(shifted(*rect, shift), punchable(space, item, origin, size));
    let area = [left, top, right, bottom];
    let whole = area.iter().all(|edge| edge.fract() == 0.0) && held(space, area, origin);
    whole.then(|| {
        [
            left as u32,
            top as u32,
            (right - left).max(0.0) as u32,
            (bottom - top).max(0.0) as u32,
        ]
    })
}

/// Whether `item` is a punch that needs a layer.
pub(crate) fn ragged(space: &Space, item: &Item, origin: Vec2, size: (u32, u32)) -> bool {
    matches!(item, Item::Punch { .. }) && hole(space, item, origin, size).is_none()
}

/// `space`'s rounds in the target's pixels, whose top left lies at the document's pixel `origin`.
fn rounds(space: &Space, origin: Vec2) -> impl Iterator<Item = Rounding> + '_ {
    let by = [-origin.x, -origin.y];
    space.rounds.iter().map(move |round| Rounding {
        rect: shifted(round.rect, by),
        turn: match round.turn == Turn::NONE {
            true => round.turn,
            false => Turn {
                pivot: [round.turn.pivot[0] + by[0], round.turn.pivot[1] + by[1]],
                ..round.turn
            },
        },
        ..*round
    })
}

/// Whether none of `space`'s rounds cuts anything off `area`, some of the target's pixels.
fn held(space: &Space, area: [f32; 4], origin: Vec2) -> bool {
    area[0] >= area[2] || area[1] >= area[3] || rounds(space, origin).all(|round| round.holds(area))
}

/// What is within `round`, as a path.
fn outline(round: &Rounding) -> BezPath {
    let mut path = beui_vello::rounded_path(beui_vello::rect(round.rect), round.radii);
    path.apply_affine(turned(Affine::IDENTITY, round.turn));
    path
}

/// Whether a punch in `space` erases all of what it covers.
pub(crate) fn erases(space: &Space) -> bool {
    space.opacity >= 1.0 && space.widths.iter().all(|width| *width <= 0.0)
}

/// Where on the target `item` may punch.
fn punchable(space: &Space, item: &Item, origin: Vec2, size: (u32, u32)) -> [f32; 4] {
    let shift = [
        space.translation[0] - origin.x,
        space.translation[1] - origin.y,
    ];
    let bounds = crate::overlap(
        shifted(space.clip, [-origin.x, -origin.y]),
        [0.0, 0.0, size.0 as f32, size.1 as f32],
    );
    crate::overlap(shifted(item.clip(), shift), bounds)
}

/// The target's pixels that lie wholly in a punch at full strength, whatever its shape, as rects:
/// what earlier scenes drew there is cleared, since a layer of the scene erases only the scene's
/// own. On the pixels its edge only crosses, what they drew stays.
pub(crate) fn erased(space: &Space, item: &Item, origin: Vec2, size: (u32, u32)) -> Vec<[u32; 4]> {
    if let Some(hole) = hole(space, item, origin, size) {
        return vec![hole];
    }
    let Item::Punch {
        rect, radius, turn, ..
    } = item
    else {
        return Vec::new();
    };
    if !erases(space) {
        return Vec::new();
    }
    let base = Affine::translate((
        f64::from(space.translation[0] - origin.x),
        f64::from(space.translation[1] - origin.y),
    ));
    let mut path = beui_vello::rounded_path(beui_vello::rect(*rect), [*radius; 4]);
    path.apply_affine(turned(base, *turn));
    let corners = |path: BezPath| {
        let mut corners = Vec::new();
        flatten(path, beui_vello::TOLERANCE, |element| match element {
            PathEl::MoveTo(point) | PathEl::LineTo(point) => corners.push(point),
            _ => {}
        });
        corners
    };
    let rounds = rounds(space, origin).map(|round| corners(outline(&round)));
    let shapes: Vec<Vec<Point>> = [corners(path)].into_iter().chain(rounds).collect();
    // Each shape is convex, so what it holds of a line across it is one span.
    let span = |corners: &[Point], y: f64| {
        let (mut left, mut right) = (f64::INFINITY, f64::NEG_INFINITY);
        for (one, other) in corners.iter().zip(corners.iter().cycle().skip(1)) {
            if one.y.min(other.y) > y || one.y.max(other.y) < y {
                continue;
            }
            let ends = match one.y == other.y {
                true => [one.x, other.x],
                false => [one.x + (other.x - one.x) * (y - one.y) / (other.y - one.y); 2],
            };
            left = left.min(ends[0]).min(ends[1]);
            right = right.max(ends[0]).max(ends[1]);
        }
        (left, right)
    };
    let [left, top, right, bottom] = punchable(space, item, origin, size).map(f64::from);
    let (first, last) = shapes.iter().fold((top, bottom), |(first, last), corners| {
        let (least, most) = corners.iter().fold((bottom, top), |(least, most), corner| {
            (least.min(corner.y), most.max(corner.y))
        });
        (first.max(least), last.min(most))
    });
    let mut rects: Vec<[u32; 4]> = Vec::new();
    for y in first.ceil() as u32..last.floor().max(0.0) as u32 {
        let lines = shapes
            .iter()
            .flat_map(|corners| [y, y + 1].map(|line| span(corners, f64::from(line))));
        let (start, end) = lines.fold((left, right), |(start, end), (from, to)| {
            (start.max(from), end.min(to))
        });
        let (start, end) = (start.ceil(), end.floor());
        if start >= end {
            continue;
        }
        let row = [start as u32, y, (end - start) as u32, 1];
        match rects.last_mut() {
            Some(rect) if rect[0] == row[0] && rect[2] == row[2] && rect[1] + rect[3] == y => {
                rect[3] += 1;
            }
            _ => rects.push(row),
        }
    }
    rects
}

fn turned(base: Affine, turn: Turn) -> Affine {
    base * beui_vello::turn(turn.pivot, turn.cos, turn.sin)
}

/// Draws `items`, placed in `space`, onto the scene, whose pixels are the target's: the
/// document's pixel `origin` lies at its top left corner. Only `pixels`, some of the target's, are
/// drawn, and of those not the `holes` to come. `beneath` says which opaque colour alone lies
/// beneath an area, if one does.
pub(crate) fn run(
    canvas: &mut Gpu<'_>,
    space: &Space,
    items: &[&Item],
    origin: [f32; 2],
    textures: &Textures,
    (pixels, holes): (&[[u32; 4]], &[[u32; 4]]),
    beneath: impl Fn([f32; 4]) -> Option<[u8; 4]>,
) {
    if items.is_empty() {
        return;
    }
    let shift = [
        space.translation[0] - origin[0],
        space.translation[1] - origin[1],
    ];
    let bound = shifted(space.clip, [-origin[0], -origin[1]]);
    let fade = Fade {
        rect: shifted(space.fade, [-origin[0], -origin[1]]),
        widths: space.widths,
    };
    let extent = items
        .iter()
        .map(|item| crate::overlap(shifted(item.reach(), shift), bound))
        .filter(|[left, top, right, bottom]| left < right && top < bottom)
        .reduce(joined);
    let Some([left, top, right, bottom]) = extent else {
        return;
    };
    let extent = [left.floor(), top.floor(), right.ceil(), bottom.ceil()];
    let base = Affine::translate((f64::from(shift[0]), f64::from(shift[1])));
    // Each hole on a layer takes one in each rect.
    let punched = items.iter().any(|item| matches!(item, Item::Punch { .. }));
    let apart = if punched { 1 } else { APART };
    // Only the rounds that cut some of it, since everything clipped to a path is made strips.
    let rounds: Vec<Rounding> = rounds(space, Vec2::new(origin[0], origin[1]))
        .filter(|round| !round.holds(extent))
        .collect();
    canvas.set_transform(Affine::IDENTITY);
    for round in &rounds {
        canvas.push_clip_path(&outline(round));
    }
    clipped(canvas, extent, pixels, holes, apart, |canvas, drawn| {
        if !fade.fades() {
            placed(canvas, space, items, shift, textures, bound, drawn);
            return;
        }
        // Only what lies on a ramp is faded: between the ramps, where the fade changes nothing,
        // the items are drawn as they are. A hole erases what the layer holds, and what lies
        // beneath it by itself, so items with one stay on one layer.
        let between = match punched {
            true => [0.0; 4],
            false => between_ramps(fade),
        };
        let (between, ramps) = split(bound, between);
        let ramps: Vec<_> = ramps
            .into_iter()
            .filter_map(|ramp| Some((ramp, within(ramp, drawn).reduce(joined)?)))
            .filter(|(_, reached)| items.iter().any(|item| reaches(item, shift, *reached)))
            .collect();
        // Over one opaque colour the ramps need no layer: the colour drawn over the items fades
        // them.
        let colors = ramps.iter().map(|(_, reached)| beneath(*reached));
        if !punched
            && rounds.is_empty()
            && let Some(colors) = colors.collect::<Option<Vec<_>>>()
        {
            placed(canvas, space, items, shift, textures, bound, drawn);
            for ((ramp, _), color) in ramps.into_iter().zip(colors) {
                for part in within(ramp, drawn) {
                    beui_vello::fade_into(canvas, fade, part, color);
                }
            }
            return;
        }
        if let Some(between) = between {
            placed(canvas, space, items, shift, textures, between, drawn);
        }
        for (_, ramp) in ramps {
            let mut held = items.iter().filter(|item| reaches(item, shift, ramp));
            if let (Some(item), None) = (held.next(), held.next())
                && ramped(canvas, item, base, space.opacity, fade, (ramp, drawn))
            {
                continue;
            }
            canvas.set_transform(Affine::IDENTITY);
            canvas.push_clip_rect(&beui_vello::rect(ramp));
            if punched {
                // What lies beneath the layer is erased first, as much as the layer shows there.
                let holes = items.iter().filter_map(|item| match item {
                    Item::Punch {
                        rect,
                        clip,
                        radius,
                        turn,
                    } => Some((*rect, *radius, turned(base, *turn), shifted(*clip, shift))),
                    _ => None,
                });
                beui_vello::punch_beneath(canvas, holes, space.opacity, fade, ramp);
            }
            beui_vello::begin_fade(canvas);
            placed(canvas, space, items, shift, textures, ramp, drawn);
            beui_vello::end_fade(canvas, fade, ramp);
            canvas.pop_clip();
        }
    });
    for _ in &rounds {
        canvas.pop_clip();
    }
}

fn reaches(item: &Item, shift: [f32; 2], area: [f32; 4]) -> bool {
    crate::overlaps(shifted(item.reach(), shift), area)
}

/// Draws `item`, all that a ramp of `fade` holds, faded by it: a fill whose colour ramps needs no
/// layer. Whether it is one, and one edge alone ramps there.
fn ramped(
    canvas: &mut Gpu<'_>,
    item: &Item,
    base: Affine,
    strength: f32,
    fade: Fade,
    (ramp, drawn): ([f32; 4], &[[f32; 4]]),
) -> bool {
    let (path, rule, color, placed) = match item {
        Item::Rect {
            rect,
            color,
            radii,
            stroke: 0.0,
            turn,
            ..
        } => (
            Rc::new(beui_vello::rounded_path(beui_vello::rect(*rect), *radii)),
            Fill::NonZero,
            *color,
            turned(base, *turn),
        ),
        Item::Path {
            path,
            style: Painted::Fill(rule),
            transform,
            color,
            ..
        } => (Rc::clone(path), *rule, *color, base * *transform),
        _ => return false,
    };
    let Some(paint) = beui_vello::faded_paint(fade, ramp, dimmed(color, strength)) else {
        return false;
    };
    let mut path = Rc::unwrap_or_clone(path);
    path.apply_affine(placed);
    let [x, y] = [base.translation().x as f32, base.translation().y as f32];
    let clip = crate::overlap(ramp, shifted(item.clip(), [x, y]));
    for part in within(clip, drawn) {
        canvas.set_transform(Affine::IDENTITY);
        canvas.push_clip_rect(&beui_vello::rect(part));
        canvas.set_tint(None);
        canvas.set_paint(paint.clone());
        canvas.set_paint_transform(Affine::IDENTITY);
        canvas.set_fill_rule(rule);
        canvas.fill_path(&path);
        canvas.pop_clip();
    }
    true
}

/// Fills `pixels` of the target, but for `holes`, with `color`, straight sRGB.
pub(crate) fn fill(canvas: &mut Gpu<'_>, pixels: &[[u32; 4]], holes: &[[u32; 4]], color: [u8; 4]) {
    clipped(
        canvas,
        crate::OPEN,
        pixels,
        holes,
        APART,
        |canvas, drawn| {
            for part in drawn {
                beui_vello::filled_rect(canvas, *part, [0.0; 4], 0.0, color, Affine::IDENTITY);
            }
        },
    );
}

/// How many rects are each drawn by itself: twice what damage has, since rects of damage that cross
/// are cut where they do, and by a hole that reaches them. Each costs a look at every shape of the
/// run, where a path clip costs each shape its strips. More, as where several holes lie near a run,
/// draw right too, by the path.
const APART: usize = 2 * Region::MOST;

/// Has `draw` draw what lies in `extent` of `pixels`, but for `holes`: in the rects it is given,
/// each drawn by itself, since what is clipped to a rect is drawn as rects and what is clipped to
/// a path is not. Past `apart` rects, a path around them all clips the scene instead, and `draw`
/// is given the one around it.
fn clipped(
    canvas: &mut Gpu<'_>,
    extent: [f32; 4],
    pixels: &[[u32; 4]],
    holes: &[[u32; 4]],
    apart: usize,
    draw: impl FnOnce(&mut Gpu<'_>, &[[f32; 4]]),
) {
    let [left, top, right, bottom] = extent.map(|edge| edge as u32);
    let extent = [left, top, right - left, bottom - top];
    let near = |rects: &[[u32; 4]]| -> Vec<[u32; 4]> {
        rects
            .iter()
            .map(|rect| crate::intersected(extent, *rect))
            .filter(|[_, _, width, height]| *width > 0 && *height > 0)
            .collect()
    };
    let mut drawn = near(pixels);
    for hole in near(holes) {
        drawn = drawn
            .into_iter()
            .flat_map(|part| crate::around(part, hole))
            .collect();
    }
    let drawn: Vec<[f32; 4]> = drawn
        .into_iter()
        .map(|[left, top, width, height]| {
            [left, top, left + width, top + height].map(|edge| edge as f32)
        })
        .collect();
    let Some(around) = drawn.iter().copied().reduce(joined) else {
        return;
    };
    if drawn.len() <= apart {
        draw(canvas, &drawn);
        return;
    }
    let mut path = BezPath::new();
    for part in drawn {
        path.extend(beui_vello::rect(part).path_elements(beui_vello::TOLERANCE));
    }
    canvas.set_transform(Affine::IDENTITY);
    canvas.push_clip_path(&path);
    #[cfg(test)]
    crate::tests::PATH_CLIPS.set(crate::tests::PATH_CLIPS.get() + 1);
    draw(canvas, &[around]);
    canvas.pop_clip();
}

/// An opaque colour an item covers an area with, but for how far its space fades it there.
pub(crate) struct Laid {
    pub(crate) color: [u8; 4],
    pub(crate) faded: bool,
}

/// What `item`, placed in `space`, lays beneath `area`, some of the target's whole pixels: none if
/// it doesn't reach there, and otherwise the colour it covers all of it with, if it does.
pub(crate) fn lays(
    space: &Space,
    item: &Item,
    origin: [f32; 2],
    area: [f32; 4],
) -> Option<Option<Laid>> {
    let shift = [
        space.translation[0] - origin[0],
        space.translation[1] - origin[1],
    ];
    let clip = crate::overlap(
        shifted(item.clip(), shift),
        shifted(space.clip, [-origin[0], -origin[1]]),
    );
    if let Item::Rect {
        rect,
        color,
        radii,
        stroke,
        turn: Turn::NONE,
        ..
    } = item
    {
        let shown = crate::overlap(shifted(*rect, shift), clip);
        let [left, top, right, bottom] = shown;
        let reach = [left.floor(), top.floor(), right.ceil(), bottom.ceil()];
        let plain = *radii == [0.0; 4] && *stroke == 0.0 && color[3] == 255 && space.opacity >= 1.0;
        let covers = crate::overlap(shown, area) == area
            && held(space, area, Vec2::new(origin[0], origin[1]));
        let laid = Laid {
            color: *color,
            faded: space.widths.iter().any(|width| *width > 0.0),
        };
        return crate::overlaps(reach, area).then(|| (plain && covers).then_some(laid));
    }
    let reach = crate::overlap(shifted(item.reach(), shift), clip);
    crate::overlaps(reach, area).then_some(None)
}

/// The whole pixels a fade leaves as they are: past the ramp of each edge that has one.
fn between_ramps(Fade { rect, widths }: Fade) -> [f32; 4] {
    let inner = |axis: usize| match widths[axis] > 0.0 {
        true if axis < 2 => (rect[axis] + widths[axis]).ceil(),
        true => (rect[axis] - widths[axis]).floor(),
        false if axis < 2 => f32::NEG_INFINITY,
        false => f32::INFINITY,
    };
    std::array::from_fn(inner)
}

/// What of `bound` lies in `inner`, and what lies above it, below it, and to its sides.
fn split(bound: [f32; 4], inner: [f32; 4]) -> (Option<[f32; 4]>, Vec<[f32; 4]>) {
    let within = crate::overlap(bound, inner);
    let [left, top, right, bottom] = within;
    if left >= right || top >= bottom {
        return (None, vec![bound]);
    }
    let around = [
        [bound[0], bound[1], bound[2], top],
        [bound[0], bottom, bound[2], bound[3]],
        [bound[0], top, left, bottom],
        [right, top, bound[2], bottom],
    ];
    let around = around
        .into_iter()
        .filter(|[left, top, right, bottom]| left < right && top < bottom);
    (Some(within), around.collect())
}

/// What each of `parts` holds of `area`.
fn within(area: [f32; 4], parts: &[[f32; 4]]) -> impl Iterator<Item = [f32; 4]> {
    parts
        .iter()
        .map(move |part| crate::overlap(area, *part))
        .filter(|[left, top, right, bottom]| left < right && top < bottom)
}

/// Draws what `bound` holds of `items`, shifted by `shift`, in each rect of `drawn`.
fn placed(
    canvas: &mut Gpu<'_>,
    space: &Space,
    items: &[&Item],
    shift: [f32; 2],
    textures: &Textures,
    bound: [f32; 4],
    drawn: &[[f32; 4]],
) {
    for part in within(bound, drawn) {
        placed_in(canvas, space, items, shift, textures, part);
    }
}

/// Draws what `bound`, some of the target's pixels, holds of `items`, shifted by `shift`.
fn placed_in(
    canvas: &mut Gpu<'_>,
    space: &Space,
    items: &[&Item],
    shift: [f32; 2],
    textures: &Textures,
    bound: [f32; 4],
) {
    let base = Affine::translate((f64::from(shift[0]), f64::from(shift[1])));
    canvas.set_transform(Affine::IDENTITY);
    canvas.push_clip_rect(&beui_vello::rect(bound));
    let mut clipped = None;
    let mut at = 0;
    while at < items.len() {
        let item = &items[at];
        let joined = items[at + 1..]
            .iter()
            .take_while(|next| seamed_together(item, next))
            .count();
        let clip = shifted(item.clip(), shift);
        let reaches = items[at..=at + joined]
            .iter()
            .any(|item| crate::overlaps(shifted(item.reach(), shift), bound));
        if !reaches {
            at += 1 + joined;
            continue;
        }
        if clipped != Some(clip) {
            if clipped.is_some() {
                canvas.pop_clip();
            }
            canvas.set_transform(Affine::IDENTITY);
            canvas.push_clip_rect(&beui_vello::rect(clip));
            clipped = Some(clip);
        }
        match joined {
            0 => draw(canvas, item, base, space.opacity, textures),
            _ => {
                // Joined in the space's pixels: each piece placed by its own transform.
                let mut path = BezPath::new();
                for joining in &items[at..=at + joined] {
                    if let Item::Path {
                        path: piece,
                        transform,
                        ..
                    } = joining
                    {
                        path.extend(piece.iter().map(|element| *transform * element));
                    }
                }
                if let Item::Path { color, .. } = item {
                    beui_vello::filled_path(
                        canvas,
                        &path,
                        Fill::NonZero,
                        dimmed(*color, space.opacity),
                        base,
                    );
                }
            }
        }
        at += 1 + joined;
    }
    if clipped.is_some() {
        canvas.pop_clip();
    }
    canvas.pop_clip();
}

/// Whether `next` is a seamed nonzero fill alike to the seamed nonzero fill `first`: in the same
/// space (so the same fade and rounds), with the same clip and colour. beui-paint-raster's
/// `seamed_together` is the same rule.
fn seamed_together(first: &Item, next: &Item) -> bool {
    match (first, next) {
        (
            Item::Path {
                style,
                clip,
                color,
                seamed: true,
                ..
            },
            Item::Path {
                style: next_style,
                clip: next_clip,
                color: next_color,
                seamed: true,
                ..
            },
        ) => {
            *style == Painted::Fill(Fill::NonZero)
                && style == next_style
                && clip == next_clip
                && color == next_color
        }
        _ => false,
    }
}

/// Draws `item` at `strength` of its own.
fn draw(canvas: &mut Gpu<'_>, item: &Item, base: Affine, strength: f32, textures: &Textures) {
    match item {
        Item::Rect {
            rect,
            color,
            radii,
            stroke,
            turn,
            ..
        } => beui_vello::filled_rect(
            canvas,
            *rect,
            *radii,
            *stroke,
            dimmed(*color, strength),
            turned(base, *turn),
        ),
        Item::Glyph {
            rect,
            color,
            region: [left, top, width, height],
            colored,
            turn,
            ..
        } => {
            let id = match colored {
                true => COLOURS,
                false => COVERAGE,
            };
            let region = RectU16::new(
                *left as u16,
                *top as u16,
                (left + width) as u16,
                (top + height) as u16,
            );
            beui_vello::glyph(
                canvas,
                *rect,
                ImageSource::external_texture(id, TextureRegion::Rect(region), true),
                [*width as f32, *height as f32],
                *colored,
                dimmed(*color, strength),
                turned(base, *turn),
            );
        }
        Item::Image {
            rect,
            source,
            image,
            level,
            tint,
            radius,
            smooth,
            turn,
            ..
        } => {
            let Some((id, _, [width, height])) = textures.pictures.get(&(image.id(), *level))
            else {
                return;
            };
            let (width, height) = (*width as f32, *height as f32);
            let texels = [
                (source[0] * width).round(),
                (source[1] * height).round(),
                (source[2] * width).round(),
                (source[3] * height).round(),
            ];
            let (region, size) = match texels == [0.0, 0.0, width, height] {
                true => (TextureRegion::Full, [width, height]),
                false if texels[2] > texels[0] && texels[3] > texels[1] => (
                    TextureRegion::Rect(RectU16::new(
                        texels[0] as u16,
                        texels[1] as u16,
                        texels[2] as u16,
                        texels[3] as u16,
                    )),
                    [texels[2] - texels[0], texels[3] - texels[1]],
                ),
                false => return,
            };
            beui_vello::image(
                canvas,
                *rect,
                ImageSource::external_texture(*id, region, true),
                size,
                dimmed(*tint, strength),
                *radius,
                *smooth,
                turned(base, *turn),
            );
        }
        Item::Line {
            segment,
            width,
            color,
            ..
        } => beui_vello::segment(canvas, *segment, *width, dimmed(*color, strength), base),
        Item::Punch {
            rect, radius, turn, ..
        } => beui_vello::punch(canvas, *rect, *radius, strength, turned(base, *turn)),
        Item::Path {
            path,
            style,
            transform,
            color,
            ..
        } => match style {
            Painted::Fill(rule) => beui_vello::filled_path(
                canvas,
                path,
                *rule,
                dimmed(*color, strength),
                base * *transform,
            ),
            Painted::Stroke(stroke) => beui_vello::stroked_path(
                canvas,
                path,
                stroke.clone(),
                dimmed(*color, strength),
                base * *transform,
            ),
        },
    }
}
