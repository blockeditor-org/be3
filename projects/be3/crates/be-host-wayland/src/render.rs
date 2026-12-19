use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use be_lib_window_system::app::Waker;
use beui::Rect;
use beui::native::painting::{
    Content, Fade, Frame, Painting, Paints, Pixels, Primitive, Triangle, Vertex as PaintVertex,
};
use beui::native::texture_quad::{Bound, Pipelines, Quad, Quads};
use beui::native::{Draw, DrawAt, Drawing};
use smithay::backend::allocator::dmabuf::{Dmabuf, WeakDmabuf};
use smithay::backend::renderer::utils::{Buffer, with_renderer_surface_state};
use smithay::reexports::wayland_server::Resource;
use smithay::reexports::wayland_server::protocol::wl_shm;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::wayland::dmabuf::get_dmabuf;
use smithay::wayland::shm::with_buffer_contents;

use smithay::utils::{Logical, Rectangle, Size};

use crate::state::Layer;
use be_lib_dmabuf::{Usage, Vulkan};

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    srgb: bool,
    vulkan: Option<Vulkan>,
    quads: Pipelines,
}

impl Gpu {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let vulkan = Vulkan::of(&device);
        Self {
            quads: Pipelines::new(&device),
            device,
            queue,
            srgb: format.is_srgb(),
            vulkan,
        }
    }
}

pub struct SurfaceTexture {
    texture: wgpu::Texture,
    bound: Bound,
    opaque: bool,
}

impl SurfaceTexture {
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    pub fn opaque(&self) -> bool {
        self.opaque
    }
}

#[derive(Clone)]
pub struct Current {
    pub texture: Rc<SurfaceTexture>,
    pub buffer: Option<Buffer>,
}

#[derive(Default)]
pub struct Textures {
    gpu: Option<Rc<Gpu>>,
    surfaces: HashMap<WlSurface, Current>,
    dmabufs: HashMap<WeakDmabuf, Rc<SurfaceTexture>>,
    written: bool,
}

impl Textures {
    pub fn set_gpu(&mut self, gpu: Gpu) {
        self.gpu = Some(Rc::new(gpu));
        self.surfaces.clear();
        self.dmabufs.clear();
    }

    pub fn gpu(&self) -> Option<Rc<Gpu>> {
        self.gpu.clone()
    }

    pub fn get(&self, surface: &WlSurface) -> Option<Current> {
        self.surfaces.get(surface).cloned()
    }

    pub fn submit(&mut self) {
        if !std::mem::take(&mut self.written) {
            return;
        }
        if let Some(gpu) = &self.gpu {
            gpu.queue.submit([]);
        }
    }

    pub fn prune(&mut self) {
        self.surfaces.retain(|surface, _| surface.is_alive());
        self.dmabufs.retain(|dmabuf, _| !dmabuf.is_gone());
    }

    pub fn dmabuf_formats(
        &self,
    ) -> Option<(Vec<smithay::backend::allocator::Format>, Option<u64>)> {
        let vulkan = self.gpu.as_ref()?.vulkan.as_ref()?;
        Some((vulkan.formats(Usage::Sample), vulkan.render_node()))
    }

    pub fn import(&mut self, dmabuf: &Dmabuf) -> Option<Rc<SurfaceTexture>> {
        if let Some(texture) = self.dmabufs.get(&dmabuf.weak()) {
            return Some(texture.clone());
        }
        let gpu = self.gpu.clone()?;
        let vulkan = gpu.vulkan.as_ref()?;
        let imported = vulkan
            .import(&gpu.device, dmabuf, gpu.srgb, Usage::Sample)
            .inspect_err(|error| eprintln!("be-wayland: a client buffer did not import: {error}"))
            .ok()?;
        let texture = Rc::new(gpu.bind(imported.texture, imported.opaque));
        self.dmabufs.insert(dmabuf.weak(), texture.clone());
        Some(texture)
    }

    pub fn upload(&mut self, surface: &WlSurface) {
        let Some(gpu) = self.gpu.clone() else {
            return;
        };
        let buffer =
            with_renderer_surface_state(surface, |state| state.buffer().cloned()).flatten();
        let Some(buffer) = buffer else {
            self.surfaces.remove(surface);
            return;
        };
        if let Ok(dmabuf) = get_dmabuf(&buffer).cloned() {
            match self.import(&dmabuf) {
                Some(texture) => {
                    self.surfaces.insert(
                        surface.clone(),
                        Current {
                            texture,
                            buffer: Some(buffer),
                        },
                    );
                }
                None => {
                    self.surfaces.remove(surface);
                }
            }
            return;
        }
        let previous = self
            .surfaces
            .get(surface)
            .filter(|current| current.buffer.is_none())
            .map(|current| current.texture.clone());
        if let Some((rgba, opaque)) = crate::single_pixel::color(&buffer) {
            let format = match gpu.srgb {
                true => wgpu::TextureFormat::Rgba8UnormSrgb,
                false => wgpu::TextureFormat::Rgba8Unorm,
            };
            let size = wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            };
            let texture = previous
                .filter(|texture| {
                    texture.texture.size() == size
                        && texture.texture.format() == format
                        && texture.opaque == opaque
                })
                .unwrap_or_else(|| Rc::new(gpu.texture(size, format, opaque)));
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4),
                    rows_per_image: Some(1),
                },
                size,
            );
            self.written = true;
            self.surfaces.insert(
                surface.clone(),
                Current {
                    texture,
                    buffer: None,
                },
            );
            return;
        }
        let uploaded = with_buffer_contents(&buffer, |pointer, length, data| {
            let (format, opaque) = match (data.format, gpu.srgb) {
                (wl_shm::Format::Argb8888, true) => (wgpu::TextureFormat::Bgra8UnormSrgb, false),
                (wl_shm::Format::Argb8888, false) => (wgpu::TextureFormat::Bgra8Unorm, false),
                (wl_shm::Format::Xrgb8888, true) => (wgpu::TextureFormat::Bgra8UnormSrgb, true),
                (wl_shm::Format::Xrgb8888, false) => (wgpu::TextureFormat::Bgra8Unorm, true),
                (wl_shm::Format::Abgr8888, true) => (wgpu::TextureFormat::Rgba8UnormSrgb, false),
                (wl_shm::Format::Abgr8888, false) => (wgpu::TextureFormat::Rgba8Unorm, false),
                (wl_shm::Format::Xbgr8888, true) => (wgpu::TextureFormat::Rgba8UnormSrgb, true),
                (wl_shm::Format::Xbgr8888, false) => (wgpu::TextureFormat::Rgba8Unorm, true),
                _ => return None,
            };
            let (width, height) = (data.width.max(1) as u32, data.height.max(1) as u32);
            let offset = data.offset.max(0) as usize;
            let needed = data.stride as usize * (height as usize - 1) + width as usize * 4;
            if data.stride < data.width * 4 || offset + needed > length {
                return None;
            }
            // unsafe(ffi)
            let bytes = unsafe { std::slice::from_raw_parts(pointer.add(offset), needed) };
            let size = wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            };
            let reused = previous.filter(|texture| {
                texture.texture.size() == size
                    && texture.texture.format() == format
                    && texture.opaque == opaque
            });
            let texture = match reused {
                Some(texture) => texture,
                None => Rc::new(gpu.texture(size, format, opaque)),
            };
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(data.stride as u32),
                    rows_per_image: Some(height),
                },
                size,
            );
            Some(texture)
        });
        self.written = true;
        match uploaded.ok().flatten() {
            Some(texture) => {
                self.surfaces.insert(
                    surface.clone(),
                    Current {
                        texture,
                        buffer: None,
                    },
                );
            }
            None => {
                self.surfaces.remove(surface);
            }
        }
    }
}

impl Gpu {
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn vulkan(&self) -> Option<&Vulkan> {
        self.vulkan.as_ref()
    }

    fn texture(
        &self,
        size: wgpu::Extent3d,
        format: wgpu::TextureFormat,
        opaque: bool,
    ) -> SurfaceTexture {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("client surface"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.bind(texture, opaque)
    }

    fn bind(&self, texture: wgpu::Texture, opaque: bool) -> SurfaceTexture {
        SurfaceTexture {
            bound: self.quads.bind(&texture),
            texture,
            opaque,
        }
    }
}

/// What a window shows, or its popups: each of its surfaces' textures where it is in the
/// window, bottom first, with the buffers they came from, held until the gpu is done with them.
/// Its `WindowDraw` draws it in the window's view; a host that composites the window itself
/// (be-host's `RootShell`) draws it from the window store (`Windows::picture`), and says once
/// it did (`painted`), as the drawing says it, which the program's frame callbacks wait for.
pub struct WindowPicture {
    gpu: Rc<Gpu>,
    layers: Vec<(Rc<SurfaceTexture>, Layer)>,
    buffers: Vec<Buffer>,
    painted: Rc<Cell<bool>>,
    waker: Option<Waker>,
}

/// One of a window's surfaces as it shows (`WindowPicture::surfaces`): its texture, where it is
/// in the window's logical pixels, and the part of the texture shown there.
pub struct ShownSurface<'a> {
    pub texture: &'a wgpu::Texture,
    pub opaque: bool,
    pub rect: Rect,
    /// The part of the texture shown, from 0 to 1 across and down.
    pub uv: Rect,
    pub alpha: f32,
    /// Whether it is one of the window's popups' (or theirs), not the window's own.
    pub popup: bool,
}

impl WindowPicture {
    pub fn new(
        gpu: Rc<Gpu>,
        layers: Vec<(Current, Layer)>,
        painted: Rc<Cell<bool>>,
        waker: Option<Waker>,
    ) -> Self {
        let buffers = layers
            .iter()
            .filter_map(|(current, _)| current.buffer.clone())
            .collect();
        let layers = layers
            .into_iter()
            .map(|(current, layer)| (current.texture, layer))
            .collect();
        Self {
            gpu,
            layers,
            buffers,
            painted,
            waker,
        }
    }

    /// Its surfaces with something to show, bottom first.
    pub fn surfaces(&self) -> impl Iterator<Item = ShownSurface<'_>> {
        self.shown().map(|(_, _, surface)| surface)
    }

    /// `surfaces`, each with its texture and layer, which its drawing draws from.
    fn shown(&self) -> impl Iterator<Item = (&Rc<SurfaceTexture>, &Layer, ShownSurface<'_>)> {
        self.layers
            .iter()
            .filter(|(_, layer)| layer.buffer.w > 0.0 && layer.buffer.h > 0.0)
            .map(|(texture, layer)| {
                let (rect, uv) = geometry(layer.rect, layer.source, layer.buffer);
                let surface = ShownSurface {
                    texture: &texture.texture,
                    opaque: texture.opaque,
                    rect,
                    uv,
                    alpha: layer.alpha,
                    popup: layer.popup,
                };
                (texture, layer, surface)
            })
    }

    /// The pixels of `texture`, one of its surfaces', for a painting: none for one the gpu
    /// cannot copy from.
    pub fn pixels(&self, texture: &wgpu::Texture) -> Option<Pixels> {
        if !texture.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            return None;
        }
        let capture = beui_host::native::read_texture(&self.gpu.device, &self.gpu.queue, texture)?;
        Some(Pixels {
            size: [capture.width, capture.height],
            rgba: capture.rgba.as_chunks::<4>().0.to_vec(),
        })
    }

    /// It was drawn: the program hears so with its next frame callbacks.
    pub fn painted(&self) {
        self.painted.set(true);
        if let Some(waker) = &self.waker {
            waker.wake();
        }
    }
}

impl Drop for WindowPicture {
    fn drop(&mut self) {
        let buffers = std::mem::take(&mut self.buffers);
        if !buffers.is_empty() {
            self.gpu.queue.on_submitted_work_done(move || drop(buffers));
        }
    }
}

pub struct WindowDraw {
    picture: Rc<WindowPicture>,
    quads: Quads,
    /// Its surfaces as layers of the window (`Surface::Host`), where its renderer composites.
    placed: std::cell::RefCell<Vec<beui::native::compose::Placed>>,
}

impl WindowDraw {
    pub fn drawing(picture: Rc<WindowPicture>) -> Drawing {
        beui::native::painted_drawing(Self {
            picture,
            quads: Quads::default(),
            placed: std::cell::RefCell::new(Vec::new()),
        })
    }
}

/// Where a surface shows in its window's logical pixels, `rect`, and the part of its buffer
/// shown there, from 0 to 1 across and down: what its drawing and a host compositing its window
/// itself both draw (`WindowPicture::surfaces`).
fn geometry(
    rect: Rectangle<f64, Logical>,
    source: Rectangle<f64, Logical>,
    buffer: Size<f64, Logical>,
) -> (Rect, Rect) {
    let (width, height) = (
        buffer.w.max(f64::MIN_POSITIVE),
        buffer.h.max(f64::MIN_POSITIVE),
    );
    (
        Rect::from_min_size(
            beui::pos2(rect.loc.x as f32, rect.loc.y as f32),
            beui::vec2(rect.size.w as f32, rect.size.h as f32),
        ),
        Rect::from_min_max(
            beui::pos2(
                (source.loc.x / width) as f32,
                (source.loc.y / height) as f32,
            ),
            beui::pos2(
                ((source.loc.x + source.size.w) / width) as f32,
                ((source.loc.y + source.size.h) / height) as f32,
            ),
        ),
    )
}

/// The quad drawing a surface where `at` draws its window, its edges on whole pixels.
fn place(
    rect: Rectangle<f64, Logical>,
    source: Rectangle<f64, Logical>,
    buffer: Size<f64, Logical>,
    at: &DrawAt,
) -> Quad {
    let (rect, uv) = geometry(rect, source, buffer);
    let scale = at.pixels_per_point;
    let left = (at.rect[0] + rect.min.x * scale).round();
    let top = (at.rect[1] + rect.min.y * scale).round();
    Quad {
        rect: [
            left,
            top,
            left + (rect.width() * scale).round(),
            top + (rect.height() * scale).round(),
        ],
        uv: [uv.min.x, uv.min.y, uv.max.x, uv.max.y],
        clip: [
            at.clip[0].max(at.rect[0]),
            at.clip[1].max(at.rect[1]),
            at.clip[2].min(at.rect[2]),
            at.clip[3].min(at.rect[3]),
        ],
        ..Quad::default()
    }
}

impl Draw for WindowDraw {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
        at: DrawAt,
    ) {
        let quads: Vec<_> = self
            .picture
            .shown()
            .map(|(texture, layer, surface)| {
                let quad = Quad {
                    opaque: surface.opaque,
                    opacity: surface.alpha,
                    ..place(layer.rect, layer.source, layer.buffer, &at)
                };
                (texture, layer, quad)
            })
            .collect();
        // A program window is a surface the host owns, drawn here so it blends over the host's
        // UI (client shadows, translucent terminals); where the renderer composites, each of
        // its surfaces is also listed as a layer for damage and input.
        let mut placed = self.placed.borrow_mut();
        placed.clear();
        if at.composited {
            for (texture, layer, quad) in &quads {
                let id = std::hash::BuildHasher::hash_one(
                    &be_lib_stable_hash::State::default(),
                    layer.surface.id(),
                );
                let size = texture.texture.size();
                placed.extend(
                    beui::native::compose::layer_of(
                        quad,
                        (size.width, size.height),
                        at.pixels_per_point,
                        be_lib_layers::LayerId(id),
                        be_lib_layers::Surface::Host(id),
                    )
                    .map(|layer| beui::native::compose::Placed {
                        layer,
                        texture: texture.bound.clone(),
                        opaque: texture.opaque,
                        srgb_encoded: quad.srgb_encoded,
                        inline: true,
                    }),
                );
            }
        }
        self.quads.prepare(
            &self.picture.gpu.quads,
            queue,
            at.format,
            [at.screen.x, at.screen.y],
            quads
                .iter()
                .map(|(texture, _, quad)| (&texture.bound, *quad)),
        );
    }

    fn layers(&self) -> Vec<beui::native::compose::Placed> {
        self.placed.borrow().clone()
    }

    fn paint(&self, pass: &mut wgpu::RenderPass<'_>, _at: DrawAt) {
        self.quads.paint(pass);
        self.picture.painted();
    }
}

impl Paints for WindowDraw {
    fn painting(&self, rect: Rect) -> Option<Painting> {
        let mut textures = BTreeMap::new();
        let mut primitives = Vec::new();
        for (texture, _, surface) in self.picture.shown() {
            let Some(pixels) = self.picture.pixels(&texture.texture) else {
                continue;
            };
            let key = std::ptr::from_ref(texture.as_ref()) as u64;
            textures.insert(key, pixels);
            let left = rect.min.x + surface.rect.min.x;
            let top = rect.min.y + surface.rect.min.y;
            let right = left + surface.rect.width();
            let bottom = top + surface.rect.height();
            let (u0, v0, u1, v1) = (
                surface.uv.min.x,
                surface.uv.min.y,
                surface.uv.max.x,
                surface.uv.max.y,
            );
            let alpha = (surface.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
            let corner = |x: f32, y: f32, u: f32, v: f32| PaintVertex {
                pos: [x, y],
                uv: [u, v],
                color: [255, 255, 255, alpha],
            };
            let (a, b, c, d) = (
                corner(left, top, u0, v0),
                corner(right, top, u1, v0),
                corner(right, bottom, u1, v1),
                corner(left, bottom, u0, v1),
            );
            primitives.push(Primitive {
                clip: [rect.min.x, rect.min.y, rect.max.x, rect.max.y],
                fade: Fade::NONE,
                rounds: Vec::new(),
                content: Content::Mesh(vec![
                    Triangle {
                        texture: key,
                        corners: [a, b, c],
                    },
                    Triangle {
                        texture: key,
                        corners: [a, c, d],
                    },
                ]),
            });
        }
        Some(Painting {
            frame: Frame {
                size: [1, 1],
                pixels_per_point: 1.0,
                background: [0; 4],
                primitives,
            },
            textures,
        })
    }
}

#[cfg(test)]
mod tests;

pub fn pixels(surface: &WlSurface) -> Option<beui::Image> {
    let buffer = with_renderer_surface_state(surface, |state| state.buffer().cloned()).flatten()?;
    if let Some((rgba, _)) = crate::single_pixel::color(&buffer) {
        return Some(beui::Image::from_rgba(1, 1, unpremultiplied(rgba).to_vec()));
    }
    with_buffer_contents(&buffer, |pointer, length, data| {
        let order: fn([u8; 4]) -> [u8; 4] = match data.format {
            wl_shm::Format::Argb8888 => |[b, g, r, a]| [r, g, b, a],
            wl_shm::Format::Xrgb8888 => |[b, g, r, _]| [r, g, b, 255],
            wl_shm::Format::Abgr8888 => |rgba| rgba,
            wl_shm::Format::Xbgr8888 => |[r, g, b, _]| [r, g, b, 255],
            _ => return None,
        };
        let (width, height) = (data.width.max(1) as usize, data.height.max(1) as usize);
        let (offset, stride) = (data.offset.max(0) as usize, data.stride.max(0) as usize);
        if stride < width * 4 || offset + stride * (height - 1) + width * 4 > length {
            return None;
        }
        // unsafe(ffi)
        let bytes = unsafe { std::slice::from_raw_parts(pointer.add(offset), length - offset) };
        let mut rgba = Vec::with_capacity(width * height * 4);
        for row in bytes.chunks(stride).take(height) {
            for pixel in row[..width * 4].as_chunks::<4>().0 {
                let pixel = order([pixel[0], pixel[1], pixel[2], pixel[3]]);
                rgba.extend_from_slice(&unpremultiplied(pixel));
            }
        }
        Some(beui::Image::from_rgba(width as u32, height as u32, rgba))
    })
    .ok()
    .flatten()
}

fn unpremultiplied([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    if a == 0 || a == 255 {
        return [r, g, b, a];
    }
    let channel =
        |value: u8| ((u32::from(value) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
    [channel(r), channel(g), channel(b), a]
}
