//! Draws slabs of refracting glass over a picture of what is behind them. It knows wgpu and the
//! panes a view reports (`EffectPane`, whose parameters are a be-lib-glass-look `GlassLook`), and
//! nothing of windows, layers, themes or apps.
//!
//! One eye sits before the middle of the picture, so glass bends what is behind it by where it is.
//! `Glass::lay` places the slabs of a frame, bottom first; each is then drawn (`Glass::draw`) into
//! the `Picture` once what lies under it is. How thick glass is, how it bends light and how its
//! edges shine are constants here and in `glass.wgsl`: all glass is one glass.

use be_lib_geometry::{Rect, vec2};
use be_lib_ui_types::effect::EffectPane;
use bytemuck::{Pod, Zeroable};
use std::cell::RefCell;
use std::rc::Rc;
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
/// How far from the eye a picture is as high as one unit (`FOCAL` in `glass.wgsl`), and how far
/// the face of the lowest slab is.
const FOCAL: f32 = 1.2;
const LOWEST: f32 = 5.5;
/// How many halvings of the picture frost reads.
const LEVELS: u32 = 7;
/// A plate at least this high, in points, is drawn as a quad but for its edges.
const PLATE: f32 = 40.0;
/// The format of a picture, which holds sRGB-encoded values.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;

/// How many renderers' pipelines a thread keeps (`Glass::of`).
const KEPT_RENDERERS: usize = 4;

pub use be_lib_glass_look::{GlassLook, GlassStain, NAME};

/// One piece of a slab of glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassPane {
    pub rect: Rect,
    /// The rounding of its corners, from its top left clockwise.
    pub radii: [f32; 4],
    /// The colour of a plate (`GlassLook::plate`), as sRGB red, green and blue.
    pub fill: [u8; 3],
    pub look: GlassLook,
}

/// The panes of glass `panes` are. One whose parameters are no look is left out: a view may send
/// anything.
pub fn panes(panes: impl Iterator<Item = EffectPane>) -> impl Iterator<Item = GlassPane> {
    panes.filter_map(|pane| {
        let [red, green, blue, _] = pane.fill;
        Some(GlassPane {
            rect: pane.rect,
            radii: pane.radii,
            fill: [red, green, blue],
            look: GlassLook::of(&pane.params)?,
        })
    })
}

/// Where what is behind the slab of `panes` shows through it, in points: all of it but the insides
/// of its plates.
pub fn sees(panes: &[GlassPane]) -> Vec<Rect> {
    let plates = panes.iter().filter(|pane| pane.look.plate);
    let insides: Vec<Rect> = plates
        .flat_map(|pane| {
            // Clear of its rounded corners, across and down.
            let corner = pane.radii.into_iter().fold(RIM, f32::max);
            [vec2(corner, RIM), vec2(RIM, corner)].map(|rim| pane.rect.expand2(-rim))
        })
        .collect();
    let panes = panes.iter();
    panes
        .flat_map(|pane| pane.rect.subtract(&insides))
        .collect()
}

/// The place of the slab of `panes`, in points.
fn bounds(panes: &[GlassPane]) -> Rect {
    let rects = panes.iter().map(|pane| pane.rect);
    rects.fold(Rect::NOTHING, |whole, rect| whole.union(rect))
}

/// How far past its own edges glass shows what is behind it, in points, in a picture `height`
/// points high: a change that near it shows through it.
pub fn reach(height: f32) -> f32 {
    height * 0.2
}

/// How far away the face of each of `count` slabs is, bottom first: each lies right on the one
/// under it, apart by a hair so that no two faces meet.
fn faces(count: usize, height: f32) -> impl Iterator<Item = f32> {
    std::iter::successors(Some(LOWEST), move |face| {
        Some((face - 0.0015) / (1.0 + THICKNESS / FOCAL / height))
    })
    .take(count)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view: [f32; 4],
    size: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Slab {
    rect: [f32; 4],
    depth: [f32; 4],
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
    clear: wgpu::RenderPipeline,
}

/// Makes a renderer's pipelines, from a driver's cache if one is kept.
type Make<'a> = &'a dyn Fn(Option<&wgpu::PipelineCache>) -> Glass;

thread_local! {
    static RENDERERS: RefCell<Vec<(u64, Rc<Glass>)>> = const { RefCell::new(Vec::new()) };
}

/// What is drawn so far, which glass is drawn over, and the copy of it that glass reads.
pub struct Picture {
    size: (u32, u32),
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    behind: wgpu::Texture,
    /// All of the copy, and each of its levels to draw into and to read.
    reads: wgpu::BindGroup,
    levels: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    depth: wgpu::TextureView,
}

/// The slabs of one frame, where they are in a picture.
pub struct Laid {
    scene: wgpu::BindGroup,
    /// Where each slab may be drawn, in the picture's pixels.
    bounds: Vec<[f32; 4]>,
    /// The pieces of each slab whose insides are drawn as quads.
    plates: Vec<Vec<u32>>,
}

/// `[left, top, right, bottom]` as a scissor within `size`; none where it holds no pixel.
fn scissor(rect: [f32; 4], size: (u32, u32)) -> Option<[u32; 4]> {
    let within = |at: f32, most: u32| at.clamp(0.0, most as f32) as u32;
    let (left, top) = (
        within(rect[0].floor(), size.0),
        within(rect[1].floor(), size.1),
    );
    let (right, bottom) = (
        within(rect[2].ceil(), size.0),
        within(rect[3].ceil(), size.1),
    );
    (right > left && bottom > top).then(|| [left, top, right - left, bottom - top])
}

fn meet(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

fn grown(rect: [f32; 4], by: f32) -> [f32; 4] {
    [rect[0] - by, rect[1] - by, rect[2] + by, rect[3] + by]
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
    pub fn size(&self) -> (u32, u32) {
        self.size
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
        let stages = wgpu::ShaderStages::VERTEX_FRAGMENT;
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
        let pipeline = |layout, vertex, fragment, topology, depth: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState {
                    topology,
                    ..wgpu::PrimitiveState::default()
                },
                depth_stencil: depth.then(|| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(FORMAT.into())],
                }),
                multiview_mask: None,
                cache,
            })
        };
        let list = wgpu::PrimitiveTopology::TriangleList;
        let strip = wgpu::PrimitiveTopology::TriangleStrip;
        Self {
            plate: pipeline(&bound, "plate", "plateFragment", strip, true),
            glass: pipeline(&bound, "cover", "glassFragment", list, true),
            shrink: pipeline(&bound, "cover", "shrinkFragment", list, false),
            clear: pipeline(&layout(&[]), "cover", "clearFragment", list, false),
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

    /// The pipelines on `device` this thread keeps for the renderer `renderer`, made by `making` if
    /// there are none yet, which is given what makes them from a driver's cache.
    pub fn of(
        device: &wgpu::Device,
        renderer: u64,
        making: impl FnOnce(Make<'_>) -> Self,
    ) -> Rc<Self> {
        RENDERERS.with_borrow_mut(|renderers| {
            if let Some((_, glass)) = renderers.iter().find(|(id, _)| *id == renderer) {
                return glass.clone();
            }
            let glass = Rc::new(making(&|cache| Self::new(device, cache)));
            if renderers.len() == KEPT_RENDERERS {
                renderers.remove(0);
            }
            renderers.push((renderer, glass.clone()));
            glass
        })
    }

    /// An empty picture of `size` pixels.
    pub fn picture(&self, size: (u32, u32)) -> Picture {
        let size = (size.0.max(1), size.1.max(1));
        let levels = LEVELS.min(size.0.max(size.1).ilog2() + 1);
        let texture = |label, format, mip_level_count, usage| {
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
                format,
                usage,
                view_formats: &[],
            })
        };
        let drawn = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let picture = texture(
            "a picture with glass",
            FORMAT,
            1,
            drawn | wgpu::TextureUsages::COPY_SRC,
        );
        let behind = texture(
            "behind glass",
            FORMAT,
            levels,
            drawn | wgpu::TextureUsages::COPY_DST,
        );
        let depth = texture(
            "glass plates",
            DEPTH,
            1,
            // It holds nothing between passes, so a GPU that draws by tiles gives it no memory.
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
        );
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
            depth: depth.create_view(&wgpu::TextureViewDescriptor::default()),
            texture: picture,
            behind,
        }
    }

    /// Places `slabs`, bottom first, each the panes of one in points, in a picture of `size`
    /// pixels at `pixels_per_point`, as an eye before its middle sees them.
    pub fn lay(&self, slabs: &[Vec<GlassPane>], size: (u32, u32), pixels_per_point: f32) -> Laid {
        let (width, height) = (
            size.0 as f32 / pixels_per_point,
            size.1 as f32 / pixels_per_point,
        );
        let (mut placed, mut pieces) = (Vec::new(), Vec::new());
        let (mut bounds, mut plates) = (Vec::new(), Vec::new());
        for (panes, face) in slabs.iter().zip(faces(slabs.len(), height)) {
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
            let panes: Vec<GlassPane> = panes
                .iter()
                .filter(|pane| pane.rect.is_positive())
                .copied()
                .collect();
            let whole = self::bounds(&panes);
            let mut quads = Vec::new();
            for pane in &panes {
                let look = &pane.look;
                let least = pane.rect.width().min(pane.rect.height()) / 2.0;
                if look.plate && pane.rect.height() >= PLATE {
                    quads.push(pieces.len() as u32);
                }
                // From the top left clockwise to by rows.
                let [top_left, top_right, bottom_right, bottom_left] =
                    pane.radii.map(|radius| radius.max(PIECE_RADIUS).min(least) * unit);
                let [red, green, blue] = look.glow;
                let linear = |channel: u8| (f32::from(channel) / 255.0).powf(2.2);
                let plate = pane.fill.map(linear);
                pieces.push(Piece {
                    rect: rect(pane.rect),
                    corners: [top_left, top_right, bottom_left, bottom_right],
                    shape: [
                        BEVEL.min(least / 2.0) * unit,
                        unit / pixels_per_point,
                        f32::from(u8::from(look.plate)),
                        f32::from(u8::from(look.reflects)),
                    ],
                    glow: [red, green, blue, look.frost],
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
                        0.0,
                    ],
                    plate: [plate[0], plate[1], plate[2], face],
                });
            }
            let count = pieces.len() - first;
            placed.push(Slab {
                rect: rect(match count {
                    0 => Rect::ZERO,
                    _ => whole,
                }),
                depth: [face + half, half, first as f32, count as f32],
            });
            let edge = |at: f32| at * pixels_per_point;
            bounds.push(match count {
                0 => [0.0; 4],
                _ => grown(
                    [
                        edge(whole.min.x),
                        edge(whole.min.y),
                        edge(whole.max.x),
                        edge(whole.max.y),
                    ],
                    1.0,
                ),
            });
            plates.push(quads);
        }
        let samples = match pixels_per_point >= 1.5 {
            true => 4.0,
            false => 8.0,
        };
        let globals = Globals {
            view: [width, height, pixels_per_point, samples],
            size: [size.0 as f32, size.1 as f32, slabs.len() as f32, 0.0],
        };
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
            scene: self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("glass"),
                layout: &self.scene,
                entries: &entries,
            }),
            bounds,
            plates,
        }
    }

    /// Clears `picture` within `area`, in its pixels, to be drawn anew.
    pub fn clear(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        picture: &Picture,
        area: [f32; 4],
    ) {
        let Some(clip) = scissor(area, picture.size) else {
            return;
        };
        let mut pass = picture.pass(encoder);
        pass.set_scissor_rect(clip[0], clip[1], clip[2], clip[3]);
        pass.set_pipeline(&self.clear);
        pass.draw(0..3, 0..1);
    }

    /// Draws slab `slab` of `laid` over what `picture` holds, within `damage`, in its pixels. All
    /// that lies under the slab is drawn already, of which `seen` shows through it there, if
    /// anything does.
    pub fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        picture: &Picture,
        laid: &Laid,
        slab: usize,
        damage: [f32; 4],
        seen: Option<[f32; 4]>,
    ) {
        let drawn = meet(laid.bounds[slab], damage);
        let Some(clip) = scissor(drawn, picture.size) else {
            return;
        };
        if let Some(seen) = seen {
            self.copy_behind(encoder, picture, laid, seen);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("glass"),
            color_attachments: &[Some(onto(&picture.view))],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &picture.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_scissor_rect(clip[0], clip[1], clip[2], clip[3]);
        pass.set_bind_group(0, &laid.scene, &[]);
        pass.set_bind_group(1, &picture.reads, &[]);
        pass.set_pipeline(&self.plate);
        for plate in &laid.plates[slab] {
            pass.draw(0..4, *plate..*plate + 1);
        }
        pass.set_pipeline(&self.glass);
        pass.draw(0..3, slab as u32..slab as u32 + 1);
    }

    /// Copies what is drawn so far of `area` for glass to read, and halves it over and over.
    fn copy_behind(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        picture: &Picture,
        laid: &Laid,
        area: [f32; 4],
    ) {
        let Some([left, top, width, height]) = scissor(area, picture.size) else {
            return;
        };
        let part = |texture| wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: left,
                y: top,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        };
        encoder.copy_texture_to_texture(
            part(&picture.texture),
            part(&picture.behind),
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        for (level, pair) in picture.levels.windows(2).enumerate() {
            let [(_, larger), (view, _)] = pair else {
                continue;
            };
            let scale = (2_u32 << level) as f32;
            let size = (
                (picture.size.0 >> (level + 1)).max(1),
                (picture.size.1 >> (level + 1)).max(1),
            );
            let Some(clip) = scissor(area.map(|at| at / scale), size) else {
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
            pass.set_scissor_rect(clip[0], clip[1], clip[2], clip[3]);
            pass.set_pipeline(&self.shrink);
            pass.set_bind_group(0, &laid.scene, &[]);
            pass.set_bind_group(1, larger, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests;
