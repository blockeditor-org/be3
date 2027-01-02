use be_lib_stable_hash::HashMap;
use std::rc::{Rc, Weak};

use beui_core::display::{Display, Group, Layer, Part, bounds_of};
use beui_core::draw::{Quad, Turn, push_quads};
use beui_core::drawing::Drawing;
use beui_core::fade::Fade;
use beui_core::filter::Filter;
use beui_core::frame_output::{Moved, WindowOutput};
use beui_core::painter::{Shape, placed_shape};
use beui_core::pictured::Pictured;
use beui_core::pixels::{Shift, overlap, pixels, shift_on, translated};
use beui_core::round::Round;
use beui_draw::{Draw, DrawAt};
use beui_text_layout::{GlyphId, GlyphImage};
use beui_types::Color32;
use beui_types::geometry::Region;
use beui_types::{ImageId, PathStyle};
use beui_types::{Pos2, Rect, Vec2};
use beui_vello::vello_common::kurbo::Affine;

mod behind;
pub mod filter;
mod group;
pub mod mips;
pub mod present;
mod punches;
mod resources;
mod scene;

pub use behind::Behind;
pub use resources::{Resources, panic_on_errors, watch_loss};
use scene::{Item, Laid, Painted};

#[cfg(all(target_arch = "wasm32", feature = "web"))]
pub mod canvas;
#[cfg(not(target_arch = "wasm32"))]
pub mod offscreen;
#[cfg(not(target_arch = "wasm32"))]
pub mod window;

use beui_core::context::RendererInfo;

static RENDERERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub fn renderer_info(adapter: &wgpu::AdapterInfo, format: wgpu::TextureFormat) -> RendererInfo {
    let mut rows = vec![
        ("Backend", format!("{:?}", adapter.backend)),
        ("Adapter", adapter.name.clone()),
        ("Device type", format!("{:?}", adapter.device_type)),
        ("Driver", or_unknown(&adapter.driver)),
        ("Driver info", or_unknown(&adapter.driver_info)),
        (
            "Vendor / device",
            format!("{:#06x} / {:#06x}", adapter.vendor, adapter.device),
        ),
    ];
    if !adapter.device_pci_bus_id.is_empty() {
        rows.push(("PCI bus", adapter.device_pci_bus_id.clone()));
    }
    rows.push(("Surface format", format!("{format:?}")));
    RendererInfo { rows }
}

fn or_unknown(value: &str) -> String {
    if value.is_empty() {
        "unknown".to_owned()
    } else {
        value.to_owned()
    }
}

/// How wide an atlas is, and how tall it grows before it is full.
const ATLAS_SIZE: u32 = 2048;
/// How tall an atlas starts: 2 MB, where a full one is 16.
const ATLAS_START: u32 = 256;
const GLYPH_PADDING: u32 = 1;

/// The formats a texture beui draws on must also be viewed as: Vello writes sRGB-encoded values
/// itself, so it draws into the non-sRGB view of an sRGB texture. Give these as the texture's
/// (or surface configuration's) `view_formats`.
pub fn view_formats(format: wgpu::TextureFormat) -> &'static [wgpu::TextureFormat] {
    match format {
        wgpu::TextureFormat::Rgba8UnormSrgb => &[wgpu::TextureFormat::Rgba8Unorm],
        wgpu::TextureFormat::Bgra8UnormSrgb => &[wgpu::TextureFormat::Bgra8Unorm],
        _ => &[],
    }
}

/// The view of `view`'s texture that Vello draws into: the texture's non-sRGB format, which
/// its `view_formats` must list (`view_formats`). A target is always the first level and layer
/// of its texture (a Space panel's mips are drawn from it afterwards).
pub(crate) fn drawn_view(view: &wgpu::TextureView) -> wgpu::TextureView {
    let texture = view.texture();
    let format = texture.format();
    match format.is_srgb() {
        false => view.clone(),
        true => texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("beui drawn view"),
            format: Some(format.remove_srgb_suffix()),
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_mip_level: 0,
            mip_level_count: Some(1),
            base_array_layer: 0,
            array_layer_count: Some(1),
            ..Default::default()
        }),
    }
}

/// Each target's view Vello draws into, made once a frame.
#[derive(Default)]
struct Views(Vec<(wgpu::TextureView, wgpu::TextureView)>);

impl Views {
    fn of(&mut self, view: &wgpu::TextureView) -> wgpu::TextureView {
        if let Some((_, drawn)) = self.0.iter().find(|(held, _)| held == view) {
            return drawn.clone();
        }
        let drawn = drawn_view(view);
        self.0.push((view.clone(), drawn.clone()));
        drawn
    }
}

/// Glyphs uploaded as Vello samples them: premultiplied RGBA8, a coverage glyph white with its
/// coverage in every channel.
pub(crate) struct Atlas {
    label: &'static str,
    texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    entries: HashMap<GlyphId, [u32; 4]>,
    row_y: u32,
    row_height: u32,
    cursor_x: u32,
    pub(crate) full: bool,
}

impl Atlas {
    pub(crate) fn new(device: &wgpu::Device, label: &'static str) -> Self {
        let texture = Self::texture(device, label, ATLAS_START);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            label,
            texture,
            view,
            entries: HashMap::default(),
            row_y: 0,
            row_height: 0,
            cursor_x: 0,
            full: false,
        }
    }

    fn texture(device: &wgpu::Device, label: &str, height: u32) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    /// Makes it tall enough for `bottom` rows, twice as tall at a time. Its glyphs stay where they
    /// lie, copied, and a renderer prepared before draws with the texture it was prepared against.
    fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bottom: u32) {
        let held = self.texture.size();
        let height = bottom.next_power_of_two().min(ATLAS_SIZE);
        let texture = Self::texture(device, self.label, height);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_texture(
            self.texture.as_image_copy(),
            texture.as_image_copy(),
            held,
        );
        queue.submit([encoder.finish()]);
        self.view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.texture = texture;
    }

    /// Where the glyph lies, in texels (left, top, width, height), uploading it if it is new.
    pub(crate) fn insert(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: GlyphId,
        image: &GlyphImage,
    ) -> Option<[u32; 4]> {
        if let Some(region) = self.entries.get(&id) {
            return Some(*region);
        }
        let texel = match image.color {
            true => 4,
            false => 1,
        };
        let texels = image.width as usize * image.height as usize;
        if image.pixels.len() < texels * texel {
            return None;
        }
        let width = image.width + GLYPH_PADDING;
        let height = image.height + GLYPH_PADDING;
        if width > ATLAS_SIZE || height > ATLAS_SIZE {
            return None;
        }
        if self.cursor_x + width > ATLAS_SIZE {
            self.row_y += self.row_height;
            self.row_height = 0;
            self.cursor_x = 0;
        }
        if self.row_y + height > ATLAS_SIZE {
            self.full = true;
            return None;
        }
        if self.row_y + height > self.texture.height() {
            self.grow(device, queue, self.row_y + height);
        }

        let x = self.cursor_x;
        let y = self.row_y;
        self.cursor_x += width;
        self.row_height = self.row_height.max(height);

        let pixels = match image.color {
            true => resources::premultiplied(&image.pixels[..texels * 4]),
            false => image.pixels[..texels]
                .iter()
                .flat_map(|coverage| [*coverage; 4])
                .collect(),
        };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width * 4),
                rows_per_image: Some(image.height),
            },
            wgpu::Extent3d {
                width: image.width,
                height: image.height,
                depth_or_array_layers: 1,
            },
        );
        let region = [x, y, image.width, image.height];
        self.entries.insert(id, region);
        Some(region)
    }
}

#[derive(Clone, Copy)]
pub enum Repaint {
    Everything,
    Region { region: Region, background: Color32 },
}

impl Repaint {
    pub fn union(self, other: Self) -> Self {
        match (self, other) {
            (
                Self::Region { region, .. },
                Self::Region {
                    region: added,
                    background,
                },
            ) => Self::Region {
                region: region.union(added),
                background,
            },
            _ => Self::Everything,
        }
    }
}

pub trait Repainting {
    fn repaint(&self, background: Color32) -> Repaint;

    fn repaint_moving(&self, background: Color32) -> (Repaint, Option<Moved>);
}

impl Repainting for WindowOutput {
    fn repaint(&self, background: Color32) -> Repaint {
        let region = self.unmoved();
        match region.is_empty() {
            true => Repaint::Everything,
            false => Repaint::Region { region, background },
        }
    }

    fn repaint_moving(&self, background: Color32) -> (Repaint, Option<Moved>) {
        match (self.moved, self.damage.is_empty()) {
            (None, _) | (Some(_), true) => (self.repaint(background), None),
            (Some(moved), false) => (
                Repaint::Region {
                    region: self.damage,
                    background,
                },
                Some(moved),
            ),
        }
    }
}

/// Where a run of items is placed: its pixels' translation in the document, the bound it is
/// clipped to, the fade over it, what rounds it is clipped to, and how strongly a punch in it
/// erases.
#[derive(Clone)]
pub(crate) struct Space {
    translation: [f32; 2],
    opacity: f32,
    clip: [f32; 4],
    fade: [f32; 4],
    widths: [f32; 4],
    /// Which of the frame's `rounds` they are, and those, from the outermost.
    within: u32,
    rounds: Rc<[Rounding]>,
}

/// A `Round` in the document's pixels.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Rounding {
    rect: [f32; 4],
    radii: [f32; 4],
    turn: Turn,
}

impl Rounding {
    /// Whether it leaves all of `area` as it is.
    fn holds(&self, area: [f32; 4]) -> bool {
        let radius = self.radii.into_iter().fold(0.0, f32::max);
        let clear = |[x, y]: [f32; 2]| {
            let [left, top, right, bottom] = self.rect;
            overlap(area, [left + x, top + y, right - x, bottom - y]) == area
        };
        self.turn == Turn::NONE && (clear([radius, 0.0]) || clear([0.0, radius]))
    }
}

const OPEN: [f32; 4] = [-1.0e9, -1.0e9, 1.0e9, 1.0e9];
const REACH: f32 = 2.0;

pub struct Renderer {
    id: u64,
    resources: Resources,
    format: wgpu::TextureFormat,
    /// Which of the lists the displays keep are its own (`Listed`).
    lists: Rc<()>,
    frames: u64,
    pub encoded: usize,
    steps: Vec<Step>,
    /// The drawings among `steps` that did not prepare yet, which they do as the frame renders.
    unrecorded: Vec<(Drawing, DrawAt)>,
    spaces: Vec<Space>,
    scissors: Option<Vec<[u32; 4]>>,
    origin: Vec2,
    held: be_lib_stable_hash::HashSet<ImageId>,
    using: be_lib_stable_hash::HashSet<ImageId>,
    /// The image levels this frame's items sample.
    levels: Vec<(ImageId, u32)>,
    textures: scene::Textures,
    filters: Vec<filter::Prepared>,
    effects: Vec<filter::Effects>,
    opacities: Vec<f32>,
    /// Whether a translucent group shows anywhere in the frame, damaged or not.
    translucent: bool,
    /// Whether an edge that fades, or a rounded or turned hole, does.
    ragged: bool,
    /// Whether a frame drew a group or filter on a layer, and a translucent one has shown since, which
    /// may be the same.
    layered: bool,
    /// Whether a frame drew a fade or a hole on one, and either has shown since.
    fringed: bool,
    groups: Option<group::Groups>,
    target: (u32, u32),
    bounds: Option<[u32; 4]>,
    whole: bool,
    scratch: Option<wgpu::Texture>,
    vello: Option<Vello>,
    /// The non-sRGB views of the targets drawn this frame (`drawn_view`): in an app each view is
    /// a host call.
    views: Views,
    /// The filter scene the scene being drawn blurs, while it is drawn.
    filtered: Option<wgpu::TextureView>,
}

/// Vello's renderer, made for the format it draws on when it first draws.
struct Vello {
    renderer: Option<(vello_gpu::Renderer, vello_gpu::Resources)>,
    format: wgpu::TextureFormat,
    scene: vello_gpu::Scene,
    /// How many scenes it rendered since the encoder they went into was submitted: Vello's
    /// buffers hold one scene, so a second is rendered only after the first was submitted.
    rendered: usize,
    /// Whether the frame drew a fade or a hole on a layer.
    layers: bool,
}

#[derive(Clone)]
enum Run {
    Items { space: u32, items: Items },
    Drawing(Drawing, DrawAt),
}

/// The items of a run, in order: those of the lists the displays keep stay where they are.
#[derive(Clone, Default)]
struct Items(Vec<Piece>);

#[derive(Clone)]
enum Piece {
    Own(Vec<Item>),
    Listed {
        encoded: Rc<Encoded>,
        start: usize,
        count: usize,
    },
}

impl Piece {
    fn items(&self) -> &[Item] {
        match self {
            Self::Own(items) => items,
            Self::Listed {
                encoded,
                start,
                count,
            } => &encoded.items[*start..*start + *count],
        }
    }
}

impl Items {
    fn of(items: Vec<Item>) -> Self {
        Self(vec![Piece::Own(items)])
    }

    fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }

    fn iter(&self) -> impl DoubleEndedIterator<Item = &Item> {
        self.0.iter().flat_map(Piece::items)
    }

    fn extend(&mut self, items: Self) {
        for piece in items.0 {
            match (self.0.last_mut(), piece) {
                (Some(Piece::Own(held)), Piece::Own(items)) => held.extend(items),
                (_, piece) => self.0.push(piece),
            }
        }
    }
}

struct Emitted {
    background: Vec<Run>,
    filters: usize,
}

enum Step {
    Runs(Vec<Run>),
    Filter {
        index: usize,
        bottom: bool,
        steps: Vec<Step>,
    },
    Group {
        index: usize,
        /// Where the group can paint, in physical pixels of the document.
        bounds: [f32; 4],
        steps: Vec<Step>,
    },
}

impl Step {
    fn depth(steps: &[Self]) -> usize {
        steps
            .iter()
            .map(|step| match step {
                Self::Runs(_) => 0,
                Self::Filter { steps, .. } => Self::depth(steps),
                Self::Group { steps, .. } => 1 + Self::depth(steps),
            })
            .max()
            .unwrap_or(0)
    }

    /// Whether the steps hold what a Vello layer cannot: a drawing, painted in a pass of its
    /// own, or a filter, which reads what is drawn beneath it.
    fn splits(steps: &[Self]) -> bool {
        steps.iter().any(|step| match step {
            Self::Runs(runs) => runs.iter().any(|run| matches!(run, Run::Drawing(..))),
            Self::Filter { .. } => true,
            Self::Group { steps, .. } => Self::splits(steps),
        })
    }
}

fn push_items(steps: &mut Vec<Step>, space: u32, items: Items) {
    if items.is_empty() {
        return;
    }
    if let Some(Step::Runs(runs)) = steps.last_mut() {
        Run::extend(runs, space, items);
        return;
    }
    steps.push(Step::Runs(vec![Run::Items { space, items }]));
}

fn push_run(steps: &mut Vec<Step>, run: Run) {
    match run {
        Run::Items { space, items } => push_items(steps, space, items),
        run => match steps.last_mut() {
            Some(Step::Runs(runs)) => runs.push(run),
            _ => steps.push(Step::Runs(vec![run])),
        },
    }
}

impl Run {
    fn extend(runs: &mut Vec<Self>, space: u32, items: Items) {
        if let Some(Self::Items {
            space: held,
            items: holding,
        }) = runs.last_mut()
            && *held == space
        {
            holding.extend(items);
            return;
        }
        runs.push(Self::Items { space, items });
    }
}

/// Where a display's own shapes are placed: all their items go by.
#[derive(Clone, Copy, PartialEq)]
struct Placed {
    factor: f32,
    offset: Vec2,
    clip: Rect,
}

/// A display's own shapes as one renderer placed them, which the display keeps
/// (`beui_core::display::Kept`), so they go with it.
struct Listed {
    renderer: Weak<()>,
    placed: Placed,
    /// The renderer's last frame that drew them.
    seen: u64,
    encoded: Rc<Encoded>,
}

struct Encoded {
    items: Vec<Item>,
    runs: Vec<ListRun>,
    parts: Vec<(usize, usize)>,
    atlas: u64,
}

enum ListRun {
    Items {
        start: usize,
        count: usize,
    },
    Drawing {
        drawing: Drawing,
        rect: [f32; 4],
        clip: [f32; 4],
    },
}

enum Encoding {
    Item(Item),
    Drawing {
        drawing: Drawing,
        rect: [f32; 4],
        clip: [f32; 4],
    },
}

#[derive(Clone, Copy)]
struct Walk {
    factor: f32,
    space: u32,
    origin: [f32; 2],
    bound: [f32; 4],
    offset: Vec2,
    clip: Rect,
    fade: Fade,
    /// Which of the frame's `rounds` clip it.
    rounds: u32,
}

/// Where a walk keeps the spaces it finds, and the rounds that clip them.
trait Spaces {
    fn space(&mut self, origin: [f32; 2], bound: [f32; 4], fade: Fade, rounds: u32) -> u32;

    /// Those of `around` and, within them, `round`.
    fn rounded(&mut self, around: u32, round: Rounding) -> u32;
}

/// For a walk that asks only where shapes lie.
struct NoSpaces;

impl Spaces for NoSpaces {
    fn space(&mut self, _: [f32; 2], _: [f32; 4], _: Fade, _: u32) -> u32 {
        0
    }

    fn rounded(&mut self, _: u32, _: Rounding) -> u32 {
        0
    }
}

impl Walk {
    fn placed(&self) -> Placed {
        Placed {
            factor: self.factor,
            offset: self.offset,
            clip: self.clip,
        }
    }

    fn reach(&self, display: &Display) -> [f32; 4] {
        self.reach_of(display.bounds)
    }

    fn reach_of(&self, bounds: Rect) -> [f32; 4] {
        let visible = bounds.translate(self.offset).intersect(self.clip);
        let [left, top, right, bottom] = pixels(visible, self.factor, self.origin);
        overlap(
            [left - REACH, top - REACH, right + REACH, bottom + REACH],
            self.bound,
        )
    }

    fn child(&self, at: Vec2) -> Self {
        Self {
            offset: self.offset + at,
            ..*self
        }
    }

    fn rounding(&self, round: Round) -> Rounding {
        let round = round.translate(self.offset);
        let turn = Turn::of(round.rotation, self.factor);
        Rounding {
            rect: pixels(round.rect, self.factor, self.origin),
            radii: round.corners.scaled(self.factor).to_array(),
            turn: match turn == Turn::NONE {
                true => turn,
                false => Turn {
                    pivot: [
                        turn.pivot[0] + self.origin[0],
                        turn.pivot[1] + self.origin[1],
                    ],
                    ..turn
                },
            },
        }
    }

    fn group(&self, group: &Group, spaces: &mut impl Spaces) -> Self {
        match *group {
            Group::Clip(clip) => Self {
                clip: self.clip.intersect(clip.translate(self.offset)),
                ..*self
            },
            Group::Round(round) => {
                let rounds = spaces.rounded(self.rounds, self.rounding(round));
                Self {
                    clip: self.clip.intersect(round.bounds().translate(self.offset)),
                    space: spaces.space(self.origin, self.bound, self.fade, rounds),
                    rounds,
                    ..*self
                }
            }
            Group::Scroll {
                viewport,
                offset,
                scale,
                ..
            } => {
                let clip = self.clip.intersect(viewport.translate(self.offset));
                let at = self.offset + offset;
                let origin = [
                    self.origin[0] + (at.x * self.factor).round(),
                    self.origin[1] + (at.y * self.factor).round(),
                ];
                let bound = overlap(pixels(clip, self.factor, self.origin), self.bound);
                let scale = match scale > 0.0 && scale.is_finite() {
                    true => scale,
                    false => 1.0,
                };
                Self {
                    factor: self.factor * scale,
                    space: spaces.space(origin, bound, self.fade, self.rounds),
                    origin,
                    bound,
                    offset: Vec2::ZERO,
                    clip: Rect::EVERYTHING,
                    fade: self.fade,
                    rounds: self.rounds,
                }
            }
            Group::Mask { fade, .. } => {
                let fade = self.fade.within(
                    fade.translate(self.offset)
                        .scaled(self.factor, Vec2::new(self.origin[0], self.origin[1])),
                );
                Self {
                    space: spaces.space(self.origin, self.bound, fade, self.rounds),
                    fade,
                    ..*self
                }
            }
            Group::Transform { offset, scale } if scale > 0.0 && scale.is_finite() => Self {
                factor: self.factor * scale,
                offset: (self.offset + offset) * scale.recip(),
                clip: self.clip.scaled(scale.recip()),
                ..*self
            },
            Group::Transform { .. } | Group::Filter(_) => *self,
        }
    }
}

/// How many shapes of a see-through group are looked at for one over another: each is held
/// against every other, and a group of more is drawn on a layer.
const SHAPES_APART: usize = 32;

struct Frame<'a> {
    queue: &'a wgpu::Queue,
    damaged: Option<&'a [[f32; 4]]>,
    screen: Vec2,
    pixels_per_point: f32,
    spaces: Vec<Space>,
    slots: HashMap<[u32; 16], u32>,
    /// The rounds its spaces are clipped to, none of them first.
    rounds: Vec<Rc<[Rounding]>>,
    /// Where in `rounds` one is, by those around it and itself.
    rounded: HashMap<(u32, [u32; 12]), u32>,
    drawings: Vec<(Drawing, DrawAt)>,
    opacities: Vec<f32>,
}

impl Spaces for Frame<'_> {
    fn space(&mut self, origin: [f32; 2], bound: [f32; 4], fade: Fade, rounds: u32) -> u32 {
        self.faded_space(origin, bound, fade, rounds, 1.0)
    }

    fn rounded(&mut self, around: u32, round: Rounding) -> u32 {
        let mut key = [0; 12];
        let Turn { pivot, cos, sin } = round.turn;
        let values = [round.rect, round.radii, [pivot[0], pivot[1], cos, sin]];
        for (slot, value) in key.iter_mut().zip(values.as_flattened()) {
            *slot = value.to_bits();
        }
        *self.rounded.entry((around, key)).or_insert_with(|| {
            let around = self.rounds[around as usize].iter().copied();
            let rounds = around.chain([round]).collect();
            self.rounds.push(rounds);
            self.rounds.len() as u32 - 1
        })
    }
}

impl Frame<'_> {
    fn faded_space(
        &mut self,
        origin: [f32; 2],
        bound: [f32; 4],
        fade: Fade,
        rounds: u32,
        opacity: f32,
    ) -> u32 {
        let bound = bound.map(|value| value.clamp(OPEN[0], OPEN[2]));
        let rect = [
            fade.rect.min.x,
            fade.rect.min.y,
            fade.rect.max.x,
            fade.rect.max.y,
        ]
        .map(|value| value.clamp(OPEN[0], OPEN[2]));
        let mut key = [0; 16];
        key[15] = rounds;
        for (slot, value) in key.iter_mut().zip(
            origin
                .iter()
                .chain(&bound)
                .chain(&rect)
                .chain(&fade.widths)
                .chain([&opacity]),
        ) {
            *slot = value.to_bits();
        }
        if let Some(slot) = self.slots.get(&key) {
            return *slot;
        }
        let slot = self.spaces.len() as u32;
        self.spaces.push(Space {
            translation: origin,
            opacity,
            clip: bound,
            fade: rect,
            widths: fade.widths,
            within: rounds,
            rounds: Rc::clone(&self.rounds[rounds as usize]),
        });
        self.slots.insert(key, slot);
        slot
    }

    /// `space`, with what it holds drawn at `opacity` of its strength.
    fn dimmed(&mut self, space: u32, opacity: f32) -> u32 {
        let held = self.spaces[space as usize].clone();
        let fade = Fade::new(
            Rect::from_min_max(
                Pos2::new(held.fade[0], held.fade[1]),
                Pos2::new(held.fade[2], held.fade[3]),
            ),
            held.widths,
        );
        self.faded_space(
            held.translation,
            held.clip,
            fade,
            held.within,
            held.opacity * opacity,
        )
    }

    /// Whether no shape of `steps` reaches a pixel another does, so that each drawn see-through by
    /// itself shows what all of them on a see-through layer would, within a few levels. A text
    /// counts as one shape, though its glyphs may touch.
    fn apart(&self, steps: &[Step]) -> bool {
        let mut shapes: Vec<[f32; 4]> = Vec::new();
        for step in steps {
            let Step::Runs(runs) = step else {
                return false;
            };
            for run in runs {
                let Run::Items { space, items } = run else {
                    return false;
                };
                let space = &self.spaces[*space as usize];
                let mut texts = false;
                for item in items.iter() {
                    if matches!(item, Item::Punch { .. }) {
                        return false;
                    }
                    let reach = punches::whole(scene::reach(space, item));
                    let follows = matches!(item, Item::Glyph { starts: false, .. });
                    match shapes.last_mut() {
                        Some(text) if follows && texts => *text = joined(*text, reach),
                        _ => shapes.push(reach),
                    }
                    if shapes.len() > SHAPES_APART {
                        return false;
                    }
                    texts = matches!(item, Item::Glyph { .. });
                }
            }
        }
        shapes
            .iter()
            .enumerate()
            .all(|(at, shape)| shapes[..at].iter().all(|before| !overlaps(*before, *shape)))
    }

    /// Wraps steps drawn inside a group at `opacity` over `bounds`, unless it has
    /// nothing to draw. One whose shapes lie apart needs no layer: they are drawn at its
    /// opacity. A punch in the group erases its layer, and also the target
    /// beneath at the group's opacity, as it would if the group were drawn in place.
    fn group(&mut self, opacity: f32, bounds: [f32; 4], steps: Vec<Step>, into: &mut Vec<Step>) {
        if steps.is_empty() || opacity <= 0.0 {
            return;
        }
        if opacity >= 1.0 {
            into.extend(steps);
            return;
        }
        if self.apart(&steps) {
            for step in steps {
                let Step::Runs(runs) = step else {
                    continue;
                };
                for run in runs {
                    if let Run::Items { space, items } = run {
                        push_items(into, self.dimmed(space, opacity), items);
                    }
                }
            }
            return;
        }
        for step in &steps {
            let Step::Runs(runs) = step else {
                continue;
            };
            for run in runs {
                let Run::Items { space, items } = run else {
                    continue;
                };
                let punches: Vec<Item> = items
                    .iter()
                    .filter(|item| matches!(item, Item::Punch { .. }))
                    .cloned()
                    .collect();
                if punches.is_empty() {
                    continue;
                }
                let space = self.dimmed(*space, opacity);
                push_items(into, space, Items::of(punches));
            }
        }
        into.push(Step::Group {
            index: self.opacities.len(),
            bounds,
            steps,
        });
        self.opacities.push(opacity);
    }

    fn damages(&self, reach: [f32; 4]) -> bool {
        reach[0] < reach[2]
            && reach[1] < reach[3]
            && self
                .damaged
                .is_none_or(|damaged| damaged.iter().any(|damaged| overlaps(*damaged, reach)))
    }
}

/// The rect around two.
fn joined(one: [f32; 4], other: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|edge| match edge < 2 {
        true => one[edge].min(other[edge]),
        false => one[edge].max(other[edge]),
    })
}

fn overlaps(left: [f32; 4], right: [f32; 4]) -> bool {
    let [x0, y0, x1, y1] = overlap(left, right);
    x0 < x1 && y0 < y1
}

fn at(texture: &wgpu::Texture, x: u32, y: u32) -> wgpu::TexelCopyTextureInfo<'_> {
    wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgpu::Origin3d { x, y, z: 0 },
        aspect: wgpu::TextureAspect::All,
    }
}

impl Renderer {
    pub fn new(resources: &Resources) -> Self {
        let format = resources.0.borrow().format;
        Self {
            id: RENDERERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            resources: resources.clone(),
            format,
            lists: Rc::default(),
            frames: 0,
            encoded: 0,
            steps: Vec::new(),
            unrecorded: Vec::new(),
            spaces: Vec::new(),
            scissors: None,
            origin: Vec2::ZERO,
            held: be_lib_stable_hash::HashSet::default(),
            using: be_lib_stable_hash::HashSet::default(),
            levels: Vec::new(),
            textures: scene::Textures::default(),
            filters: Vec::new(),
            effects: Vec::new(),
            opacities: Vec::new(),
            translucent: false,
            ragged: false,
            layered: false,
            fringed: false,
            groups: None,
            target: (0, 0),
            bounds: None,
            whole: true,
            scratch: None,
            vello: None,
            views: Views::default(),
            filtered: None,
        }
    }

    pub fn resources(&self) -> &Resources {
        &self.resources
    }

    fn upload(&mut self, queue: &wgpu::Queue, item: &Item) {
        let Some((image, level)) = item.picture() else {
            return;
        };
        if self.levels.contains(&(image.id(), level)) {
            return;
        }
        self.levels.push((image.id(), level));
        self.resources.0.borrow_mut().upload(queue, image);
        self.using.insert(image.id());
    }

    fn settle_pictures(&mut self) {
        let mut shared = self.resources.0.borrow_mut();
        for id in self.using.difference(&self.held) {
            shared.hold(*id);
        }
        for id in self.held.difference(&self.using) {
            shared.release(*id);
        }
        self.textures = scene::Textures::of(&shared, &self.levels);
        drop(shared);
        self.levels.clear();
        self.held = std::mem::take(&mut self.using);
    }

    /// Copies what `moved` moved on `texture`, which holds the frame before, and returns where
    /// it landed in the texture's pixels (`[x, y, width, height]`), which changed: nothing when
    /// none of it is on the texture.
    pub fn shift(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        moved: Moved,
        pixels_per_point: f32,
    ) -> Option<[u32; 4]> {
        let size = texture.size();
        let Shift { from, to } = shift_on(
            (size.width, size.height),
            self.origin,
            self.bounds,
            moved,
            pixels_per_point,
        )?;
        let extent = wgpu::Extent3d {
            width: from[2],
            height: from[3],
            depth_or_array_layers: 1,
        };
        let scratch = match &self.scratch {
            Some(scratch)
                if scratch.format() == texture.format()
                    && scratch.width() >= extent.width
                    && scratch.height() >= extent.height =>
            {
                scratch
            }
            _ => self
                .scratch
                .insert(device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("beui moved region"),
                    size: wgpu::Extent3d {
                        width: size.width,
                        height: size.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: texture.format(),
                    usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                })),
        };
        encoder.copy_texture_to_texture(at(texture, from[0], from[1]), at(scratch, 0, 0), extent);
        encoder.copy_texture_to_texture(at(scratch, 0, 0), at(texture, to[0], to[1]), extent);
        Some(to)
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn set_origin(&mut self, origin: Vec2) {
        self.origin = origin;
    }

    pub fn set_bounds(&mut self, bounds: Option<[u32; 4]>) {
        self.bounds = bounds;
    }

    pub fn prepare(
        &mut self,
        queue: &wgpu::Queue,
        output: &WindowOutput,
        screen: Vec2,
        pixels_per_point: f32,
        repaint: Repaint,
    ) {
        self.prepare_behind(queue, output, screen, pixels_per_point, repaint, &[]);
    }

    /// Prepares a frame that also paints what its target `lacks`, in the target's pixels. Returns
    /// how many of the `scissors`, the first ones, are what `repaint` asks: all when it is drawn
    /// whole.
    fn prepare_behind(
        &mut self,
        queue: &wgpu::Queue,
        output: &WindowOutput,
        screen: Vec2,
        pixels_per_point: f32,
        repaint: Repaint,
        lacks: &[[u32; 4]],
    ) -> usize {
        {
            let mut shared = self.resources.0.borrow_mut();
            if shared.full() {
                shared.renew();
            }
        }

        let prepared: Vec<filter::Prepared> = output
            .filters()
            .iter()
            .map(|filter: &Filter| filter::Prepared::new(filter, pixels_per_point, screen))
            .collect();
        let mut restyled = Vec::new();
        for index in 0..prepared.len().max(self.filters.len()) {
            let (now, was) = (prepared.get(index), self.filters.get(index));
            if now != was {
                let origin = [self.origin.x, self.origin.y];
                restyled.extend(
                    [now, was]
                        .into_iter()
                        .flatten()
                        .map(|filter| translated(filter.region(), origin)),
                );
            }
        }
        let widened = |region: [f32; 4]| {
            prepared
                .iter()
                .fold(region, |region, prepared| prepared.widen(region))
        };
        let mut asked = usize::MAX;
        let damaged: Option<Vec<[f32; 4]>> = match repaint {
            Repaint::Everything => None,
            Repaint::Region { region, .. } => {
                let mut damaged: Vec<[f32; 4]> = region
                    .rects()
                    .iter()
                    .map(|rect| physical(*rect, self.origin, screen, pixels_per_point))
                    .chain(restyled)
                    .map(widened)
                    .collect();
                asked = damaged.len();
                let origin = [self.origin.x, self.origin.y];
                let mut covered: Vec<[u32; 4]> = damaged
                    .iter()
                    .map(|damaged| scissor(*damaged, self.origin))
                    .collect();
                for lacked in lacks {
                    damaged.extend(behind::uncovered(*lacked, &covered).map(
                        |[x, y, width, height]| {
                            let [x, y] = [x as f32, y as f32];
                            let part = [
                                x,
                                y,
                                (x + width as f32).min(screen.x).max(x),
                                (y + height as f32).min(screen.y).max(y),
                            ];
                            widened(translated(part, origin))
                        },
                    ));
                    covered.push(*lacked);
                }
                Some(damaged)
            }
        };
        let mut frame = Frame {
            queue,
            damaged: damaged.as_deref(),
            screen,
            pixels_per_point,
            spaces: Vec::new(),
            slots: HashMap::default(),
            rounds: vec![Rc::from([])],
            rounded: HashMap::default(),
            drawings: Vec::new(),
            opacities: Vec::new(),
        };
        frame.space([0.0; 2], OPEN, Fade::NONE, 0);
        let steps = self.emit(&mut frame, output, repaint);
        self.unrecorded = std::mem::take(&mut frame.drawings);
        self.frames += 1;

        self.opacities = std::mem::take(&mut frame.opacities);
        self.translucent = output.layers.iter().any(Layer::translucent);
        self.ragged = output.layers.iter().any(Layer::ragged);
        self.spaces = std::mem::take(&mut frame.spaces);
        self.settle_pictures();
        let origin = self.origin;
        self.whole = damaged.is_none();
        let scissors = damaged.map(|damaged| {
            damaged
                .into_iter()
                .map(|damaged| scissor(damaged, origin))
                .collect::<Vec<_>>()
        });
        self.scissors = match (scissors, self.bounds) {
            (scissors, None) => scissors,
            (None, Some(bounds)) => Some(vec![bounds]),
            (Some(scissors), Some(bounds)) => Some(
                scissors
                    .into_iter()
                    .map(|scissor| intersected(scissor, bounds))
                    .collect(),
            ),
        };
        self.steps = steps;
        self.filters = prepared;
        asked
    }

    fn emit(&mut self, frame: &mut Frame, output: &WindowOutput, repaint: Repaint) -> Vec<Step> {
        // The first render clears what is damaged (`flush`), each filter's layer's too, so only the
        // background is left to lay under it.
        let mut runs = Vec::new();
        if let Repaint::Region { background, .. } = repaint
            && background.to_array()[3] > 0
        {
            for region in frame.damaged.unwrap_or_default() {
                Run::extend(
                    &mut runs,
                    0,
                    Items::of(vec![Item::Rect {
                        rect: *region,
                        clip: *region,
                        color: background.to_array(),
                        radii: [0.0; 4],
                        stroke: 0.0,
                        turn: Turn::NONE,
                    }]),
                );
            }
        }
        let mut steps = vec![Step::Runs(runs.clone())];
        let at = Walk {
            factor: frame.pixels_per_point,
            space: 0,
            origin: [0.0; 2],
            bound: OPEN,
            offset: Vec2::ZERO,
            clip: Rect::EVERYTHING,
            fade: Fade::NONE,
            rounds: 0,
        };
        let mut emitted = Emitted {
            background: runs,
            filters: 0,
        };
        self.emit_layers(frame, &output.layers, at, &mut emitted, &mut steps, true);
        steps
    }

    fn emit_layers(
        &mut self,
        frame: &mut Frame,
        layers: &[Layer],
        at: Walk,
        emitted: &mut Emitted,
        steps: &mut Vec<Step>,
        bottom: bool,
    ) {
        let mut encodings = Vec::new();
        for (index, layer) in layers.iter().enumerate() {
            let bottom = bottom && index == 0;
            match layer {
                Layer::Shape(shape) => {
                    let shape = placed_shape(shape, at.offset, at.clip);
                    encodings.clear();
                    self.encode_shape(
                        frame.queue,
                        &shape,
                        at.factor,
                        frame.damaged,
                        &mut encodings,
                    );
                    for encoding in encodings.drain(..) {
                        match encoding {
                            Encoding::Item(item) => {
                                self.upload(frame.queue, &item);
                                push_items(steps, at.space, Items::of(vec![item]));
                            }
                            Encoding::Drawing {
                                drawing,
                                rect,
                                clip,
                            } => {
                                if let Some(run) = self.push_drawing(
                                    frame,
                                    drawing,
                                    translated(rect, at.origin),
                                    translated(clip, at.origin),
                                    at.bound,
                                ) {
                                    push_run(steps, run);
                                }
                            }
                        }
                    }
                }
                Layer::Display(translation, display) => {
                    self.walk(frame, display, at.child(*translation), steps);
                }
                Layer::Group(Group::Filter(_), inner) => {
                    let index = emitted.filters;
                    emitted.filters += 1;
                    let beneath = match bottom {
                        true => emitted.background.clone(),
                        false => Vec::new(),
                    };
                    let mut filtered = vec![Step::Runs(beneath)];
                    self.emit_layers(frame, inner, at, emitted, &mut filtered, bottom);
                    steps.push(Step::Filter {
                        index,
                        bottom,
                        steps: filtered,
                    });
                }
                Layer::Group(group, inner) => {
                    let within = at.group(group, frame);
                    match *group {
                        Group::Mask { opacity, .. } if opacity < 1.0 => {
                            let mut grouped = Vec::new();
                            self.emit_layers(frame, inner, within, emitted, &mut grouped, false);
                            let bounds = at.reach_of(layer.bounds());
                            frame.group(opacity, bounds, grouped, steps);
                        }
                        _ => self.emit_layers(frame, inner, within, emitted, steps, false),
                    }
                }
            }
        }
    }

    fn walk(&mut self, frame: &mut Frame, display: &Display, at: Walk, steps: &mut Vec<Step>) {
        let reach = at.reach(display);
        if !frame.damages(reach) {
            return;
        }
        let encoded = self.listed(frame.queue, display, &at);
        let mut shapes = 0;
        self.walk_parts(frame, &display.parts, at, &encoded, &mut shapes, steps);
    }

    /// `display`'s own shapes as items placed at `at`: those it keeps, or made and kept in place of
    /// what this renderer last drew it as elsewhere, and of what one that is gone did.
    fn listed(&mut self, queue: &wgpu::Queue, display: &Display, at: &Walk) -> Rc<Encoded> {
        let (placed, epoch, seen) = (at.placed(), self.resources.0.borrow().epoch, self.frames);
        let lists = Rc::downgrade(&self.lists);
        let own = |listed: &Listed| listed.renderer.ptr_eq(&lists);
        let kept = display.kept.with(|kept: &mut Vec<Listed>| {
            let listed = kept
                .iter_mut()
                .find(|listed| listed.placed == placed && own(listed))?;
            listed.seen = seen;
            (listed.encoded.atlas == epoch).then(|| Rc::clone(&listed.encoded))
        });
        if let Some(encoded) = kept {
            return encoded;
        }
        let encoded = Rc::new(self.encode_list(queue, display, at));
        display.kept.with(|kept: &mut Vec<Listed>| {
            kept.retain(|listed| match own(listed) {
                true => listed.seen == seen && listed.placed != placed,
                false => listed.renderer.strong_count() > 0,
            });
            kept.push(Listed {
                renderer: lists.clone(),
                placed,
                seen,
                encoded: Rc::clone(&encoded),
            });
        });
        encoded
    }

    fn walk_parts(
        &mut self,
        frame: &mut Frame,
        parts: &[Part],
        at: Walk,
        encoded: &Rc<Encoded>,
        shapes: &mut usize,
        steps: &mut Vec<Step>,
    ) {
        for part in parts {
            match part {
                Part::Shapes { .. } => {
                    let (from, to) = encoded.parts[*shapes];
                    *shapes += 1;
                    for run in &encoded.runs[from..to] {
                        match run {
                            ListRun::Items { start, count } => {
                                let items = &encoded.items[*start..*start + *count];
                                for item in items {
                                    self.upload(frame.queue, item);
                                }
                                let listed = Piece::Listed {
                                    encoded: Rc::clone(encoded),
                                    start: *start,
                                    count: *count,
                                };
                                push_items(steps, at.space, Items(vec![listed]));
                            }
                            ListRun::Drawing {
                                drawing,
                                rect,
                                clip,
                            } => {
                                if let Some(run) = self.push_drawing(
                                    frame,
                                    drawing.clone(),
                                    translated(*rect, at.origin),
                                    translated(*clip, at.origin),
                                    at.bound,
                                ) {
                                    push_run(steps, run);
                                }
                            }
                        }
                    }
                }
                Part::Child(_, translation, child) | Part::Picture(translation, child) => {
                    self.walk(frame, child, at.child(*translation), steps);
                }
                Part::Group(group, inner) => {
                    let within = at.group(group, frame);
                    match *group {
                        Group::Mask { opacity, .. } if opacity < 1.0 => {
                            let mut grouped = Vec::new();
                            self.walk_parts(frame, inner, within, encoded, shapes, &mut grouped);
                            let bounds = at.reach_of(bounds_of(inner));
                            frame.group(opacity, bounds, grouped, steps);
                        }
                        _ => self.walk_parts(frame, inner, within, encoded, shapes, steps),
                    }
                }
            }
        }
    }

    fn push_drawing(
        &self,
        frame: &mut Frame,
        drawing: Drawing,
        rect: [f32; 4],
        clip: [f32; 4],
        bound: [f32; 4],
    ) -> Option<Run> {
        let clip = overlap(clip, bound);
        let reach = overlap(rect, clip);
        if !frame.damages(reach) {
            return None;
        }
        let at = self.draw_at(rect, clip, frame);
        frame.drawings.push((drawing.clone(), at));
        Some(Run::Drawing(drawing, at))
    }

    fn encode_list(&mut self, queue: &wgpu::Queue, display: &Display, at: &Walk) -> Encoded {
        let mut encoded = Encoded {
            items: Vec::new(),
            runs: Vec::new(),
            parts: Vec::new(),
            atlas: self.resources.0.borrow().epoch,
        };
        self.encode_parts(queue, display, &display.parts, *at, &mut encoded);
        self.encoded += encoded.items.len();
        encoded
    }

    fn encode_parts(
        &mut self,
        queue: &wgpu::Queue,
        display: &Display,
        parts: &[Part],
        at: Walk,
        encoded: &mut Encoded,
    ) {
        let mut encodings = Vec::new();
        for part in parts {
            match part {
                Part::Child(..) | Part::Picture(..) => {}
                Part::Group(group, inner) => {
                    let within = at.group(group, &mut NoSpaces);
                    self.encode_parts(queue, display, inner, within, encoded);
                }
                Part::Shapes { start, end, .. } => {
                    let from = encoded.runs.len();
                    for shape in &display.shapes[*start as usize..*end as usize] {
                        let shape = placed_shape(shape, at.offset, at.clip);
                        encodings.clear();
                        self.encode_shape(queue, &shape, at.factor, None, &mut encodings);
                        for encoding in encodings.drain(..) {
                            match encoding {
                                Encoding::Item(item) => {
                                    encoded.items.push(item);
                                    if let Some(ListRun::Items { count, .. }) =
                                        encoded.runs[from..].last_mut()
                                    {
                                        *count += 1;
                                        continue;
                                    }
                                    encoded.runs.push(ListRun::Items {
                                        start: encoded.items.len() - 1,
                                        count: 1,
                                    });
                                }
                                Encoding::Drawing {
                                    drawing,
                                    rect,
                                    clip,
                                } => encoded.runs.push(ListRun::Drawing {
                                    drawing,
                                    rect,
                                    clip,
                                }),
                            }
                        }
                    }
                    encoded.parts.push((from, encoded.runs.len()));
                }
            }
        }
    }

    /// The items `shape` draws at `factor` pixels a point, leaving out what lies outside
    /// `damaged`: a path as Vello fills or strokes it, anything else as `push_quads` places it.
    fn encode_shape(
        &mut self,
        queue: &wgpu::Queue,
        shape: &Shape,
        factor: f32,
        damaged: Option<&[[f32; 4]]>,
        out: &mut Vec<Encoding>,
    ) {
        if let Shape::Path {
            path,
            scale,
            offset,
            color,
            rotation,
            clip,
        } = shape
        {
            let clip = pixel_bounds(*clip, factor);
            let reach = beui_core::damage::path_bounds(path, *scale, *offset, *rotation);
            if !reach.is_positive() || skipped(damaged, pixel_bounds(reach, factor), clip) {
                return;
            }
            let turn = match rotation.turns() {
                true => {
                    let (sin, cos) = rotation.angle.sin_cos();
                    beui_vello::turn(
                        [rotation.pivot.x * factor, rotation.pivot.y * factor],
                        cos,
                        sin,
                    )
                }
                false => Affine::IDENTITY,
            };
            let transform = turn
                * Affine::translate((f64::from(offset.x * factor), f64::from(offset.y * factor)))
                * Affine::scale(f64::from(scale * factor));
            let style = match path.style() {
                PathStyle::Fill(rule) => Painted::Fill(match rule {
                    beui_types::FillRule::NonZero => {
                        beui_vello::vello_common::peniko::Fill::NonZero
                    }
                    beui_types::FillRule::EvenOdd => {
                        beui_vello::vello_common::peniko::Fill::EvenOdd
                    }
                }),
                PathStyle::Stroke(stroke) => {
                    Painted::Stroke(beui_core::path::kurbo_stroke(stroke, 1.0))
                }
            };
            let outline = beui_core::path::kurbo_path(path.path(), 1.0);
            let color = color.to_array();
            let seamed = path.seamed()
                && style == Painted::Fill(beui_vello::vello_common::peniko::Fill::NonZero);
            out.push(Encoding::Item(Item::Path {
                path: Rc::new(outline),
                style,
                transform,
                reach: pixel_bounds(reach, factor),
                clip,
                color,
                seamed,
            }));
            return;
        }
        let mut quads = Vec::new();
        push_quads(shape, factor, damaged, &mut quads);
        let from = out.len();
        out.extend(
            quads
                .into_iter()
                .filter_map(|quad| self.encoding(queue, quad)),
        );
        let first = out[from..].iter_mut().find_map(|encoding| match encoding {
            Encoding::Item(Item::Glyph { starts, .. }) => Some(starts),
            _ => None,
        });
        if let Some(starts) = first {
            *starts = true;
        }
    }

    fn encoding(&mut self, queue: &wgpu::Queue, quad: Quad) -> Option<Encoding> {
        Some(Encoding::Item(match quad {
            Quad::Rect {
                rect,
                clip,
                color,
                corner_radius,
                stroke_width,
                turn,
            } => Item::Rect {
                rect,
                clip,
                color: color.to_array(),
                radii: corner_radius,
                stroke: stroke_width,
                turn,
            },
            Quad::Glyph {
                rect,
                clip,
                color,
                glyph,
                turn,
            } => {
                let image = glyph.image()?;
                let region = self
                    .resources
                    .0
                    .borrow_mut()
                    .glyph(queue, glyph.id, image)?;
                Item::Glyph {
                    rect,
                    clip,
                    color: color.to_array(),
                    region,
                    colored: image.color,
                    starts: false,
                    turn,
                }
            }
            Quad::Image {
                rect,
                clip,
                source,
                image,
                tint,
                corner_radius,
                smooth,
                turn,
            } => {
                let level = match &image {
                    Pictured::Image(image) if smooth => {
                        let texels = [
                            (source[2] - source[0]).abs() * image.width() as f32,
                            (source[3] - source[1]).abs() * image.height() as f32,
                        ];
                        beui_vello::mip_level(texels, [rect[2] - rect[0], rect[3] - rect[1]])
                    }
                    Pictured::Image(_) | Pictured::Texture(_) => 0,
                };
                Item::Image {
                    rect,
                    clip,
                    source,
                    image,
                    level,
                    tint: tint.to_array(),
                    radius: corner_radius,
                    smooth,
                    turn,
                }
            }
            Quad::Line {
                clip,
                segment,
                width,
                color,
                ..
            } => Item::Line {
                clip,
                segment,
                width,
                color: color.to_array(),
            },
            Quad::Punch {
                rect,
                clip,
                corner_radius,
                turn,
            } => Item::Punch {
                rect,
                clip,
                radius: corner_radius,
                turn,
            },
            Quad::Drawing {
                rect,
                clip,
                drawing,
            } => {
                return Some(Encoding::Drawing {
                    drawing,
                    rect,
                    clip,
                });
            } // Paths are encoded whole (`encode_shape`), never as the triangles of a mesh.
        }))
    }

    /// Where a drawing emit places at `rect` within `clip` (in the document's pixels) is drawn.
    fn draw_at(&self, rect: [f32; 4], clip: [f32; 4], frame: &Frame<'_>) -> DrawAt {
        let shift = |[left, top, right, bottom]: [f32; 4]| {
            [
                left - self.origin.x,
                top - self.origin.y,
                right - self.origin.x,
                bottom - self.origin.y,
            ]
        };
        let mut damage = Region::NOTHING;
        match frame.damaged {
            Some(damaged) => {
                for region in damaged {
                    let [left, top, right, bottom] = shift(*region);
                    damage.add(Rect::from_min_max(
                        Pos2::new(left, top),
                        Pos2::new(right, bottom),
                    ));
                }
            }
            None => damage.add(Rect::from_min_size(Pos2::ZERO, frame.screen)),
        }
        DrawAt {
            rect: shift(rect),
            clip: shift(clip),
            damage,
            screen: frame.screen,
            pixels_per_point: frame.pixels_per_point,
            format: self.format,
            renderer: self.id,
        }
    }

    /// Has the drawings of the prepared frame prepare, in `encoder` before what paints them.
    fn record_drawings(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        for (drawing, at) in std::mem::take(&mut self.unrecorded) {
            if let Some(draw) = drawing.draw::<Rc<dyn Draw>>() {
                draw.prepare(device, queue, encoder, at);
            }
        }
    }

    /// Where the frame draws on its target; `None` where it draws it whole.
    pub fn scissors(&self) -> Option<&[[u32; 4]]> {
        self.scissors.as_deref()
    }

    /// Draws `output`, `screen` pixels at `pixels_per_point`, onto `target`: what `moved` moved is
    /// copied from what is shown to where it landed, unless `repaint` paints over it, and what
    /// `target` lacks besides is painted with what `repaint` asks. Returns what of the target then
    /// differs from what is shown; none for all of it.
    /// How a guest draws a document into a surface's texture (be-sdk-beui-platform's screens,
    /// be-sdk-beui-root's surfaces).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_onto(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        output: &WindowOutput,
        (screen, pixels_per_point): (Vec2, f32),
        repaint: Repaint,
        target: &wgpu::Texture,
        behind: Option<Behind<'_>>,
        moved: Option<Moved>,
    ) -> Option<Vec<[u32; 4]>> {
        let size = (target.width(), target.height());
        let shift = behind.zip(moved).and_then(|(behind, moved)| {
            let shift = shift_on(size, self.origin, self.bounds, moved, pixels_per_point)?;
            Some((behind.shown, shift))
        });
        let landed: Vec<[u32; 4]> = shift.iter().map(|(_, shift)| shift.to).collect();
        let lacks: Vec<[u32; 4]> = behind
            .iter()
            .flat_map(|behind| behind.lacks)
            .flat_map(|lacked| behind::uncovered(*lacked, &landed))
            .collect();
        let asked = self.prepare_behind(queue, output, screen, pixels_per_point, repaint, &lacks);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        if let (Some((shown, shift)), Some(painted)) = (shift, &self.scissors) {
            for Shift { from, to } in behind::copies(shift, painted) {
                encoder.copy_texture_to_texture(
                    at(shown, from[0], from[1]),
                    at(target, to[0], to[1]),
                    wgpu::Extent3d {
                        width: from[2],
                        height: from[3],
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        self.render(
            device,
            queue,
            &mut encoder,
            &target.create_view(&wgpu::TextureViewDescriptor::default()),
            size,
            wgpu::LoadOp::Load,
        );
        queue.submit([encoder.finish()]);
        let mut changed = self.scissors.as_ref()?.clone();
        changed.truncate(asked);
        let moved: Vec<[u32; 4]> = landed
            .into_iter()
            .flat_map(|landed| behind::uncovered(landed, &changed))
            .collect();
        changed.extend(moved);
        Some(changed)
    }

    /// Renders the prepared frame into `target`: what lies between the drawings and filters, and
    /// whatever a group or filter holds that a Vello layer can, as Vello scenes.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: (u32, u32),
        load: wgpu::LoadOp<wgpu::Color>,
    ) {
        self.target = size;
        if let Some(vello) = &mut self.vello {
            vello.rendered = 0;
            vello.layers = false;
        }
        if self.empty() {
            self.keep_layers();
            self.forget_unused();
            return;
        }
        self.record_drawings(device, queue, encoder);
        if Step::splits(&self.steps) && !self.opacities.is_empty() {
            let depth = Step::depth(&self.steps);
            let format = self.format;
            self.groups
                .get_or_insert_with(|| group::Groups::new(device, format))
                .prepare(device, queue, &self.opacities, depth, size);
        }
        let format = self.format;
        self.effects.truncate(self.filters.len());
        while self.effects.len() < self.filters.len() {
            self.effects.push(filter::Effects::new(device, format));
        }
        for effects in &mut self.effects {
            effects.ensure(device, size);
        }
        let clear = match load {
            wgpu::LoadOp::Clear(color) => Some(srgb(self.format, color)),
            wgpu::LoadOp::Load | wgpu::LoadOp::DontCare(_) => None,
        };
        let clip = self.scissors.clone();
        let mut held = std::mem::take(&mut self.steps);
        let empty = match clear {
            Some([.., alpha]) => alpha == 0,
            None => clip.is_some(),
        };
        let Vec2 { x, y } = self.origin;
        let shown = [x, y, x + size.0 as f32, y + size.1 as f32];
        punches::settle(&mut held, &self.spaces, shown, empty);
        let mut onto = Onto::new(target, size, clear, clip);
        self.begin_scene(&mut onto, &[], &held);
        self.paint_steps(device, queue, encoder, &mut onto, &held, 0);
        self.flush(device, queue, encoder, &mut onto);
        self.steps = held;
        // No view of a drawn target outlives the frame: a presented swapchain texture, a layer replaced.
        self.views.0.clear();
        self.keep_layers();
        self.forget_unused();
    }

    /// Lets go of the textures of layers, each as large as the target, with the first frame that shows
    /// nothing drawn in one: what is drawn once nothing moves may be the last for long. What draws
    /// them stays, so that no frame has to make it again.
    fn keep_layers(&mut self) {
        let held = self.layered || self.fringed;
        let groups = !self.opacities.is_empty() || !self.filters.is_empty();
        let fringes = self.vello.as_ref().is_some_and(|vello| vello.layers);
        // A frame drawn in part says nothing of what shows beside that.
        self.layered = groups || !self.whole && self.layered && self.translucent;
        self.fringed = fringes || !self.whole && self.fringed && self.ragged;
        if !held || self.layered || self.fringed {
            return;
        }
        if let Some(groups) = &mut self.groups {
            groups.let_go();
        }
        let vello = self.vello.as_mut();
        if let Some((renderer, _)) = vello.and_then(|vello| vello.renderer.as_mut()) {
            renderer.forget_layers();
        }
    }

    /// Has Vello let go of the textures the frame did not sample.
    fn forget_unused(&mut self) {
        let vello = self.vello.as_mut();
        if let Some((renderer, _)) = vello.and_then(|vello| vello.renderer.as_mut()) {
            renderer.forget_unused();
        }
    }

    /// What the scene that draws `runs` and then `steps` draws straight on its target, in order,
    /// before something that isn't drawn in it.
    fn straight<'a>(
        &'a self,
        runs: &'a [Run],
        steps: &'a [Step],
    ) -> impl Iterator<Item = (&'a Space, &'a Item)> {
        std::iter::once(runs)
            .chain(steps.iter().map_while(|step| match step {
                Step::Runs(runs) => Some(&runs[..]),
                // Drawn in the scene, on a layer of its own that its holes stay in.
                Step::Group { steps, .. } if !Step::splits(steps) => Some(&[][..]),
                Step::Group { .. } | Step::Filter { .. } => None,
            }))
            .flatten()
            .map_while(|run| match run {
                Run::Items { space, items } => Some((*space, items)),
                Run::Drawing(..) => None,
            })
            .flat_map(|(space, items)| {
                let space = &self.spaces[space as usize];
                items.iter().map(move |item| (space, item))
            })
    }

    /// Whether the scene that draws `runs` and then `steps` lays an opaque colour over all that is
    /// drawn, so that what was there shows nowhere but in its square holes. A hole on a layer
    /// leaves some of it at the hole's edge.
    fn covers(&self, onto: &Onto<'_>, runs: &[Run], steps: &[Step]) -> bool {
        let origin = [self.origin.x, self.origin.y];
        onto.pixels().iter().all(|[left, top, width, height]| {
            let area = [*left, *top, left + width, top + height].map(|edge| edge as f32);
            onto.base().is_some()
                || self.straight(runs, steps).any(|(space, item)| {
                    scene::lays(space, item, origin, area)
                        .flatten()
                        .is_some_and(|laid| !laid.faded)
                })
        }) && !self
            .straight(runs, steps)
            .any(|(space, item)| scene::ragged(space, item, self.origin, onto.size))
    }

    /// Starts the scene for `onto`, which draws `runs` and then `steps`: over its background when
    /// it is cleared whole, around the holes to come.
    fn begin_scene(&mut self, onto: &mut Onto<'_>, runs: &[Run], steps: &[Step]) {
        let (origin, size) = (self.origin, onto.size);
        onto.holes = self
            .straight(runs, steps)
            .filter_map(|(space, item)| scene::hole(space, item, origin, size))
            .collect();
        onto.erased = match onto.first {
            true if self.covers(onto, runs, steps) => onto.holes.clone(),
            true => onto.whole.to_vec(),
            false => self
                .straight(runs, steps)
                .flat_map(|(space, item)| scene::erased(space, item, origin, size))
                .collect(),
        };
        let (width, height) = onto.size;
        let (width, height) = (
            width.clamp(1, u32::from(u16::MAX)) as u16,
            height.clamp(1, u32::from(u16::MAX)) as u16,
        );
        let vello = self
            .vello
            .get_or_insert_with(|| Vello::scene_only(width, height));
        vello.scene.reset_and_resize(width, height);
        let mut canvas = scene::Gpu(&mut vello.scene, &mut vello.layers);
        if onto.first
            && let Some(color) = onto.clear
            && color[3] > 0
        {
            scene::fill(&mut canvas, onto.pixels(), &onto.holes, color);
        }
        onto.drawn = false;
    }

    /// Renders the scene built for `onto`. What draws on starts the next (`begin_scene`).
    fn flush(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        onto: &mut Onto<'_>,
    ) {
        let format = onto.view.texture().format().remove_srgb_suffix();
        let Some(vello) = &mut self.vello else {
            return;
        };
        // Checked at each render: a submit before it may have found the device lost.
        let wanted =
            (onto.first || onto.drawn || !onto.erased.is_empty()) && !self.resources.lost();
        if wanted {
            if vello.format != format || !vello.made() {
                let mut shared = self.resources.0.borrow_mut();
                vello.renderer = Some(shared.vello(queue, format, onto.size));
                vello.format = format;
            }
            // vello_gpu's buffers hold one render, so a render after another (past a drawing, into
            // a group's or filter's layer) waits for the encoder to be submitted: a frame split N
            // times costs N submits.
            if vello.rendered > 0 {
                let done = std::mem::replace(
                    encoder,
                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("beui encoder"),
                    }),
                );
                queue.submit([done.finish()]);
            }
            let rects: Vec<vello_gpu::geometry::RectU16> = onto
                .erased
                .iter()
                .flat_map(|erased| onto.pixels().iter().map(|rect| intersected(*erased, *rect)))
                .filter(|[_, _, width, height]| *width > 0 && *height > 0)
                .map(|[left, top, width, height]| {
                    vello_gpu::geometry::RectU16::new(
                        left as u16,
                        top as u16,
                        (left + width).min(u32::from(u16::MAX)) as u16,
                        (top + height).min(u32::from(u16::MAX)) as u16,
                    )
                })
                .collect();
            let target_init = match (onto.first, &onto.clip) {
                (true, None) if onto.clear.is_some() => {
                    vello_gpu::TargetInit::Clear(vello_gpu::ClearSettings::default())
                }
                (true, None) => vello_gpu::TargetInit::SrcOver,
                _ if rects.is_empty() => vello_gpu::TargetInit::SrcOver,
                _ => vello_gpu::TargetInit::Clear(vello_gpu::ClearSettings::Rects {
                    color: beui_vello::vello_common::peniko::Color::TRANSPARENT,
                    rects: &rects,
                }),
            };
            let drawn = self.views.of(onto.view);
            let mut options = vello_gpu::RenderOptions::default();
            options.target_init = target_init;
            let Vello {
                renderer: Some((renderer, resources)),
                scene,
                ..
            } = vello
            else {
                unreachable!("Vello's renderer was made");
            };
            if let Err(error) = renderer.render(
                scene,
                resources,
                encoder,
                vello_gpu::RenderTarget {
                    view: &drawn,
                    depth_view: None,
                },
                &self.textures.bindings(self.filtered.as_ref()),
                options,
            ) {
                eprintln!("beui: Vello could not render the frame: {error:?}");
            }
            vello.rendered += 1;
        }
        onto.first = false;
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_steps(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        onto: &mut Onto<'_>,
        steps: &[Step],
        depth: usize,
    ) {
        for (at_step, step) in steps.iter().enumerate() {
            match step {
                Step::Runs(runs) => {
                    for (at_run, run) in runs.iter().enumerate() {
                        match run {
                            Run::Items { space, items } => {
                                let Some(vello) = &mut self.vello else {
                                    continue;
                                };
                                let space = self.spaces[*space as usize].clone();
                                let origin = [self.origin.x, self.origin.y];
                                let base = onto.base();
                                let beneath = |area| {
                                    laid(
                                        &self.spaces,
                                        &steps[..at_step],
                                        &runs[..at_run],
                                        origin,
                                        area,
                                    )
                                    .unwrap_or(base)
                                };
                                let canvas = &mut scene::Gpu(&mut vello.scene, &mut vello.layers);
                                let items: Vec<&Item> = items.iter().collect();
                                let mut rest = &items[..];
                                while !onto.layered
                                    && !onto.holes.is_empty()
                                    && let Some(at) = rest.iter().position(|item| {
                                        scene::hole(&space, item, self.origin, onto.size).is_some()
                                    })
                                {
                                    let (textures, before) = (&self.textures, &rest[..at]);
                                    let pixels = (onto.pixels(), &onto.holes[..]);
                                    scene::run(
                                        canvas, &space, before, origin, textures, pixels, beneath,
                                    );
                                    onto.holes.remove(0);
                                    rest = &rest[at + 1..];
                                }
                                let (textures, pixels) =
                                    (&self.textures, (onto.pixels(), &onto.holes[..]));
                                scene::run(canvas, &space, rest, origin, textures, pixels, beneath);
                                onto.drawn = true;
                            }
                            Run::Drawing(drawing, at) => {
                                self.flush(device, queue, encoder, onto);
                                let after = &runs[at_run + 1..];
                                self.begin_scene(onto, after, &steps[at_step + 1..]);
                                let Some(draw) = drawing.draw::<Rc<dyn Draw>>() else {
                                    continue;
                                };
                                let scissors: Vec<Option<[u32; 4]>> = match &onto.clip {
                                    Some(clip) => clip.iter().copied().map(Some).collect(),
                                    None => vec![None],
                                };
                                let mut pass =
                                    self.begin_at(encoder, onto.view, wgpu::LoadOp::Load, depth);
                                // The target may be larger than the frame.
                                let [width, height] = [at.screen.x, at.screen.y];
                                pass.set_viewport(0.0, 0.0, width, height, 0.0, 1.0);
                                for scissor in scissors {
                                    let Some(at) = within(*at, scissor) else {
                                        continue;
                                    };
                                    let bounds = scissor.unwrap_or([
                                        0,
                                        0,
                                        at.screen.x as u32,
                                        at.screen.y as u32,
                                    ]);
                                    if clip(&mut pass, clipped(at.clip, bounds)) {
                                        draw.paint(&mut pass, at);
                                    }
                                }
                            }
                        }
                    }
                }
                Step::Group {
                    index,
                    bounds,
                    steps: grouped,
                } => {
                    let opacity = self.opacities.get(*index).copied().unwrap_or(1.0);
                    if !Step::splits(grouped) {
                        if let Some(vello) = &mut self.vello {
                            beui_vello::Canvas::push_layer(
                                &mut scene::Gpu(&mut vello.scene, &mut false),
                                None,
                                Some(opacity),
                            );
                        }
                        // Its holes are cut in its layer alone.
                        let layered = std::mem::replace(&mut onto.layered, true);
                        self.paint_steps(device, queue, encoder, onto, grouped, depth);
                        onto.layered = layered;
                        if let Some(vello) = &mut self.vello {
                            vello.scene.pop_layer();
                        }
                        continue;
                    }
                    // A group holding a drawing or a filter: its own layer, composed at its
                    // opacity.
                    let region = self.region(*bounds);
                    let regions: Vec<[u32; 4]> = match &onto.clip {
                        Some(clip) => clip
                            .iter()
                            .map(|scissor| intersected(*scissor, region))
                            .filter(|region| region[2] > 0 && region[3] > 0)
                            .collect(),
                        None => vec![region]
                            .into_iter()
                            .filter(|region| region[2] > 0 && region[3] > 0)
                            .collect(),
                    };
                    let Some(layer) = self
                        .groups
                        .as_ref()
                        .and_then(|groups| groups.layer_view(depth))
                        .cloned()
                    else {
                        continue;
                    };
                    if regions.is_empty() {
                        continue;
                    }
                    self.flush(device, queue, encoder, onto);
                    let mut inner =
                        Onto::new(&layer, layer_size(&layer), None, Some(regions.clone()));
                    self.begin_scene(&mut inner, &[], grouped);
                    self.paint_steps(device, queue, encoder, &mut inner, grouped, depth + 1);
                    self.flush(device, queue, encoder, &mut inner);
                    // The scene is shared: what follows the group is drawn onto this target again.
                    self.begin_scene(onto, &[], &steps[at_step + 1..]);
                    let drawn = self.views.of(onto.view);
                    let mut pass = self.begin_at(encoder, &drawn, wgpu::LoadOp::Load, depth);
                    for region in regions {
                        clip(&mut pass, region);
                        if let Some(groups) = &self.groups {
                            groups.compose(&mut pass, depth, *index);
                        }
                    }
                }
                Step::Filter {
                    index,
                    bottom,
                    steps: filtered,
                } => {
                    let Some(scene_view) = self
                        .effects
                        .get(*index)
                        .and_then(filter::Effects::scene)
                        .cloned()
                    else {
                        continue;
                    };
                    let clear = match (self.whole, onto.clear) {
                        (true, Some(color)) if *bottom => Some(color),
                        (true, _) => Some([0; 4]),
                        (false, _) => None,
                    };
                    self.flush(device, queue, encoder, onto);
                    let mut inner = Onto::new(&scene_view, onto.size, clear, onto.clip.clone());
                    self.begin_scene(&mut inner, &[], filtered);
                    self.paint_steps(device, queue, encoder, &mut inner, filtered, depth);
                    self.flush(device, queue, encoder, &mut inner);
                    let (prepared, srgb) = (self.filters[*index], self.format.is_srgb());
                    let blurred = self
                        .effects
                        .get(*index)
                        .and_then(filter::Effects::blurred)
                        .cloned();
                    if let Some(blurred) = blurred.filter(|_| prepared.sigma() > 0.0) {
                        let region = prepared.region();
                        // Blurred whole: under a clip, vello_gpu 0.4's filter layer takes
                        // nothing from outside the clip's pixels, so light from beside the damage
                        // went missing. The combine pass composes only the damage.
                        let mut onto_blur = Onto::new(&blurred, onto.size, Some([0; 4]), None);
                        self.begin_scene(&mut onto_blur, &[], &[]);
                        if let Some(vello) = &mut self.vello {
                            scene::blur(&mut vello.scene, onto.size, region, prepared.sigma());
                        }
                        onto_blur.drawn = true;
                        self.filtered = Some(self.views.of(&scene_view));
                        self.flush(device, queue, encoder, &mut onto_blur);
                        self.filtered = None;
                    }
                    self.begin_scene(onto, &[], &steps[at_step + 1..]);
                    let scissors: Vec<Option<[u32; 4]>> = match &onto.clip {
                        Some(clip) => clip.iter().copied().map(Some).collect(),
                        None => vec![None],
                    };
                    if let Some(effects) = self.effects.get_mut(*index) {
                        effects.record(device, queue, &prepared, srgb);
                    }
                    let mut pass = self.begin_at(encoder, onto.view, wgpu::LoadOp::Load, depth);
                    for scissor in scissors {
                        if let Some(scissor) = scissor {
                            clip(&mut pass, scissor);
                        }
                        if let Some(effects) = self.effects.get(*index) {
                            effects.compose(&mut pass);
                        }
                    }
                }
            }
        }
    }

    /// The pixels of the target that `bounds`, in physical pixels of the document,
    /// covers, as a scissor.
    fn region(&self, bounds: [f32; 4]) -> [u32; 4] {
        let (width, height) = self.target;
        let [left, top, right, bottom] = translated(bounds, [-self.origin.x, -self.origin.y]);
        let left = left.floor().clamp(0.0, width as f32) as u32;
        let top = top.floor().clamp(0.0, height as f32) as u32;
        let right = right.ceil().clamp(0.0, width as f32) as u32;
        let bottom = bottom.ceil().clamp(0.0, height as f32) as u32;
        [
            left,
            top,
            right.saturating_sub(left),
            bottom.saturating_sub(top),
        ]
    }

    fn empty(&self) -> bool {
        self.scissors.as_ref().is_some_and(|scissors| {
            scissors
                .iter()
                .all(|[_, _, width, height]| *width == 0 || *height == 0)
        })
    }

    fn begin<'pass>(
        &self,
        encoder: &'pass mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
    ) -> wgpu::RenderPass<'pass> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("beui pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    /// Begins a pass on a target `depth` groups deep: a group's layer may be larger
    /// than the window's target, so it draws onto the part of it the target's size.
    fn begin_at<'pass>(
        &self,
        encoder: &'pass mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
        depth: usize,
    ) -> wgpu::RenderPass<'pass> {
        let mut pass = self.begin(encoder, target, load);
        let (width, height) = self.target;
        if depth > 0 && width > 0 && height > 0 {
            pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
        }
        pass
    }
}

fn physical(region: Rect, origin: Vec2, screen: Vec2, pixels_per_point: f32) -> [f32; 4] {
    [
        (region.left() * pixels_per_point)
            .floor()
            .clamp(origin.x, origin.x + screen.x),
        (region.top() * pixels_per_point)
            .floor()
            .clamp(origin.y, origin.y + screen.y),
        (region.right() * pixels_per_point)
            .ceil()
            .clamp(origin.x, origin.x + screen.x),
        (region.bottom() * pixels_per_point)
            .ceil()
            .clamp(origin.y, origin.y + screen.y),
    ]
}

fn clip(pass: &mut wgpu::RenderPass<'_>, [left, top, width, height]: [u32; 4]) -> bool {
    if width == 0 || height == 0 {
        return false;
    }
    pass.set_scissor_rect(left, top, width, height);
    true
}

fn within(at: DrawAt, scissor: Option<[u32; 4]>) -> Option<DrawAt> {
    let Some([left, top, width, height]) = scissor else {
        return Some(at);
    };
    let [left, top] = [left as f32, top as f32];
    let clip = [
        at.clip[0].max(left),
        at.clip[1].max(top),
        at.clip[2].min(left + width as f32),
        at.clip[3].min(top + height as f32),
    ];
    (clip[0] < clip[2] && clip[1] < clip[3]).then_some(DrawAt { clip, ..at })
}

fn clipped(clip: [f32; 4], [left, top, width, height]: [u32; 4]) -> [u32; 4] {
    let (right, bottom) = (left + width, top + height);
    let from = |value: f32, low: u32, high: u32| value.clamp(low as f32, high as f32);
    let (x0, y0) = (
        from(clip[0].floor(), left, right),
        from(clip[1].floor(), top, bottom),
    );
    let (x1, y1) = (
        from(clip[2].ceil(), left, right),
        from(clip[3].ceil(), top, bottom),
    );
    [
        x0 as u32,
        y0 as u32,
        (x1 - x0).max(0.0) as u32,
        (y1 - y0).max(0.0) as u32,
    ]
}

fn intersected([left, top, width, height]: [u32; 4], bounds: [u32; 4]) -> [u32; 4] {
    let [bound_left, bound_top, bound_width, bound_height] = bounds;
    let x0 = left.max(bound_left);
    let y0 = top.max(bound_top);
    let x1 = (left + width).min(bound_left + bound_width);
    let y1 = (top + height).min(bound_top + bound_height);
    [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
}

/// `scissors`, and what of `scissor` lies outside them: what is drawn in each in turn is drawn
/// once.
fn beside(mut scissors: Vec<[u32; 4]>, scissor: [u32; 4]) -> Vec<[u32; 4]> {
    let mut parts = vec![scissor];
    for drawn in &scissors {
        parts = parts
            .into_iter()
            .flat_map(|part| around(part, *drawn))
            .collect();
    }
    scissors.extend(parts);
    scissors
}

/// What of a scissor lies outside `hole`: above it, below it, and to its left and right.
fn around(scissor: [u32; 4], hole: [u32; 4]) -> impl Iterator<Item = [u32; 4]> {
    let [left, top, width, height] = scissor;
    let [hole_left, hole_top, hole_width, hole_height] = intersected(scissor, hole);
    let (right, bottom) = (left + width, top + height);
    let (hole_right, hole_bottom) = (hole_left + hole_width, hole_top + hole_height);
    let parts = match hole_width == 0 || hole_height == 0 {
        true => [scissor, [0; 4], [0; 4], [0; 4]],
        false => [
            [left, top, width, hole_top - top],
            [left, hole_bottom, width, bottom - hole_bottom],
            [left, hole_top, hole_left - left, hole_height],
            [hole_right, hole_top, right - hole_right, hole_height],
        ],
    };
    parts
        .into_iter()
        .filter(|[_, _, width, height]| *width > 0 && *height > 0)
}

fn scissor(damaged: [f32; 4], origin: Vec2) -> [u32; 4] {
    let width = (damaged[2] - damaged[0]).max(0.0) as u32;
    let height = (damaged[3] - damaged[1]).max(0.0) as u32;
    [
        (damaged[0] - origin.x) as u32,
        (damaged[1] - origin.y) as u32,
        width,
        height,
    ]
}

pub fn wgpu_color(color: Color32) -> wgpu::Color {
    wgpu_color_in(wgpu::TextureFormat::Rgba8UnormSrgb, color)
}

pub fn wgpu_color_in(format: wgpu::TextureFormat, color: Color32) -> wgpu::Color {
    let [red, green, blue, alpha] = match format.is_srgb() {
        true => color.to_linear_f32(),
        false => color.to_normalized_gamma_f32(),
    };
    wgpu::Color {
        r: red as f64,
        g: green as f64,
        b: blue as f64,
        a: alpha as f64,
    }
}

/// What a run of scenes draws onto: a target (or a group's layer, or a filter's scene), the
/// part of it they draw, and how it starts.
struct Onto<'a> {
    view: &'a wgpu::TextureView,
    size: (u32, u32),
    /// The colour the target starts as when it is cleared whole, straight sRGB.
    clear: Option<[u8; 4]>,
    /// The pixels drawn (left, top, width, height), each once, or none for the whole target.
    clip: Option<Vec<[u32; 4]>>,
    /// The whole target.
    whole: [[u32; 4]; 1],
    /// Whether the next scene is the first, which clears what it draws.
    first: bool,
    /// Whether the scene being built holds anything.
    drawn: bool,
    /// The pixels of the square holes the scene has yet to come to, in order. What is drawn
    /// before a hole is drawn around it, rather than on a layer and erased again.
    holes: Vec<[u32; 4]>,
    /// The pixels of the damage a scene clears of what was there before: what it punches,
    /// whatever the shape, and all of them where the first covers them with no opaque colour.
    erased: Vec<[u32; 4]>,
    /// Whether what is drawn goes on a layer over the target rather than on it.
    layered: bool,
}

/// The one opaque colour `runs`, after `steps`, leave all of `area` of the target, if they do. One
/// that fades does where it fades into the same.
fn laid(
    spaces: &[Space],
    steps: &[Step],
    runs: &[Run],
    origin: [f32; 2],
    area: [f32; 4],
) -> Option<Option<[u8; 4]>> {
    let mut fades = None;
    let before = steps.iter().rev().map(|step| match step {
        Step::Runs(runs) => Some(&runs[..]),
        Step::Group { .. } | Step::Filter { .. } => None,
    });
    for runs in std::iter::once(Some(runs)).chain(before) {
        let Some(runs) = runs else {
            return Some(None);
        };
        for run in runs.iter().rev() {
            let Run::Items { space, items } = run else {
                return Some(None);
            };
            let space = &spaces[*space as usize];
            for laid in items
                .iter()
                .rev()
                .filter_map(|item| scene::lays(space, item, origin, area))
            {
                match laid {
                    Some(Laid { color, .. }) if fades.is_some_and(|over| over != color) => {
                        return Some(None);
                    }
                    Some(Laid { color, faded: true }) => fades = Some(color),
                    Some(Laid {
                        color,
                        faded: false,
                    }) => return Some(Some(color)),
                    None => return Some(None),
                }
            }
        }
    }
    fades.map(|_| None)
}

impl<'a> Onto<'a> {
    fn new(
        view: &'a wgpu::TextureView,
        size: (u32, u32),
        clear: Option<[u8; 4]>,
        clip: Option<Vec<[u32; 4]>>,
    ) -> Self {
        Self {
            view,
            size,
            clear,
            clip: clip.map(|clip| clip.into_iter().fold(Vec::new(), beside)),
            whole: [[0, 0, size.0, size.1]],
            first: true,
            drawn: false,
            holes: Vec::new(),
            erased: Vec::new(),
            layered: false,
        }
    }

    /// The opaque colour all that is drawn starts as, if it starts as one.
    fn base(&self) -> Option<[u8; 4]> {
        self.clear
            .filter(|color| self.first && !self.layered && color[3] == 255)
    }

    /// The pixels drawn.
    fn pixels(&self) -> &[[u32; 4]] {
        self.clip.as_deref().unwrap_or(&self.whole)
    }
}

impl Vello {
    fn scene_only(width: u16, height: u16) -> Self {
        Self {
            renderer: None,
            format: wgpu::TextureFormat::Rgba8Unorm,
            scene: vello_gpu::Scene::new(width, height),
            rendered: 0,
            layers: false,
        }
    }

    fn made(&self) -> bool {
        self.renderer.is_some()
    }
}

/// A clear colour as wgpu takes it for a target of `format` (linear on an sRGB target), back
/// to straight sRGB bytes.
fn srgb(format: wgpu::TextureFormat, color: wgpu::Color) -> [u8; 4] {
    let encode = |value: f64| {
        let value = value.clamp(0.0, 1.0);
        match format.is_srgb() {
            true if value <= 0.003_130_8 => value * 12.92,
            true => 1.055 * value.powf(1.0 / 2.4) - 0.055,
            false => value,
        }
    };
    [
        (encode(color.r) * 255.0).round() as u8,
        (encode(color.g) * 255.0).round() as u8,
        (encode(color.b) * 255.0).round() as u8,
        (color.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn layer_size(view: &wgpu::TextureView) -> (u32, u32) {
    let size = view.texture().size();
    (size.width, size.height)
}

fn pixel_bounds(rect: Rect, pixels_per_point: f32) -> [f32; 4] {
    [
        (rect.min.x * pixels_per_point).round(),
        (rect.min.y * pixels_per_point).round(),
        (rect.max.x * pixels_per_point).round(),
        (rect.max.y * pixels_per_point).round(),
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

#[cfg(test)]
mod tests;

impl Drop for Renderer {
    fn drop(&mut self) {
        let mut shared = self.resources.0.borrow_mut();
        for id in self.held.drain() {
            shared.release(id);
        }
    }
}
