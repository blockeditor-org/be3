use std::error::Error;
use std::ffi::CStr;
use std::sync::Arc;

use crate::Renderer;
use crate::Repaint;
use crate::Repainting;
use crate::renderer_info;
use crate::wgpu_color_in;
#[cfg(not(target_arch = "wasm32"))]
use be_lib_window_system::app::Setup;
use be_lib_window_system::platform::{Changed, Lost, WindowHandle};
use beui_core::context::RendererInfo;
use beui_core::frame_output::{Moved, WindowOutput};
use beui_types::Color32;
use beui_types::{Vec2, vec2};

pub trait OpenGpu: Send + Sync {
    fn adapter(&self) -> Result<(wgpu::Instance, Option<wgpu::Adapter>), Box<dyn Error>>;

    fn device(
        &self,
        adapter: &wgpu::Adapter,
        extensions: &[&'static CStr],
        descriptor: &wgpu::DeviceDescriptor<'_>,
    ) -> Result<Option<(wgpu::Device, wgpu::Queue)>, Box<dyn Error>>;

    fn stale(&self) -> bool {
        false
    }
}

#[derive(Clone, Default)]
pub struct OpenDevice {
    pub extensions: &'static [&'static CStr],
    pub gpu: Option<Arc<dyn OpenGpu>>,
}

impl OpenDevice {
    pub fn instance(&self) -> Result<(wgpu::Instance, Option<wgpu::Adapter>), Box<dyn Error>> {
        match &self.gpu {
            Some(gpu) => gpu.adapter(),
            None => Ok((plain_instance(), None)),
        }
    }

    pub fn stale(&self) -> bool {
        self.gpu.as_ref().is_some_and(|gpu| gpu.stale())
    }

    fn open(
        &self,
        adapter: &wgpu::Adapter,
        descriptor: &wgpu::DeviceDescriptor<'_>,
    ) -> Result<Option<(wgpu::Device, wgpu::Queue)>, Box<dyn Error>> {
        let opened = match &self.gpu {
            Some(gpu) => gpu.device(adapter, self.extensions, descriptor)?,
            None => None,
        };
        Ok(opened.or_else(|| open_vulkan_device(adapter, descriptor, self.extensions)))
    }
}

pub fn plain_instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env())
}

// unsafe(ffi)
#[cfg(any(windows, all(unix, not(target_vendor = "apple"))))]
pub fn open_vulkan_device(
    adapter: &wgpu::Adapter,
    descriptor: &wgpu::DeviceDescriptor<'_>,
    extensions: &[&'static CStr],
) -> Option<(wgpu::Device, wgpu::Queue)> {
    if extensions.is_empty() {
        return None;
    }
    let hal = unsafe { adapter.as_hal::<wgpu::hal::api::Vulkan>() }?;
    let capabilities = hal.physical_device_capabilities();
    let extra: Vec<&'static CStr> = extensions
        .iter()
        .copied()
        .filter(|name| capabilities.supports_extension(name))
        .collect();
    let opened = unsafe {
        hal.open_with_callback(
            descriptor.required_features,
            &descriptor.required_limits,
            &descriptor.memory_hints,
            Some(Box::new(move |arguments| {
                for name in extra {
                    if !arguments.extensions.contains(&name) {
                        arguments.extensions.push(name);
                    }
                }
            })),
        )
    }
    .ok()?;
    drop(hal);
    unsafe { adapter.create_device_from_hal(opened, descriptor) }.ok()
}

#[cfg(not(any(windows, all(unix, not(target_vendor = "apple")))))]
pub fn open_vulkan_device(
    _adapter: &wgpu::Adapter,
    _descriptor: &wgpu::DeviceDescriptor<'_>,
    _extensions: &[&'static CStr],
) -> Option<(wgpu::Device, wgpu::Queue)> {
    None
}

pub fn browser_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    adapter.features() & wgpu::Features::all_webgpu_mask()
}

#[derive(Clone)]
pub struct GpuSetup {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
    /// Set once `device` is lost; a renderer made on it is given it (`Resources::new`).
    pub lost: Lost,
}

pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
    pub renderer: Renderer,
    open_device: OpenDevice,
    lost: Lost,
}

struct Opened {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    lost: Lost,
}

impl Opened {
    fn new(adapter: wgpu::Adapter, device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let lost = crate::watch_loss(&device);
        crate::panic_on_errors(&device, &lost);
        Self {
            adapter,
            device,
            queue,
            lost,
        }
    }
}

async fn open(
    instance: &wgpu::Instance,
    adapter: Option<wgpu::Adapter>,
    probe: Option<&wgpu::Surface<'_>>,
    open_device: &OpenDevice,
) -> Result<Opened, Box<dyn Error>> {
    let adapter = match adapter {
        Some(adapter) => adapter,
        None => {
            instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    force_fallback_adapter: false,
                    apply_limit_buckets: false,
                    compatible_surface: probe,
                })
                .await?
        }
    };
    let descriptor = descriptor(&adapter);
    let (device, queue) = match open_device.open(&adapter, &descriptor)? {
        Some(opened) => opened,
        None => adapter.request_device(&descriptor).await?,
    };
    Ok(Opened::new(adapter, device, queue))
}

/// The memory the device takes at a time for what is smaller.
const BLOCK: u64 = 8 << 20;

fn descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        label: Some("beui device"),
        // The host keeps what the driver compiled where the driver does not (be-wasm-host).
        required_features: browser_features(adapter)
            | (adapter.features() & wgpu::Features::PIPELINE_CACHE),
        required_limits: adapter.limits(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        // Blocks of 8 MB, and one of its own for what is larger, as a phone's screenful is: its
        // memory goes back as it is dropped. `MemoryUsage` grows its blocks to 64 MB, and one
        // small buffer keeps a whole one.
        memory_hints: wgpu::MemoryHints::Manual {
            suballocated_device_memory_block_size: BLOCK..BLOCK,
        },
        trace: wgpu::Trace::Off,
    }
}

pub async fn create_offscreen(
    format: wgpu::TextureFormat,
    open_device: OpenDevice,
) -> Result<Gpu, Box<dyn Error>> {
    let (instance, adapter) = open_device.instance()?;
    let opened = open(&instance, adapter, None, &open_device).await?;
    Ok(Gpu::assemble(instance, opened, format, open_device))
}

/// A device on `adapter` to draw pictures on in `format` (`OffscreenSurface::pictured`). It fails
/// where a device with `extensions` cannot be opened: without them no display could show one.
pub fn create_pictured(
    (instance, adapter): (wgpu::Instance, wgpu::Adapter),
    extensions: &'static [&'static CStr],
    format: wgpu::TextureFormat,
) -> Result<Gpu, Box<dyn Error>> {
    let (device, queue) = open_vulkan_device(&adapter, &descriptor(&adapter), extensions)
        .ok_or("a Vulkan device could not be opened with the extensions displays need")?;
    let opened = Opened::new(adapter, device, queue);
    let open_device = OpenDevice {
        extensions,
        gpu: None,
    };
    Ok(Gpu::assemble(instance, opened, format, open_device))
}

pub async fn create_gpu(
    instance: wgpu::Instance,
    adapter: Option<wgpu::Adapter>,
    probe: &wgpu::Surface<'_>,
    open_device: OpenDevice,
) -> Result<Gpu, Box<dyn Error>> {
    let opened = open(&instance, adapter, Some(probe), &open_device).await?;
    let capabilities = probe.get_capabilities(&opened.adapter);
    let format =
        surface_format(&capabilities.formats).ok_or("the adapter does not support this surface")?;
    Ok(Gpu::assemble(instance, opened, format, open_device))
}

impl Gpu {
    fn assemble(
        instance: wgpu::Instance,
        opened: Opened,
        format: wgpu::TextureFormat,
        open_device: OpenDevice,
    ) -> Self {
        let renderer = Renderer::new(&crate::Resources::new(&opened.device, format, &opened.lost));
        Self {
            renderer,
            instance,
            adapter: opened.adapter,
            device: opened.device,
            queue: opened.queue,
            format,
            open_device,
            lost: opened.lost,
        }
    }

    /// This device for another window, drawn by a renderer of its own over the same `Resources`.
    pub fn beside(&self) -> Self {
        let renderer = Renderer::new(self.renderer.resources());
        Self {
            instance: self.instance.clone(),
            adapter: self.adapter.clone(),
            device: self.device.clone(),
            queue: self.queue.clone(),
            format: self.format,
            renderer,
            open_device: self.open_device.clone(),
            lost: self.lost.clone(),
        }
    }

    pub fn lost(&self) -> bool {
        self.lost.is_lost()
    }

    pub fn stale(&self) -> bool {
        self.lost() || self.open_device.stale()
    }

    pub async fn reopen(
        &mut self,
        window: Option<Arc<dyn WindowHandle>>,
    ) -> Result<Option<wgpu::Surface<'static>>, Box<dyn Error>> {
        let (instance, adapter) = match self.open_device.gpu {
            Some(_) => self.open_device.instance()?,
            None => (self.instance.clone(), None),
        };
        let probe = match window {
            Some(window) => Some(instance.create_surface(window)?),
            None => None,
        };
        let opened = open(&instance, adapter, probe.as_ref(), &self.open_device).await?;
        let format = match &probe {
            Some(probe) => surface_format(&probe.get_capabilities(&opened.adapter).formats)
                .ok_or("the adapter does not support this surface")?,
            None => self.format,
        };
        let open_device = std::mem::take(&mut self.open_device);
        *self = Self::assemble(instance, opened, format, open_device);
        Ok(probe)
    }

    pub fn info(&self) -> RendererInfo {
        renderer_info(&self.adapter.get_info(), self.format)
    }

    /// Hands the window's program the device, whose loss then wakes the window: with nothing else
    /// to draw, no frame would come to open another.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn provide(&self, setup: &mut Setup) {
        self.lost.wakes(setup.waker.clone());
        setup.provide(self.setup());
    }

    /// Destroys the device, which is then lost. The poll waits for its last submission, and what
    /// marks it lost is the callback that poll runs, or another thread's poll of it a moment later:
    /// it is lost by the time this returns either way.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn lose(&self) {
        self.device.destroy();
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        self.lost.set();
    }

    pub fn setup(&self) -> GpuSetup {
        GpuSetup {
            device: self.device.clone(),
            queue: self.queue.clone(),
            format: self.format,
            lost: self.lost.clone(),
        }
    }
}

// unsafe(ffi)
/// While a window is resized live, the layer wgpu makes on macOS stretches its last frame to
/// the new size (`kCAGravityResize`, its default) until the next one is drawn. Top left keeps
/// it at the corner as it was, as X11 does (beui-platform-winit's `backdrop.rs`).
#[cfg(target_os = "macos")]
fn keep_last_frame_at_corner(surface: &wgpu::Surface<'_>) {
    // SAFETY: the layer is only read through the guard, and it is not kept past this call.
    let Some(hal) = (unsafe { surface.as_hal::<wgpu::hal::api::Metal>() }) else {
        return;
    };
    let layer = hal.render_layer().lock();
    // SAFETY: a `CALayerContentsGravity` static, valid for the program's life.
    layer.setContentsGravity(unsafe { objc2_quartz_core::kCAGravityTopLeft });
}

#[cfg(not(target_os = "macos"))]
fn keep_last_frame_at_corner(_surface: &wgpu::Surface<'_>) {}

pub fn surface_format(formats: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    let supported = || {
        formats
            .iter()
            .copied()
            .filter(|format| format.required_features().is_empty())
    };
    supported()
        .find(|format| {
            matches!(
                format,
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
            )
        })
        .or_else(|| supported().find(|format| !format.is_srgb()))
        .or_else(|| supported().next())
}

pub enum Presented {
    Done,
    Again,
}

/// How many frames may wait to be shown: one, so what is drawn shows at the next refresh, and
/// reconfiguring the surface for a resize waits for one frame at most.
pub(crate) const FRAME_LATENCY: u32 = 1;

pub struct Target {
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    /// Whether `config` is what a surface of the window said it can do.
    /// wgpu still checks each surface against it as it configures it.
    asked: bool,
    /// Whether the surface has yet to show a frame, though nothing changed since the last one.
    blank: bool,
    prepared_size: Option<(Vec2, f32)>,
    clear_color: Option<Color32>,
    unpainted: Option<Unpainted>,
    retained: Option<Retained>,
    /// The size of the frame presented last. A frame at another size is drawn without a
    /// retained copy, so a resize allocates nothing until the size holds.
    presented_size: Option<(u32, u32)>,
    presented: bool,
    offscreen: bool,
    /// What the last frame presented drew on the retained copy, until it is taken.
    drawn: Option<Changed>,
}

struct Unpainted {
    repaint: Repaint,
    moved: Option<(Moved, f32)>,
    whole: Repaint,
    encoded: bool,
}

struct Retained {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: (u32, u32),
}

impl Target {
    pub fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            surface: None,
            config: wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                width: 0,
                height: 0,
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: FRAME_LATENCY,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                color_space: wgpu::SurfaceColorSpace::Auto,
                view_formats: crate::view_formats(format).to_vec(),
            },
            asked: false,
            blank: false,
            prepared_size: None,
            clear_color: None,
            unpainted: None,
            retained: None,
            presented_size: None,
            presented: false,
            offscreen: false,
            drawn: None,
        }
    }

    pub fn offscreen(gpu: &Gpu, width: u32, height: u32) -> Self {
        let mut target = Self::new(gpu.format);
        target.offscreen = true;
        target.config.usage |= wgpu::TextureUsages::COPY_DST;
        target.config.width = width;
        target.config.height = height;
        target
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn capture(&self, gpu: &Gpu) -> Option<beui_runner::renderer::Capture> {
        let retained = self.retained.as_ref().filter(|_| self.presented)?;
        read_texture(&gpu.device, &gpu.queue, &retained.texture)
    }

    /// The picture as last presented, and where that changed it since this was last asked: none
    /// where nothing did.
    pub fn take_drawn(&mut self) -> Option<(&wgpu::Texture, Changed)> {
        let changed = self.drawn.take()?;
        Some((&self.retained.as_ref()?.texture, changed))
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn attached(&self) -> bool {
        self.surface.is_some() || self.offscreen
    }

    pub fn physical(&self) -> Option<Vec2> {
        if !self.attached() || self.config.width == 0 || self.config.height == 0 {
            return None;
        }
        Some(vec2(self.config.width as f32, self.config.height as f32))
    }

    pub fn attach(
        &mut self,
        gpu: &Gpu,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
    ) -> Result<(), Box<dyn Error>> {
        keep_last_frame_at_corner(&surface);
        // The window's next surface can do what its first could: asking takes as long as a frame.
        if !self.asked {
            let mut config = surface
                .get_default_config(&gpu.adapter, width.max(1), height.max(1))
                .ok_or("the adapter does not support this surface")?;
            config.format = gpu.format;
            config.view_formats = crate::view_formats(gpu.format).to_vec();
            config.present_mode = self.config.present_mode;
            config.desired_maximum_frame_latency = FRAME_LATENCY;
            let capabilities = surface.get_capabilities(&gpu.adapter);
            if capabilities.usages.contains(wgpu::TextureUsages::COPY_DST) {
                config.usage |= wgpu::TextureUsages::COPY_DST;
            }
            self.config = config;
            self.asked = true;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface = Some(surface);
        self.configure(&gpu.device);
        Ok(())
    }

    /// Lets go of the surface, and keeps the frame it showed: the next surface's first frame paints
    /// only what changed since.
    pub fn detach(&mut self) {
        self.surface = None;
        self.blank = true;
    }

    pub fn set_vsync(&mut self, gpu: &Gpu, vsync: bool) {
        self.config.present_mode = match vsync {
            true => wgpu::PresentMode::Fifo,
            false => wgpu::PresentMode::AutoNoVsync,
        };
        self.configure(&gpu.device);
    }

    pub fn resize(&mut self, gpu: &Gpu, width: u32, height: u32) {
        // Configuring a surface waits for the GPU to finish everything queued, and on Vulkan
        // makes a new swapchain: never for a size it already has.
        if (width, height) == (self.config.width, self.config.height) {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.configure(&gpu.device);
    }

    fn configure(&mut self, device: &wgpu::Device) {
        if self.config.width == 0 || self.config.height == 0 {
            return;
        }
        if let Some(surface) = &self.surface {
            surface.configure(device, &self.config);
        }
    }

    fn retain(&mut self, device: &wgpu::Device) {
        if !self.config.usage.contains(wgpu::TextureUsages::COPY_DST) {
            return;
        }
        let size = (self.config.width, self.config.height);
        if self
            .retained
            .as_ref()
            .is_none_or(|retained| retained.size != size)
        {
            // While a window is being resized every frame is at a new size and repainted whole,
            // so the frame draws straight into the swapchain; the copy is made again once a
            // frame is the size of the one before, which note() repaints whole.
            if !self.offscreen
                && self
                    .presented_size
                    .is_some_and(|presented| presented != size)
            {
                self.retained = None;
                return;
            }
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("beui retained frame"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: crate::view_formats(self.config.format),
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.retained = Some(Retained {
                texture,
                view,
                size,
            });
        }
    }

    fn retains(&self) -> bool {
        self.retained
            .as_ref()
            .is_some_and(|retained| retained.size == (self.config.width, self.config.height))
    }

    pub fn note(&mut self, output: &WindowOutput, scale: f32, clear_color: Color32) {
        let physical = vec2(self.config.width as f32, self.config.height as f32);
        let size = (physical, scale);
        let stale = self.prepared_size != Some(size)
            || self.clear_color != Some(clear_color)
            || !self.retains();
        self.clear_color = Some(clear_color);
        if !(output.changed || stale) {
            return;
        }
        self.prepared_size = Some(size);
        let whole = match stale {
            true => Repaint::Everything,
            false => output.repaint(clear_color),
        };
        self.unpainted = Some(match self.unpainted.take() {
            Some(held) => {
                let held = match held.moved {
                    Some(_) => held.whole,
                    None => held.repaint,
                };
                let repaint = held.union(whole);
                Unpainted {
                    repaint,
                    moved: None,
                    whole: repaint,
                    encoded: false,
                }
            }
            None if stale => Unpainted {
                repaint: Repaint::Everything,
                moved: None,
                whole,
                encoded: false,
            },
            None => {
                let (repaint, moved) = output.repaint_moving(clear_color);
                Unpainted {
                    repaint,
                    moved: moved.map(|moved| (moved, scale)),
                    whole,
                    encoded: false,
                }
            }
        });
    }

    pub fn prepare(
        &mut self,
        gpu: &mut Gpu,
        output: &WindowOutput,
        scale: f32,
        clear_color: Color32,
    ) -> bool {
        self.note(output, scale, clear_color);
        let Some(unpainted) = &mut self.unpainted else {
            return self.blank;
        };
        if !unpainted.encoded {
            let physical = vec2(self.config.width as f32, self.config.height as f32);
            gpu.renderer.prepare(
                &gpu.queue,
                output,
                physical,
                scale,
                unpainted.repaint,
            );
            unpainted.encoded = true;
        }
        true
    }

    pub fn present(&mut self, gpu: &mut Gpu, background: Color32) -> Presented {
        if gpu.lost() {
            return Presented::Again;
        }
        if self.config.width == 0 || self.config.height == 0 {
            return Presented::Done;
        }
        let frame = match &self.surface {
            Some(surface) => match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame)
                | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    surface.configure(&gpu.device, &self.config);
                    return Presented::Again;
                }
                _ => return Presented::Done,
            },
            None if self.offscreen => None,
            None => return Presented::Done,
        };
        let view = frame.as_ref().map(|frame| {
            frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default())
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("beui encoder"),
            });
        let clear = wgpu_color_in(self.config.format, background);
        self.retain(&gpu.device);
        let (pending, moved) = match self.unpainted.take_if(|unpainted| unpainted.encoded) {
            Some(unpainted) => (Some(unpainted.repaint), unpainted.moved),
            None => (None, None),
        };
        let size = (self.config.width, self.config.height);
        let retained = self.retained.as_ref();
        let mut landed = None;
        if let (Some((moved, scale)), Some(retained), Some(Repaint::Region { .. })) =
            (moved, retained, pending)
        {
            landed = gpu
                .renderer
                .shift(&gpu.device, &mut encoder, &retained.texture, moved, scale);
        }
        self.drawn = pending.and_then(|pending| match (pending, gpu.renderer.scissors()) {
            // What the copy moved changed where it landed too.
            (Repaint::Region { .. }, Some(parts)) => {
                let parts = apart(parts.iter().copied().chain(landed));
                (!parts.is_empty()).then_some(Changed::Parts(parts))
            }
            _ => Some(Changed::Everything),
        });
        let (target, load) = match retained {
            Some(retained) => (
                &retained.view,
                match pending {
                    Some(Repaint::Region { .. }) => wgpu::LoadOp::Load,
                    _ => wgpu::LoadOp::Clear(clear),
                },
            ),
            None => match &view {
                Some(view) => (view, wgpu::LoadOp::Clear(clear)),
                None => return Presented::Done,
            },
        };
        if pending.is_some() || retained.is_none() {
            gpu.renderer
                .render(&gpu.device, &gpu.queue, &mut encoder, target, size, load);
        }
        if let (Some(retained), Some(frame)) = (retained, &frame) {
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &retained.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &frame.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: retained.size.0,
                    height: retained.size.1,
                    depth_or_array_layers: 1,
                },
            );
        }
        gpu.queue.submit(Some(encoder.finish()));
        if let Some(frame) = frame {
            gpu.queue.present(frame);
        }
        self.blank = false;
        self.presented_size = Some(size);
        self.presented = true;
        match gpu.lost() {
            true => Presented::Again,
            false => Presented::Done,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn read_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Option<beui_runner::renderer::Capture> {
    let pixels = be_lib_texture_readback::read(
        device,
        queue,
        texture,
        be_lib_texture_readback::Alpha::Opaque,
    )?;
    Some(beui_runner::renderer::Capture {
        width: pixels.width,
        height: pixels.height,
        rgba: pixels.rgba,
    })
}

/// `parts` with the empty ones left out and those that overlap made one.
fn apart(parts: impl Iterator<Item = [u32; 4]>) -> Vec<[u32; 4]> {
    let mut apart: Vec<[u32; 4]> = Vec::new();
    for mut part in parts.filter(|[.., width, height]| *width > 0 && *height > 0) {
        // One grown over another may reach a third.
        while let Some(index) = apart.iter().position(|held| overlap(*held, part)) {
            part = around(apart.swap_remove(index), part);
        }
        apart.push(part);
    }
    apart
}

fn overlap(one: [u32; 4], other: [u32; 4]) -> bool {
    let along = |axis: usize| {
        one[axis] < other[axis] + other[axis + 2] && other[axis] < one[axis] + one[axis + 2]
    };
    along(0) && along(1)
}

fn around(one: [u32; 4], other: [u32; 4]) -> [u32; 4] {
    let from = |axis: usize| one[axis].min(other[axis]);
    let to = |axis: usize| (one[axis] + one[axis + 2]).max(other[axis] + other[axis + 2]);
    [from(0), from(1), to(0) - from(0), to(1) - from(1)]
}
