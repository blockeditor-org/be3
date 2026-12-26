mod bundles;
pub mod canonical;
mod looks;
mod pictures;
mod queries;
mod resting;
mod settling;
mod tables;
mod webgpu;

#[cfg(test)]
mod tests;

use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use tables::{HashMap, HashSet};

use canonical::webgpu::{self as web, names};
use settling::Settling;
use tables::Table;

pub use pictures::{Pixels, copy_texture, picture_of, read_picture};
pub use settling::Wake;
pub use webgpu::{SharedPipelines, without_error};

pub use wgpu;

/// What an app's surface textures are made for: drawn on, shown by the host, read and copied
/// within (a scroll the app copies on the texture rather than painting again).
const SURFACE_USAGE: wgpu::TextureUsages = wgpu::TextureUsages::RENDER_ATTACHMENT
    .union(wgpu::TextureUsages::TEXTURE_BINDING)
    .union(wgpu::TextureUsages::COPY_SRC)
    .union(wgpu::TextureUsages::COPY_DST);

/// A part of a canvas, in its pixels from its top left (be3:gpu's `canvas-rect`).
pub use canonical::host::CanvasRect;

/// What a surface showed when it was last presented.
#[derive(Clone, Debug)]
pub struct Presentation {
    /// The texture it showed, and its generation, which changes whenever it shows another.
    pub texture: wgpu::Texture,
    pub generation: u64,
    /// The canvas's size: the part of the texture, from its top left, the frame painted. The
    /// texture is larger when the gpu grows (`Gpu::growing`).
    pub canvas: (u32, u32),
    /// This present's number, and the number of the surface's present before it, if it had one.
    pub serial: u64,
    pub previous: Option<u64>,
    /// What of the canvas differs from what the present before showed, or None for all of it.
    pub changed: Option<Vec<CanvasRect>>,
}

pub type Imports = Arc<Mutex<HashMap<u64, wgpu::Texture>>>;

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    buffers: Table<wgpu::Buffer>,
    textures: Table<wgpu::Texture>,
    made_textures: HashSet<u32>,
    views: Table<wgpu::TextureView>,
    samplers: Table<wgpu::Sampler>,
    group_layouts: Table<webgpu::GroupLayout>,
    groups: Table<wgpu::BindGroup>,
    pipeline_layouts: Table<webgpu::PipelineLayout>,
    modules: Table<webgpu::Module>,
    pipelines: Table<webgpu::AppPipeline<wgpu::RenderPipeline>>,
    settling: Settling,
    encoders: Table<wgpu::CommandEncoder>,
    command_buffers: Table<wgpu::CommandBuffer>,
    passes: Table<webgpu::Recording<wgpu::RenderPass<'static>>>,
    compute_pipelines: Table<webgpu::AppPipeline<wgpu::ComputePipeline>>,
    shared: SharedPipelines,
    compute_passes: Table<webgpu::Recording<wgpu::ComputePass<'static>>>,
    query_sets: Table<queries::QuerySet>,
    coarsening: Option<queries::Coarsening>,
    bundle_encoders: Table<bundles::BundleEncoder>,
    bundles: Table<wgpu::RenderBundle>,
    surfaces: HashMap<u32, Surface>,
    imports: Imports,
    presented: Vec<u32>,
    /// The pixels its presents changed since `take_painted`, and how many of those are copies
    /// that landed elsewhere than they were taken from, as a scroll moves what it showed.
    changed: u64,
    moved: u64,
    /// What each surface showed when the app last presented it: what its host draws, whatever
    /// the app configured since.
    last_presented: HashMap<u32, Presentation>,
    /// The next generation a texture made here takes: this instance's own count, so what one
    /// instance numbers during a step depends on nothing another does
    /// (projects/be3/guides/test_host.md, Rounds). Its host tells textures apart within the
    /// instance's surfaces alone.
    next_generation: u64,
    /// The next number a present of one of its surfaces takes, its own count likewise, so a host
    /// tells whether it saw the present before.
    next_present: u64,
    /// Whether it runs under a pacer (a test's rounds, `paced`): every completion it was asked
    /// for is waited for and delivered at the app's next poll, so which poll hears it depends on
    /// nothing but the app's own steps.
    paced: bool,
    /// Whether a canvas resized within its textures keeps them (`growing`).
    grows: bool,
    /// How many surface textures were made, for tests that count them.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) textures_made: u64,
    /// The surfaces let go of since `take_released`.
    released: Vec<u32>,
    error: Option<String>,
    /// The state of wasi:webgpu's objects beyond the tables above (webgpu.rs).
    web: webgpu::Web,
    looks: looks::Looks,
    /// Surfaces presented since `take_presented` whose look draws what shows them.
    looking: Vec<u32>,
}

type Outcome<T> = Result<T, String>;

struct Surface {
    /// One, or two the app draws in turn: the one `drawn` names rests between frames (`resting`),
    /// and is none here once it is laid there or before a canvas's second frame.
    textures: Vec<Option<(wgpu::Texture, u64)>>,
    resting: resting::Resting,
    /// The size the app gave the canvas (`resize`), within its textures' (`Gpu::growing`).
    canvas: (u32, u32),
    /// The formats its textures may also be viewed as.
    view_formats: Vec<wgpu::TextureFormat>,
    /// How its configuration asks it to be shown, and, unless as it is, the textures each of
    /// `textures` is drawn into at its present, which are what is shown (looks.rs).
    look: looks::Look,
    shown: Vec<looks::Shown>,
    drawn: usize,
    ages: Ages,
    /// How many times it was presented since its canvas last changed size: once it has held a
    /// size for `SETTLED` presents, textures made larger than it are made its size again.
    steady: u32,
}

pub(crate) struct Ages {
    presented: Vec<Option<u64>>,
    frames: u64,
    drawn: usize,
}

impl Ages {
    pub(crate) fn new(textures: usize) -> Self {
        Self {
            presented: vec![None; textures],
            frames: 0,
            drawn: 0,
        }
    }

    pub(crate) fn age(&self) -> u32 {
        match self.presented[self.drawn] {
            Some(frame) => (self.frames + 1 - frame) as u32,
            None => 0,
        }
    }

    /// Whether what was presented last was drawn at the canvas's size.
    fn last_holds(&self) -> bool {
        let last = (self.drawn + 1) % self.presented.len();
        self.frames > 0 && self.presented[last] == Some(self.frames)
    }

    /// The texture to draw next holds what the last present showed.
    fn copied(&mut self) {
        self.presented[self.drawn] = Some(self.frames);
    }

    pub(crate) fn present(&mut self) {
        self.frames += 1;
        self.presented[self.drawn] = Some(self.frames);
        self.drawn = (self.drawn + 1) % self.presented.len();
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // What looks after resting textures holds it for a while yet.
        drop(self.resting.take());
    }
}

impl Surface {
    /// The texture last presented, as it is shown.
    fn shown(&self) -> &(wgpu::Texture, u64) {
        let last = (self.drawn + 1) % self.textures.len();
        match (self.shown.get(last), &self.textures[last]) {
            (Some(shown), _) => &shown.texture,
            (None, Some(texture)) => texture,
            // Not presented yet: it has the one it is to draw first.
            (None, None) => self.held(),
        }
    }

    /// Takes back the texture that rests, if it still does. Whether it has all it draws into.
    fn wake(&mut self) -> bool {
        let missing = self.textures.iter_mut().find(|texture| texture.is_none());
        missing.is_none_or(|missing| {
            *missing = self.resting.take();
            missing.is_some()
        })
    }

    /// How many presents ago the texture its next frame is drawn into was presented, one made
    /// for it holding what the last present showed (`Gpu::make_missing`).
    fn age(&self) -> u32 {
        let missing = self.textures.iter().any(Option::is_none);
        match missing && !self.resting.rests() {
            true => u32::from(self.ages.last_holds()),
            false => self.ages.age(),
        }
    }

    /// A texture it holds, all of which are alike.
    fn held(&self) -> &(wgpu::Texture, u64) {
        let mut held = self.textures.iter().flatten();
        held.next().expect("a canvas holds what it shows")
    }
}

/// Whether a gpu import only records into a render pass, compute pass or render bundle (set the
/// pipeline, a viewport, a buffer, draw, dispatch, replay bundles with `execute-bundles`): a few
/// nanoseconds of appending to a list, made thousands of times a frame. A host times every other
/// gpu import for its "GPU calls" total and leaves these untimed, since reading the clock around
/// each cost far more than the call (about 60 ns of 105 a call in be-wasm-host's
/// example-gpu-calls); their time counts in the step's. Ending a pass and finishing a bundle are
/// timed: that is where wgpu validates and encodes everything recorded.
pub fn only_records(function: &str) -> bool {
    let recorded = function.strip_prefix("[method]").is_some_and(|method| {
        [
            web::GpuRenderPassEncoder::NAME,
            web::GpuComputePassEncoder::NAME,
            web::GpuRenderBundleEncoder::NAME,
        ]
        .iter()
        .any(|pass| {
            let method = method.strip_prefix(pass);
            method.is_some_and(|method| method.starts_with('.'))
        })
    });
    recorded
        && !matches!(
            function,
            names::GPU_RENDER_PASS_ENCODER_END
                | names::GPU_COMPUTE_PASS_ENCODER_END
                | names::GPU_RENDER_BUNDLE_ENCODER_FINISH
        )
}

/// Whether a gpu import submits work to the queue, which a host times apart.
pub fn submits(function: &str) -> bool {
    function == names::GPU_QUEUE_SUBMIT
}

impl Gpu {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        Self {
            device,
            queue,
            buffers: Table::new(),
            textures: Table::new(),
            made_textures: HashSet::default(),
            views: Table::new(),
            samplers: Table::new(),
            group_layouts: Table::new(),
            groups: Table::new(),
            pipeline_layouts: Table::new(),
            modules: Table::new(),
            pipelines: Table::new(),
            settling: Settling::new(),
            encoders: Table::new(),
            command_buffers: Table::new(),
            passes: Table::new(),
            compute_pipelines: Table::new(),
            shared: SharedPipelines::default(),
            compute_passes: Table::new(),
            query_sets: Table::new(),
            coarsening: None,
            bundle_encoders: Table::new(),
            bundles: Table::new(),
            surfaces: HashMap::default(),
            imports: Imports::default(),
            presented: Vec::new(),
            changed: 0,
            moved: 0,
            last_presented: HashMap::default(),
            next_generation: 1,
            next_present: 1,
            paced: false,
            grows: false,
            textures_made: 0,
            released: Vec::new(),
            error: None,
            web: webgpu::Web::default(),
            looks: looks::Looks::default(),
            looking: Vec::new(),
        }
    }

    pub fn sharing(mut self, imports: Imports) -> Self {
        self.imports = imports;
        self
    }

    /// Shares its pipelines with the other apps `pipelines` was given to, which must all draw on
    /// its device.
    pub fn sharing_pipelines(mut self, pipelines: SharedPipelines) -> Self {
        self.shared = pipelines;
        self
    }

    pub fn waking(mut self, wake: Wake) -> Self {
        self.settling.waking(wake);
        self
    }

    pub fn owning_device(self) -> Self {
        self.device.set_device_lost_callback(self.settling.losing());
        self
    }

    pub fn imports(&self) -> Imports {
        Arc::clone(&self.imports)
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// Polls the device without waiting for the maps and finished work the app waits on, as a
    /// host with no thread to poll in the background (the web, whose WebGL settles them only as
    /// it is polled) does between the app's steps, until none is pending: each settled wakes the
    /// app. Answers whether any is still pending.
    pub fn poll_pending(&self) -> bool {
        self.settling.poll_pending(&self.device)
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn attach_surface(&mut self, surface: u32, texture: wgpu::Texture) {
        let canvas = (texture.width(), texture.height());
        self.insert_surface(surface, vec![Some(texture)], Vec::new(), canvas);
    }

    /// Delivers every completion at the app's next poll, waiting for what has not finished by
    /// then (projects/be3/guides/test_host.md, Rounds): for an app stepped in a test's rounds,
    /// so a completion never lands in whichever step happens to poll first after it finished.
    pub fn pace(&mut self) {
        self.paced = true;
    }

    /// How many completions the app was promised and has yet to hear: maps, submitted work,
    /// pipelines being made and compilations. Paced, none is left once the app polled.
    #[cfg(test)]
    pub(crate) fn outstanding(&self) -> usize {
        self.web.outstanding()
    }

    /// Lets a canvas resized within its textures keep them, its textures made in steps larger
    /// than it, and given up only when it outgrows them or shrinks below half of them both
    /// ways: what the app paints then is the canvas's part of the texture, from its top left,
    /// which `Presentation::canvas` tells the host to show. A dock's pane springing between sizes
    /// made two textures a frame, and a whole repaint, without it. be-wasm-host's native
    /// hosts grow; the web's gpu shim does not, since it copies each presented texture whole
    /// into a canvas the page shows.
    pub fn growing(mut self) -> Self {
        self.grows = true;
        self
    }

    /// Makes the texture `surface` has yet to draw its next frame into, if it has none, copying
    /// into it what the surface shows, so the app draws there only what its next frame changes.
    fn make_missing(&mut self, surface: u32) {
        let Some(target) = self.surfaces.get_mut(&surface) else {
            return;
        };
        let Some(missing) = target.textures.iter().position(Option::is_none) else {
            return;
        };
        let shown = target.held().0.clone();
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("app canvas"),
            size: shown.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: shown.format(),
            usage: shown.usage(),
            view_formats: &target.view_formats,
        });
        // A canvas whose size changed since shows nothing its next frame starts from.
        if missing == target.drawn && target.ages.last_holds() {
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("canvas texture"),
                });
            encoder.copy_texture_to_texture(
                shown.as_image_copy(),
                texture.as_image_copy(),
                shown.size(),
            );
            self.queue.submit([encoder.finish()]);
            target.ages.copied();
        }
        target.textures[missing] = Some((texture, self.next_generation));
        self.next_generation += 1;
        self.textures_made += 1;
    }

    fn insert_surface(
        &mut self,
        surface: u32,
        textures: Vec<Option<wgpu::Texture>>,
        view_formats: Vec<wgpu::TextureFormat>,
        canvas: (u32, u32),
    ) {
        let textures: Vec<Option<(wgpu::Texture, u64)>> = textures
            .into_iter()
            .map(|texture| {
                let texture = texture?;
                let generation = self.next_generation;
                self.next_generation += 1;
                Some((texture, generation))
            })
            .collect();
        let ages = Ages::new(textures.len());
        self.surfaces.insert(
            surface,
            Surface {
                textures,
                resting: resting::Resting::default(),
                canvas,
                view_formats,
                look: looks::Look::default(),
                shown: Vec::new(),
                drawn: 0,
                ages,
                steady: 0,
            },
        );
    }

    /// Shows `surface` as `look` asks: as it is, or drawn at each present into textures of
    /// its own, made here when its look or its textures changed.
    fn look(&mut self, surface: u32, look: looks::Look) {
        // What shows a canvas drawn as its look asks goes with its textures, which it keeps both of.
        if !look.plain() && !self.surfaces.get_mut(&surface).is_some_and(Surface::wake) {
            self.make_missing(surface);
        }
        let Some(target) = self.surfaces.get_mut(&surface) else {
            return;
        };
        let kept =
            target.look == look && (look.plain() || target.shown.len() == target.textures.len());
        if kept {
            return;
        }
        target.look = look;
        let next_generation = &mut self.next_generation;
        target.shown = match look.plain() {
            true => Vec::new(),
            false => target
                .textures
                .iter()
                .flatten()
                .map(|(canvas, _)| {
                    let generation = *next_generation;
                    *next_generation += 1;
                    self.looks.shown(&self.device, canvas, generation)
                })
                .collect(),
        };
    }

    /// Draws what every surface presented since the last call shows, when its look asks, in
    /// one submit.
    fn show_presented(&mut self) {
        if self.looking.is_empty() {
            return;
        }
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("canvas looks"),
            });
        for surface in std::mem::take(&mut self.looking) {
            let Some(target) = self.surfaces.get(&surface) else {
                continue;
            };
            let last = (target.drawn + 1) % target.textures.len();
            if let Some(shown) = target.shown.get(last) {
                self.looks
                    .show(&self.device, &self.shared, &mut encoder, target.look, shown);
            }
        }
        self.queue.submit([encoder.finish()]);
    }

    pub fn detach_surface(&mut self, surface: u32) {
        if self.surfaces.remove(&surface).is_some() {
            self.presented.retain(|presented| *presented != surface);
            self.last_presented.remove(&surface);
            self.released.push(surface);
        }
    }

    /// The surfaces let go of since the last call, by the app or the host, each once.
    pub fn take_released(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.released)
    }

    pub fn surface(&self, surface: u32) -> Option<(&wgpu::Texture, u64)> {
        let (texture, generation) = self.surfaces.get(&surface)?.shown();
        Some((texture, *generation))
    }

    /// What `surface` showed when it was last presented: a surface configured afresh since (a
    /// new size) still shows it until it is presented again.
    pub fn presented_surface(&self, surface: u32) -> Option<&Presentation> {
        self.last_presented.get(&surface)
    }

    /// The surfaces presented since the last call, each as it is now shown.
    pub fn take_presented(&mut self) -> Vec<u32> {
        self.show_presented();
        std::mem::take(&mut self.presented)
    }

    /// Whether `texture` is one a surface's next frame is drawn on.
    pub(crate) fn is_drawn(&self, texture: &wgpu::Texture) -> bool {
        self.surfaces.values().any(|surface| {
            surface.textures[surface.drawn]
                .as_ref()
                .is_some_and(|(drawn, _)| drawn == texture)
        })
    }

    /// How many pixels of its surfaces were painted since the last call: what its presents
    /// changed but for what was only moved there.
    pub fn take_painted(&mut self) -> u64 {
        std::mem::take(&mut self.changed).saturating_sub(std::mem::take(&mut self.moved))
    }

    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }

    pub fn report(&mut self, message: String) {
        if self.error.is_none() && !self.is_lost() {
            self.error = Some(message);
        }
    }

    fn is_lost(&self) -> bool {
        self.settling.is_lost()
    }
}

fn slice(buffer: &wgpu::Buffer, offset: u64, size: Option<u64>) -> Outcome<wgpu::BufferSlice<'_>> {
    let end = match size {
        None => Some(buffer.size()),
        Some(size) => offset.checked_add(size),
    };
    match end {
        Some(end) if offset < end && end <= buffer.size() => Ok(buffer.slice(offset..end)),
        _ => Err(format!(
            "a binding of {offset}..{} is empty or runs past the end of its {}-byte buffer",
            end.map_or_else(|| "overflow".to_owned(), |end| end.to_string()),
            buffer.size()
        )),
    }
}

/// The slice a vertex buffer slot is set to, or `None` to unbind it, which takes no offset or
/// size, as WebGPU's `setVertexBuffer(slot, null)` and wgpu-core say.
fn vertex_slice(
    buffer: Option<&wgpu::Buffer>,
    slot: u32,
    offset: u64,
    size: Option<u64>,
) -> Outcome<Option<wgpu::BufferSlice<'_>>> {
    match (buffer, size) {
        (Some(buffer), _) => slice(buffer, offset, size).map(Some),
        (None, _) if offset != 0 => Err(format!(
            "unbinding the vertex buffer at slot {slot} takes an offset of 0, not {offset}"
        )),
        (None, Some(size)) if size != 0 => Err(format!(
            "unbinding the vertex buffer at slot {slot} takes no size, not {size}"
        )),
        (None, _) => Ok(None),
    }
}

pub(crate) fn caught(popped: impl Future<Output = Option<wgpu::Error>>) -> Option<String> {
    match pin!(popped).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(error) => error.map(|error| error.to_string()),
        Poll::Pending => None,
    }
}
