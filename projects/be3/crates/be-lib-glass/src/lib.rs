//! Draws slabs of refracting glass over a picture of what is behind them. It knows wgpu and the
//! panes a view reports (`EffectPane`, whose parameters are a be-lib-glass-look `GlassLook`), and
//! nothing of windows, layers, themes or apps.
//!
//! One eye sits before the middle of the picture, so glass bends what is behind it by where it is.
//! `Glass::lay` places the slabs of a frame, bottom first; each is then drawn (`Glass::draw`) into
//! the `Picture` once what lies under it is. A pixel of glass shows nothing further from it than
//! `REACH`, so only what is that near a change is drawn again. How thick glass is, how it bends
//! light and how its edges shine are constants here and in `glass.wgsl`: all glass is one glass.

use be_lib_geometry::{Pos2, Rect, Vec2, pos2, vec2};
use be_lib_ui_types::effect::{EffectPane, HostEffects};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

/// How thick a slab is and how wide its bevels are, in points.
const THICKNESS: f32 = 10.0;
const BEVEL: f32 = 1.5;
/// How far in from a plate's edge its inside starts, which nothing shows through: past the bevel
/// and the pixel around its end.
const RIM: f32 = 2.0;
/// The least rounding of a corner, where a piece meets another.
const PIECE_RADIUS: f32 = 1.0;
/// How far past a pane that changed the panes beside it look different, in points: light goes
/// through the sides of one into the next.
pub const SPILL: f32 = THICKNESS * 2.0;
/// How far from the eye a picture is as high as one unit (`FOCAL` in `glass.wgsl`).
const FOCAL: f32 = 1.2;
/// How far the floor is under all the slabs (`FLOOR` in `glass.wgsl`).
const FLOOR: f32 = 6.15;
/// The nearest the face of a slab over its page is, in a picture so low that the eye would be in it.
const NEAREST: f32 = 1.0;
/// How far from itself a pixel of glass shows what is behind it, in points.
pub const REACH: f32 = 80.0;
/// The furthest frost scatters light at the slab's face, in points, however high the picture is.
/// The furthest sample of a pixel is then some 31 on the floor, and a pixel reads its blurriest copy
/// at least 40 away, of which light may go `ASIDE` before it scatters: none is held back.
const SCATTER: f32 = 26.0;
/// How many halvings of the picture frost may read, at most, and what a picture's sides are
/// multiples of, so that each of them is exact.
const LEVELS: u32 = 7;
const STEP: u32 = 256;
/// How many pixels of the picture, across and down, one of `Picture::soft` stands for (`SOFT` in
/// `glass.wgsl`), and how far a pixel scatters light, in pixels, for that to be fine enough.
const SOFT: u32 = 4;
const SOFTENED: f32 = 2.0 * SOFT as f32;
/// How far from itself a pixel of glass may read that, in points: light goes aside in the glass.
const ASIDE: f32 = 8.0;
/// The format of a picture, which holds sRGB-encoded values.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub use be_lib_glass_look::{GlassHang, GlassLook, GlassSide, GlassStain, NAME, ONLY};

/// How far away at most the face of a slab that hangs so is, in a picture this high.
fn furthest(hang: GlassHang, height: f32) -> f32 {
    match hang {
        GlassHang::Behind => 5.5,
        GlassHang::Page(over) => {
            let face = FLOOR * (1.0 - (1.0 + over) * THICKNESS / FOCAL / height);
            face.max(NEAREST)
        }
    }
}

/// How `panes` hang as one slab: as far up as any of them does.
pub fn hang(panes: &[GlassPane]) -> GlassHang {
    let hangs = panes.iter().map(|pane| pane.look.hang);
    let highest = hangs.reduce(|one, other| match (one, other) {
        (GlassHang::Page(one), GlassHang::Page(other)) => GlassHang::Page(one.max(other)),
        (GlassHang::Behind, other) => other,
        (one, GlassHang::Behind) => one,
    });
    highest.unwrap_or_default()
}

/// How wide the frost of a slab that hangs so scatters light at its face, and how much wider with
/// each unit further away.
fn scatter(hang: GlassHang) -> [f32; 2] {
    match hang {
        GlassHang::Behind => [1.0, 0.35],
        GlassHang::Page(_) => [0.75, 1.0],
    }
}

/// One piece of a slab of glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassPane {
    pub rect: Rect,
    /// The rounding of its corners, from its top left clockwise.
    pub radii: [f32; 4],
    pub look: GlassLook,
}

impl GlassPane {
    /// Where it shows to `eye`, its sides too (`Eye::sees`).
    pub fn seen(&self, eye: Eye) -> Rect {
        let (own, mut seen) = (self.rect, eye.sees(self.rect));
        let Some(only) = self.look.only else {
            return seen;
        };
        (seen.min.y, seen.max.y) = (own.min.y, own.max.y);
        match only {
            GlassSide::Left => seen.max.x = own.max.x,
            GlassSide::Right => seen.min.x = own.min.x,
        }
        seen
    }

    /// The glass it is: `rect`, or so much more of what it is the edge of that none of its other
    /// sides shows.
    fn body(&self) -> Rect {
        let Some(only) = self.look.only else {
            return self.rect;
        };
        let mut body = self.rect.expand(SPILL);
        match only {
            GlassSide::Left => body.min.x = self.rect.min.x,
            GlassSide::Right => body.max.x = self.rect.max.x,
        }
        body
    }
}

/// The panes of glass `panes` are. One whose parameters are no look is left out: a view may send
/// anything. One that lies in another from side to side is a piece of it, with its corners, so
/// that one is cut to what is left beside it: nothing, where a later one fills it. Of one that is but
/// the edge of a page (`GlassLook::only`), only that is left.
pub fn panes(panes: impl Iterator<Item = EffectPane>) -> Vec<GlassPane> {
    let seen = panes.filter(|pane| pane.rect.is_positive());
    let whole = seen.filter_map(|pane| {
        let look = GlassLook::of(&pane.params)?;
        let mut rect = pane.rect;
        match look.only {
            Some(GlassSide::Left) => rect.max.x = rect.max.x.min(rect.min.x + ONLY),
            Some(GlassSide::Right) => rect.min.x = rect.min.x.max(rect.max.x - ONLY),
            None => {}
        }
        Some(GlassPane {
            rect,
            radii: pane.radii,
            look,
        })
    });
    let whole: Vec<GlassPane> = whole.collect();
    let glass = whole.iter().enumerate().filter(|(_, pane)| !pane.look.cut);
    let glass = glass.map(|(at, _)| at);
    glass.flat_map(|at| cut(&whole, at)).collect()
}

/// How far apart the pieces of a pane are, in points.
const CUT: f32 = 0.5;
/// How far a piece may fall short of a side it is meant to reach.
const SHORT: f32 = 0.1;

/// Whether pane `piece` of `all`, bottom first, is a piece of pane `whole`: in it, and from one side
/// of it to the other. Of two as large as each other it is the later.
fn is_piece(all: &[GlassPane], piece: usize, whole: usize) -> bool {
    let (part, of) = (&all[piece], &all[whole]);
    let across = part.rect.height() >= of.rect.height() - SHORT;
    let down = part.rect.width() >= of.rect.width() - SHORT;
    let inside = of.rect.expand(SHORT).contains_rect(part.rect);
    let spans = match across && down {
        true => piece > whole,
        false => across || down,
    };
    of.look.plate.is_none() && inside && spans
}

/// What the others of `all` leave of pane `at`.
fn cut(all: &[GlassPane], at: usize) -> Vec<GlassPane> {
    let pane = &all[at];
    let pieces = (0..all.len()).filter(|piece| is_piece(all, *piece, at));
    let holes: Vec<Rect> = pieces
        .map(|piece| &all[piece])
        .map(|piece| match piece.look.cut {
            true => {
                let half = piece.rect.size() / 2.0;
                let thin = |half: f32| (CUT / 2.0 - half).min(0.0);
                let across = half.x < half.y;
                piece.rect.expand2(match across {
                    true => vec2(thin(half.x), CUT),
                    false => vec2(CUT, thin(half.y)),
                })
            }
            // Past the sides it reaches, which may be a rounding error away.
            false => piece.rect.expand(CUT),
        })
        .collect();
    let whole = (0..all.len()).find(|whole| is_piece(all, at, *whole));
    let outline = whole.map_or(pane, |whole| &all[whole]);
    let round = [outline.fitted(), pane.fitted()].concat();
    let round = round.into_iter().fold(0.0, f32::max);
    let left = pane.rect.subtract(&holes).into_iter();
    left.map(|rect| {
        let (own, of) = (pane.corners_at(rect), outline.corners_at(rect));
        let (rect, cut) = outline.within_curves(rect);
        GlassPane {
            rect,
            // No larger than there is room for, to leave some for those of a cut beside them.
            radii: std::array::from_fn(|at| own[at].max(of[at]).min(round).max(cut[at])),
            look: pane.look,
        }
    })
    .filter(|pane| pane.rect.is_positive())
    .collect()
}

impl GlassPane {
    /// The rounding its corners have on it.
    fn fitted(&self) -> [f32; 4] {
        fitted([self.rect.width(), self.rect.height()], self.radii)
    }

    /// `rect`, a part of it from one side to the other, without what the curve of its round ends
    /// leaves out where `rect` is cut off within them, and the rounding that takes of the corners
    /// there: near enough, as a rounded rectangle is no part of a circle.
    fn within_curves(&self, rect: Rect) -> (Rect, [f32; 4]) {
        let whole = self.rect;
        let near = |left: f32, right: f32| (left - right).abs() <= SHORT;
        let spans = |low: [f32; 2], high: [f32; 2]| near(low[0], low[1]) && near(high[0], high[1]);
        let across = spans([rect.min.y, whole.min.y], [rect.max.y, whole.max.y]);
        let down = spans([rect.min.x, whole.min.x], [rect.max.x, whole.max.x]);
        if across == down {
            return (rect, [0.0; 4]);
        }
        // How far in from its side the outline is as far from a round end's tip as `at`.
        let inset = |at: f32, radius: f32| match at < radius {
            true => radius - (radius * radius - (radius - at).powi(2)).max(0.0).sqrt(),
            false => 0.0,
        };
        // Along the pane, which `rect` is a stretch of: from its top left clockwise.
        let (from, to, length) = match across {
            true => (
                rect.min.x - whole.min.x,
                rect.max.x - whole.min.x,
                whole.width(),
            ),
            false => (
                rect.min.y - whole.min.y,
                rect.max.y - whole.min.y,
                whole.height(),
            ),
        };
        let [top_left, top_right, bottom_right, bottom_left] = self.fitted();
        // The two of its sides that go along it, each by the rounding at its start and at its end.
        let sides = match across {
            true => [(top_left, top_right), (bottom_left, bottom_right)],
            false => [(top_left, bottom_left), (top_right, bottom_right)],
        };
        let sides = sides.map(|(start, end)| {
            let at = |at: f32| inset(at, start).max(inset(length - at, end));
            let all = match to > start && from < length - end {
                true => 0.0,
                // In a curve as a whole, it is as high as that is in its middle.
                false => at((from + to) / 2.0),
            };
            // The curve goes on for longer than it is deep, which a corner can only be in between.
            let left = |at: f32| (start - at).max(at - length + end).max(0.0);
            let cut = |edge: f32| ((at(edge) + left(edge)) / 2.0 - all).max(0.0);
            // The pane's own ends are round already.
            let first = if from > SHORT { cut(from) } else { 0.0 };
            let last = if to < length - SHORT { cut(to) } else { 0.0 };
            (all, first, last)
        });
        let [(near_side, a, b), (far_side, d, c)] = sides;
        let mut rect = rect;
        match across {
            true => {
                rect.min.y += near_side;
                rect.max.y -= far_side;
                (rect, [a, b, c, d])
            }
            false => {
                rect.min.x += near_side;
                rect.max.x -= far_side;
                (rect, [a, d, c, b])
            }
        }
    }

    /// The rounding `rect`, a part of it, has of its corners.
    fn corners_at(&self, rect: Rect) -> [f32; 4] {
        let near = |left: f32, right: f32| (left - right).abs() <= SHORT;
        let [left, top, right, bottom] = [
            near(rect.min.x, self.rect.min.x),
            near(rect.min.y, self.rect.min.y),
            near(rect.max.x, self.rect.max.x),
            near(rect.max.y, self.rect.max.y),
        ];
        let at = [left && top, right && top, right && bottom, left && bottom];
        std::array::from_fn(|corner| if at[corner] { self.radii[corner] } else { 0.0 })
    }
}

/// Whether `device` can draw glass, and how well.
pub fn drawn_on(device: &wgpu::Device) -> HostEffects {
    let limits = device.limits();
    let software = device.adapter_info().device_type == wgpu::DeviceType::Cpu;
    // The slabs and their panes, which a pixel looks through.
    match limits.max_storage_buffers_per_shader_stage >= 2 {
        true if software => HostEffects::Slow,
        true => HostEffects::Drawn,
        false => HostEffects::None,
    }
}

/// Where glass is looked at from: before the middle of a window of this size, in points, which is
/// drawn at this many pixels a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub size: Vec2,
    pub pixels_per_point: f32,
}

impl Eye {
    /// Where a pane whose face fills `rect` shows, its sides too. Its back is as large as its face and
    /// further away, so it shows drawn in towards the middle, and between the two the eye sees the
    /// sides that face the middle, more of them the further from there the pane is.
    pub fn sees(&self, rect: Rect) -> Rect {
        let middle = self.size / 2.0;
        let back = 1.0 / (1.0 + THICKNESS / FOCAL / self.size.y.max(1.0));
        let away = |at: Pos2| {
            pos2(
                middle.x + (at.x - middle.x) * back,
                middle.y + (at.y - middle.y) * back,
            )
        };
        rect.union(Rect::from_min_max(away(rect.min), away(rect.max)))
    }
}

/// Panes of glass at one height.
#[derive(Clone, Debug, PartialEq)]
pub struct GlassSlab {
    pub panes: Vec<GlassPane>,
    /// What it hangs over (`hang`).
    pub hang: GlassHang,
    /// What shows of it, its sides too.
    pub clip: Rect,
    pub opacity: f32,
}

/// `rect`, in points, in whole pixels: those it touches.
pub fn pixels(rect: Rect, pixels_per_point: f32) -> Rect {
    let rect = rect.scaled(pixels_per_point);
    // One a rounding error past a pixel's edge does not touch the next.
    let (low, high) = (|at: f32| (at + 0.01).floor(), |at: f32| (at - 0.01).ceil());
    Rect::from_min_max(
        pos2(low(rect.min.x), low(rect.min.y)),
        pos2(high(rect.max.x), high(rect.max.y)),
    )
}

/// `rects` cut so that none lies over another.
pub fn disjoint(rects: &[Rect]) -> Vec<Rect> {
    let apart = |at: usize| rects[at].subtract(&rects[..at]);
    (0..rects.len()).flat_map(apart).collect()
}

impl GlassSlab {
    /// All its panes are in, which is how glass over it meets it: as one plane.
    pub fn bounds(&self) -> Rect {
        let panes = self.panes.iter().map(|pane| pane.rect);
        let whole = panes.reduce(|whole, pane| whole.union(pane));
        whole.unwrap_or(Rect::ZERO)
    }

    /// Whether it is but the edge of a page (`GlassLook::only`), which is no height of its own: what
    /// lies over it hangs over the page.
    fn is_edge(&self) -> bool {
        let first = self.panes.first();
        first.is_some_and(|pane| pane.look.only.is_some())
    }

    /// The insides of its plates, which show nothing but the plate, each with its pane.
    fn insides(&self, pixels_per_point: f32) -> Vec<(usize, Rect)> {
        let clip = pixels(self.clip, pixels_per_point);
        let plates = self.panes.iter().enumerate();
        plates
            .filter(|(_, pane)| pane.look.plate.is_some())
            .flat_map(|(at, pane)| {
                // Clear of its rounded corners, across and down.
                let corner = pane.radii.into_iter().fold(RIM, f32::max);
                [vec2(corner, RIM), vec2(RIM, corner)].map(|rim| (at, pane.rect.expand2(-rim)))
            })
            .map(|(at, inside)| {
                let inside = inside.scaled(pixels_per_point);
                let whole = Rect::from_min_max(
                    pos2(inside.min.x.ceil(), inside.min.y.ceil()),
                    pos2(inside.max.x.floor(), inside.max.y.floor()),
                );
                (at, whole.intersect(clip))
            })
            .filter(|(_, inside)| inside.is_positive())
            .collect()
    }

    /// Where what is behind it shows through it to `eye`, in whole pixels, no part over another: all
    /// of its panes and their sides but the insides of its plates.
    pub fn sees(&self, eye: Eye) -> Vec<Rect> {
        let insides = self.insides(eye.pixels_per_point).into_iter();
        self.around(insides.map(|(_, inside)| inside).collect(), eye)
    }

    /// Whether `eye` sees any of it in its window: not a pixel of one that has yet to come in.
    pub fn shows(&self, eye: Eye) -> bool {
        let window = pixels(
            Rect::from_min_size(Pos2::ZERO, eye.size),
            eye.pixels_per_point,
        );
        let parts = self.around(Vec::new(), eye);
        let mut parts = parts.iter().map(|part| part.intersect(window));
        parts.any(|seen| seen.is_positive())
    }

    /// Its panes and their sides but for `insides`.
    fn around(&self, insides: Vec<Rect>, eye: Eye) -> Vec<Rect> {
        let pixels_per_point = eye.pixels_per_point;
        let panes = self
            .panes
            .iter()
            .map(|pane| pixels(pane.seen(eye), pixels_per_point));
        let panes: Vec<Rect> = panes.filter(Rect::is_positive).collect();
        let whole = panes
            .iter()
            .fold(Rect::NOTHING, |whole, pane| whole.union(*pane));
        let whole = whole.intersect(pixels(self.clip, pixels_per_point));
        let mut without = whole.subtract(&panes);
        without.extend(insides);
        whole.subtract(&without)
    }
}

/// How far away the face of each of `slabs` is, bottom first: as far as it hangs, or right on the
/// one under it, apart by a hair so that no two faces meet.
fn faces(slabs: &[GlassSlab], height: f32) -> impl Iterator<Item = f32> {
    let mut under = f32::INFINITY;
    slabs.iter().map(move |slab| {
        let on = (under - 0.0015) / (1.0 + THICKNESS / FOCAL / height);
        let face = on.min(furthest(slab.hang, height));
        if !slab.is_edge() {
            under = face;
        }
        face
    })
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    size: [f32; 4],
    reach: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Slab {
    rect: [f32; 4],
    depth: [f32; 4],
    soft: [f32; 4],
    scatter: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Piece {
    rect: [f32; 4],
    corners: [f32; 4],
    shape: [f32; 4],
    glow: [f32; 4],
    edge: [f32; 4],
    absorption: [f32; 4],
    passes: [f32; 4],
    outline: [f32; 4],
    around: [f32; 4],
    plate: [f32; 4],
}

/// The pipelines that draw glass, on one device.
pub struct Glass {
    device: wgpu::Device,
    scene: wgpu::BindGroupLayout,
    behind: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    plate: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    shrink: wgpu::RenderPipeline,
    soften: wgpu::RenderPipeline,
    clear: wgpu::RenderPipeline,
}

/// Where a frame is drawn as far as glass is drawn over it, and the copy of that which glass reads.
/// Between frames it holds only what was kept (`Glass::keep`): whatever else is shown of it is drawn
/// first.
pub struct Picture {
    device: wgpu::Device,
    size: (u32, u32),
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    behind: wgpu::Texture,
    /// All of the copy, and each of its levels to draw into and to read.
    reads: wgpu::BindGroup,
    levels: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    /// That as the frost of the slab being drawn shows it, to draw into and to read.
    soft: (wgpu::TextureView, wgpu::BindGroup),
}

/// The slabs of one frame, where they are in a picture.
pub struct Laid {
    device: wgpu::Device,
    scene: wgpu::BindGroup,
    /// The picture's pixels, of which it may have more.
    size: (u32, u32),
    /// How many halvings of the picture its glass reads.
    levels: usize,
    slabs: Vec<Parts>,
}

/// How a slab is drawn, in the picture's pixels.
struct Parts {
    opacity: f64,
    /// How far around a pixel its frost reads `Picture::soft`, if it does.
    softened: Option<f32>,
    /// Where its glass is drawn, each with what draws it there.
    sees: Vec<Rect>,
    first: u32,
    /// The insides of plates, which are but filled, each with its piece.
    insides: Vec<(u32, Rect)>,
}

impl Laid {
    /// Where what is behind slab `slab` shows through it (`GlassSlab::sees`).
    pub fn sees(&self, slab: usize) -> &[Rect] {
        &self.slabs[slab].sees
    }
}

/// Has `pass` draw in `rect` alone, unless that holds no pixel of `size`.
fn within(pass: &mut wgpu::RenderPass<'_>, rect: Rect, size: (u32, u32)) -> bool {
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(size.0 as f32, size.1 as f32));
    let rect = pixels(rect.intersect(whole), 1.0);
    if !rect.is_positive() {
        return false;
    }
    let [left, top, width, height] =
        [rect.min.x, rect.min.y, rect.width(), rect.height()].map(|side| side as u32);
    pass.set_scissor_rect(left, top, width, height);
    true
}

/// A pass that draws over what `view` holds.
fn onto(view: &wgpu::TextureView) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Load,
            store: wgpu::StoreOp::Store,
        },
    }
}

impl Picture {
    /// Its pixels, which may be more than those of the frames drawn into it.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// How many bytes its textures take: itself, its copy and the halvings of that, and what
    /// frost shows of it.
    pub fn bytes(&self) -> u64 {
        let pixels = u64::from(self.size.0) * u64::from(self.size.1);
        let halved: u64 = (0..LEVELS).map(|level| pixels >> (2 * level)).sum();
        4 * (pixels + halved + pixels / u64::from(SOFT * SOFT))
    }

    /// Whether a frame of `size` pixels fits in it.
    pub fn holds(&self, size: (u32, u32)) -> bool {
        self.size.0 >= size.0 && self.size.1 >= size.1
    }

    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// A pass that draws over what it holds.
    pub fn pass<'a>(&self, encoder: &'a mut wgpu::CommandEncoder) -> wgpu::RenderPass<'a> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("a picture with glass"),
            color_attachments: &[Some(onto(&self.view))],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }
}

impl Glass {
    pub fn new(device: &wgpu::Device, cache: Option<&wgpu::PipelineCache>) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("glass.wgsl"));
        let stages = wgpu::ShaderStages::FRAGMENT;
        let buffer = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: stages,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let storage = wgpu::BufferBindingType::Storage { read_only: true };
        let scene = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glass"),
            entries: &[
                buffer(0, wgpu::BufferBindingType::Uniform),
                buffer(1, storage),
                buffer(2, storage),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: stages,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let behind = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("behind glass"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("glass"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let bound = layout(&[Some(&scene), Some(&behind)]);
        let glass = layout(&[Some(&scene), Some(&behind), Some(&behind)]);
        // What is laid at an opacity keeps the rest of what it is laid on.
        let laid = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::OneMinusConstant,
            operation: wgpu::BlendOperation::Add,
        };
        let over = wgpu::BlendState {
            color: laid,
            alpha: laid,
        };
        let pipeline = |layout, fragment, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("cover"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache,
            })
        };
        Self {
            plate: pipeline(&bound, "plateFragment", Some(over)),
            glass: pipeline(&glass, "glassFragment", Some(over)),
            shrink: pipeline(&bound, "shrinkFragment", None),
            soften: pipeline(&bound, "softFragment", None),
            clear: pipeline(&layout(&[]), "clearFragment", None),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("behind glass"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            scene,
            behind,
            device: device.clone(),
        }
    }

    /// Whether `picture` is of its device.
    pub fn made(&self, picture: &Picture) -> bool {
        self.device == picture.device
    }

    /// Whether `laid` is of its device.
    pub fn laid(&self, laid: &Laid) -> bool {
        self.device == laid.device
    }

    /// The pixels of a picture for frames of `size`.
    pub fn rounded(&self, size: (u32, u32)) -> (u32, u32) {
        let most = self.device.limits().max_texture_dimension_2d;
        let side = |side: u32| side.max(1).next_multiple_of(STEP).min(most);
        (side(size.0), side(size.1))
    }

    /// A picture for frames of `size` pixels, and some larger, so that a window being resized takes
    /// a new one only now and then.
    pub fn picture(&self, size: (u32, u32)) -> Picture {
        let size = self.rounded(size);
        let levels = LEVELS;
        let texture = |label, size: (u32, u32), mip_level_count, usage| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage,
                view_formats: &[],
            })
        };
        let drawn = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let picture = texture(
            "a picture with glass",
            size,
            1,
            drawn | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
        );
        let behind = texture(
            "behind glass",
            size,
            levels,
            drawn | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
        );
        let part = |side: u32| side.div_ceil(SOFT);
        let soft = texture("behind frost", (part(size.0), part(size.1)), 1, drawn);
        let soft = soft.create_view(&wgpu::TextureViewDescriptor::default());
        let reads = |view: &wgpu::TextureView| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("behind glass"),
                layout: &self.behind,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                }],
            })
        };
        Picture {
            soft: (soft.clone(), reads(&soft)),
            device: self.device.clone(),
            size,
            view: picture.create_view(&wgpu::TextureViewDescriptor::default()),
            reads: reads(&behind.create_view(&wgpu::TextureViewDescriptor::default())),
            levels: (0..levels)
                .map(|level| {
                    let view = behind.create_view(&wgpu::TextureViewDescriptor {
                        base_mip_level: level,
                        mip_level_count: Some(1),
                        ..Default::default()
                    });
                    let reads = reads(&view);
                    (view, reads)
                })
                .collect(),
            texture: picture,
            behind,
        }
    }

    /// Places `slabs`, bottom first, in points, in a picture of `size` pixels at
    /// `pixels_per_point`, as an eye before its middle sees them.
    pub fn lay(&self, slabs: &[GlassSlab], size: (u32, u32), pixels_per_point: f32) -> Laid {
        let (width, height) = (
            size.0 as f32 / pixels_per_point,
            size.1 as f32 / pixels_per_point,
        );
        let eye = Eye {
            size: vec2(width, height),
            pixels_per_point,
        };
        let (mut placed, mut pieces, mut parts) = (Vec::new(), Vec::new(), Vec::new());
        let mut cut: Vec<Slab> = Vec::new();
        for (under, (slab, face)) in slabs.iter().zip(faces(slabs, height)).enumerate() {
            // Its face is as large as shows it on the panes' own places, however far away it is.
            let unit = face / FOCAL / height;
            let half = THICKNESS * unit / 2.0;
            let rect = |rect: Rect| {
                let (middle, side) = (rect.center(), rect.size());
                [
                    (middle.x - width / 2.0) * unit,
                    (height / 2.0 - middle.y) * unit,
                    side.x * unit / 2.0,
                    side.y * unit / 2.0,
                ]
            };
            let first = pieces.len();
            let mut frost = 0.0_f32;
            let panes = || slab.panes.iter();
            for pane in panes() {
                let look = &pane.look;
                let body = pane.body();
                let least = body.width().min(body.height()).max(0.0) / 2.0;
                // From the top left clockwise to by rows.
                let size = [pane.rect.width(), pane.rect.height()];
                let [top_left, top_right, bottom_right, bottom_left] = fitted(size, pane.radii)
                    .map(|radius| radius.max(PIECE_RADIUS.min(least)) * unit);
                let frosted = look.frost.min(SCATTER * unit);
                frost = frost.max(frosted);
                let [red, green, blue] = look.glow;
                let linear = |channel: u8| (f32::from(channel) / 255.0).powf(2.2);
                let plate = look.plate.unwrap_or_default().map(linear);
                pieces.push(Piece {
                    rect: rect(body),
                    corners: [top_left, top_right, bottom_left, bottom_right],
                    shape: [
                        BEVEL.min(least / 2.0) * unit,
                        unit / pixels_per_point,
                        f32::from(u8::from(look.plate.is_some())),
                        f32::from(u8::from(look.reflects)),
                    ],
                    glow: [red, green, blue, frosted],
                    edge: [
                        look.edge[0],
                        look.edge[1],
                        look.edge[2],
                        match look.stain {
                            GlassStain::None => 0.0,
                            GlassStain::AtMost(light) => light,
                            GlassStain::AtLeast(light) => -light,
                        },
                    ],
                    absorption: [
                        look.absorption[0],
                        look.absorption[1],
                        look.absorption[2],
                        look.edge_strength,
                    ],
                    passes: [look.passes[0], look.passes[1], look.passes[2], 0.0],
                    outline: [look.outline[0], look.outline[1], look.outline[2], 0.0],
                    around: [look.around[0], look.around[1], look.around[2], 0.0],
                    plate: [plate[0], plate[1], plate[2], face],
                });
            }
            let count = pieces.len() - first;
            // As `beyondFrost` has it on the floor, straight under the eye. On a slab closer by it is
            // less by a tenth, which no one sees.
            let [wide, wider] = scatter(slab.hang);
            let floor = frost * (wide + wider * (FLOOR - face));
            let scattered = floor / FLOOR * FOCAL * size.1 as f32;
            let aside = ASIDE * pixels_per_point;
            let softened = (scattered >= SOFTENED).then_some(aside);
            let [frost, scattered, aside] = match softened {
                Some(aside) => [frost, scattered, aside],
                None => [0.0; 3],
            };
            let whole = Slab {
                rect: rect(slab.bounds()),
                depth: [face + half, half, first as f32, count as f32],
                soft: [frost, scattered, aside, under as f32],
                scatter: [wide, wider, f32::from(u8::from(slab.is_edge())), 0.0],
            };
            placed.push(whole);
            let insides = slab.insides(pixels_per_point);
            let held = insides.iter().map(|(_, inside)| *inside).collect();
            let sees = slab.around(held, eye);
            let drawn = (slabs.len() + cut.len()) as u32;
            for part in &sees {
                // Light goes on no further than this, and a ray of a pixel starts within it.
                let near = part.scaled(pixels_per_point.recip()).expand(SPILL + 2.0);
                let start = pieces.len();
                for (at, pane) in slab.panes.iter().enumerate() {
                    if pane.seen(eye).intersects(near) {
                        pieces.push(pieces[first + at]);
                    }
                }
                let [middle, half, ..] = whole.depth;
                let near = (pieces.len() - start) as f32;
                cut.push(Slab {
                    depth: [middle, half, start as f32, near],
                    ..whole
                });
            }
            parts.push(Parts {
                opacity: f64::from(slab.opacity),
                softened,
                sees,
                first: drawn,
                insides: insides
                    .into_iter()
                    .map(|(pane, inside)| ((first + pane) as u32, inside))
                    .collect(),
            });
        }
        // A pixel at a level of the copy is made of those of the picture up to two and a half times
        // its own size away from where it is read: that and how far away it is read make the reach.
        let reach = REACH * pixels_per_point;
        let blurriest = (reach * 0.24)
            .log2()
            .floor()
            .clamp(0.0, LEVELS as f32 - 1.0);
        let globals = Globals {
            size: [width, height, size.0 as f32, size.1 as f32],
            reach: [
                reach - 2.5 * blurriest.exp2(),
                blurriest,
                SPILL * pixels_per_point,
                0.0,
            ],
        };
        placed.append(&mut cut);
        // A binding holds something, even where nothing is laid.
        if placed.is_empty() {
            placed.push(Slab::zeroed());
        }
        if pieces.is_empty() {
            pieces.push(Piece::zeroed());
        }
        let buffer = |contents: &[u8], usage| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("glass"),
                    contents,
                    usage,
                })
        };
        let buffers = [
            buffer(bytemuck::bytes_of(&globals), wgpu::BufferUsages::UNIFORM),
            buffer(bytemuck::cast_slice(&placed), wgpu::BufferUsages::STORAGE),
            buffer(bytemuck::cast_slice(&pieces), wgpu::BufferUsages::STORAGE),
        ];
        let mut entries: Vec<wgpu::BindGroupEntry<'_>> = buffers
            .iter()
            .zip(0..)
            .map(|(buffer, binding)| wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            })
            .collect();
        entries.push(wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::Sampler(&self.sampler),
        });
        Laid {
            device: self.device.clone(),
            scene: self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("glass"),
                layout: &self.scene,
                entries: &entries,
            }),
            size,
            levels: blurriest as usize,
            slabs: parts,
        }
    }

    /// Clears `picture` within `areas`, in its pixels, to be drawn anew.
    pub fn clear(&self, encoder: &mut wgpu::CommandEncoder, picture: &Picture, areas: &[Rect]) {
        if areas.is_empty() {
            return;
        }
        let mut pass = picture.pass(encoder);
        pass.set_pipeline(&self.clear);
        for area in areas {
            if within(&mut pass, *area, picture.size) {
                pass.draw(0..3, 0..1);
            }
        }
    }

    /// Has what is drawn so far within `areas`, in whole pixels, be what is behind the slab drawn
    /// next. It stays that until something else is kept there, so a later frame may draw another slab
    /// over it, or have it `put_back`.
    pub fn keep(&self, encoder: &mut wgpu::CommandEncoder, picture: &Picture, areas: &[Rect]) {
        copy(encoder, &picture.texture, &picture.behind, areas);
    }

    /// Has `picture` show within `areas` what was kept there last.
    pub fn put_back(&self, encoder: &mut wgpu::CommandEncoder, picture: &Picture, areas: &[Rect]) {
        copy(encoder, &picture.behind, &picture.texture, areas);
    }

    /// Draws slab `slab` of `laid` over what `picture` holds, within `damage`, in whole pixels of
    /// it, no part over another. What lies under the slab is drawn there and kept in `seen`, which is
    /// as far around what is behind it shows through it there. Where none of it shows within
    /// `damage`, nothing is encoded.
    pub fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        picture: &Picture,
        laid: &Laid,
        slab: usize,
        damage: &[Rect],
        seen: &[Rect],
    ) {
        let parts = &laid.slabs[slab];
        let insides = parts.insides.iter().map(|(_, inside)| inside);
        let mut shown = parts.sees.iter().chain(insides);
        if !shown.any(|part| {
            damage
                .iter()
                .any(|area| part.intersect(*area).is_positive())
        }) {
            return;
        }
        self.halve(encoder, picture, laid, seen);
        if let Some(aside) = parts.softened {
            self.soften(encoder, picture, laid, slab, damage, aside);
        }
        let mut pass = picture.pass(encoder);
        let opacity = parts.opacity;
        pass.set_blend_constant(wgpu::Color {
            r: opacity,
            g: opacity,
            b: opacity,
            a: opacity,
        });
        pass.set_bind_group(0, &laid.scene, &[]);
        pass.set_bind_group(1, &picture.reads, &[]);
        pass.set_bind_group(2, &picture.soft.1, &[]);
        let mut fill = |pipeline, rect: &Rect, which: u32| {
            for area in damage {
                if within(&mut pass, rect.intersect(*area), laid.size) {
                    pass.set_pipeline(pipeline);
                    pass.draw(0..3, which..which + 1);
                }
            }
        };
        for (at, (piece, inside)) in parts.insides.iter().enumerate() {
            // Those of one plate lie over another, and so may two plates.
            let before = parts.insides[..at].iter().map(|(_, inside)| *inside);
            for part in inside.subtract(&before.collect::<Vec<_>>()) {
                fill(&self.plate, &part, *piece);
            }
        }
        for (part, which) in parts.sees.iter().zip(parts.first..) {
            fill(&self.glass, part, which);
        }
    }

    /// Draws what the frost of slab `slab` shows of what is behind it, `aside` around where that is
    /// within `damage`.
    fn soften(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        picture: &Picture,
        laid: &Laid,
        slab: usize,
        damage: &[Rect],
        aside: f32,
    ) {
        let sees = laid.slabs[slab].sees.iter();
        let drawn = sees.flat_map(|part| damage.iter().map(|area| part.intersect(*area)));
        let areas = drawn.filter(Rect::is_positive).map(|area| {
            let area = area.expand(aside).scaled(1.0 / SOFT as f32);
            pixels(area, 1.0)
        });
        let areas: Vec<Rect> = areas.collect();
        if areas.is_empty() {
            return;
        }
        let part = |side: u32| side.div_ceil(SOFT);
        let size = (part(laid.size.0), part(laid.size.1));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("behind frost"),
            color_attachments: &[Some(onto(&picture.soft.0))],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.soften);
        pass.set_bind_group(0, &laid.scene, &[]);
        pass.set_bind_group(1, &picture.reads, &[]);
        for area in disjoint(&areas) {
            if within(&mut pass, area, size) {
                pass.draw(0..3, slab as u32..slab as u32 + 1);
            }
        }
    }

    /// Halves what is kept of `areas` over and over.
    fn halve(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        picture: &Picture,
        laid: &Laid,
        areas: &[Rect],
    ) {
        if areas.is_empty() {
            return;
        }
        for (level, pair) in picture.levels.windows(2).take(laid.levels).enumerate() {
            let [(_, larger), (view, _)] = pair else {
                continue;
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("behind glass"),
                color_attachments: &[Some(onto(view))],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.shrink);
            pass.set_bind_group(0, &laid.scene, &[]);
            pass.set_bind_group(1, larger, &[]);
            let halved = 2_u32 << level;
            let size = (picture.size.0 / halved, picture.size.1 / halved);
            for area in areas {
                if within(&mut pass, area.scaled(1.0 / halved as f32), size) {
                    pass.draw(0..3, level as u32..level as u32 + 1);
                }
            }
        }
    }
}

/// Copies `areas`, in whole pixels, of one texture to where they are in another.
fn copy(
    encoder: &mut wgpu::CommandEncoder,
    from: &wgpu::Texture,
    to: &wgpu::Texture,
    areas: &[Rect],
) {
    for area in areas {
        let part = |texture| wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: area.min.x as u32,
                y: area.min.y as u32,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        };
        encoder.copy_texture_to_texture(
            part(from),
            part(to),
            wgpu::Extent3d {
                width: area.width() as u32,
                height: area.height() as u32,
                depth_or_array_layers: 1,
            },
        );
    }
}

/// Each corner's radius (top left, top right, bottom right, bottom left) as a rect that is `size`
/// large has it: all smaller by as much as the two along any side need to fit on it, as in CSS. So
/// a corner beside a square one may be as large as the side.
fn fitted(size: [f32; 2], radii: [f32; 4]) -> [f32; 4] {
    let radii = radii.map(|radius| radius.max(0.0));
    let [width, height] = size.map(|length| length.max(0.0));
    let least = [width, height, width, height]
        .into_iter()
        .enumerate()
        .map(|(side, length)| (length, radii[side] + radii[(side + 1) % 4]))
        .filter(|(length, both)| both > length)
        .map(|(length, both)| length / both)
        .fold(1.0, f32::min);
    radii.map(|radius| radius * least)
}

#[cfg(test)]
mod tests;
