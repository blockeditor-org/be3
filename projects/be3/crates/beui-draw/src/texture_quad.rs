use std::cell::RefCell;
use std::rc::Rc;

use be_lib_texture_quad::{Bound, Pipelines, Quad, Quads};

use crate::{Draw, DrawAt};

const KEPT_RENDERERS: usize = 4;

pub struct TextureDraw<K: 'static = ()> {
    texture: Rc<wgpu::Texture>,
    quad: Quad,
    _kept: K,
    bound: RefCell<Option<(u64, Bound)>>,
    quads: Quads,
    /// The surface the host owns that the texture shows, when it is one (`hosted`).
    hosted: Option<u64>,
    placed: RefCell<Vec<crate::compose::Placed>>,
}

impl TextureDraw {
    pub fn new(texture: impl Into<Rc<wgpu::Texture>>) -> Self {
        Self::keeping(texture, ())
    }
}

impl<K: 'static> TextureDraw<K> {
    pub fn keeping(texture: impl Into<Rc<wgpu::Texture>>, kept: K) -> Self {
        Self {
            texture: texture.into(),
            quad: Quad::default(),
            _kept: kept,
            bound: RefCell::new(None),
            quads: Quads::default(),
            hosted: None,
            placed: RefCell::new(Vec::new()),
        }
    }

    pub fn with(mut self, quad: Quad) -> Self {
        self.quad = quad;
        self
    }

    /// Shows the texture as a surface the host owns (`Surface::Host(id)`, such as a program
    /// window): still drawn here, and where the renderer composites, listed as a layer of the
    /// window for damage and input.
    pub fn hosted(mut self, id: u64) -> Self {
        self.hosted = Some(id);
        self
    }
}

impl<K: 'static> Draw for TextureDraw<K> {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
        at: DrawAt,
    ) {
        let pipelines = Pipelines::of(device, at.renderer);
        let mut bound = self.bound.borrow_mut();
        if bound
            .as_ref()
            .is_none_or(|(renderer, _)| *renderer != at.renderer)
        {
            *bound = Some((at.renderer, pipelines.bind(&self.texture)));
        }
        let (_, texture) = bound.as_ref().expect("the texture was just bound");
        let quad = Quad {
            rect: at.rect,
            clip: at.clip,
            ..self.quad
        };
        let mut placed = self.placed.borrow_mut();
        placed.clear();
        if let (true, Some(id)) = (at.composited, self.hosted) {
            let size = (self.texture.width(), self.texture.height());
            let id = be_lib_layers::LayerId(id);
            placed.extend(
                crate::compose::layer_of(
                    &quad,
                    size,
                    at.pixels_per_point,
                    id,
                    be_lib_layers::Surface::Host(id.0),
                )
                .map(|layer| crate::compose::Placed {
                    layer,
                    texture: texture.clone(),
                    opaque: quad.opaque,
                    srgb_encoded: quad.srgb_encoded,
                    inline: true,
                }),
            );
        }
        self.quads.prepare(
            &pipelines,
            queue,
            at.format,
            [at.screen.x, at.screen.y],
            [(texture, quad)],
        );
    }

    fn paint(&self, pass: &mut wgpu::RenderPass<'_>, _at: DrawAt) {
        self.quads.paint(pass);
    }

    fn layers(&self) -> Vec<crate::compose::Placed> {
        self.placed.borrow().clone()
    }
}

/// A white pixel drawn to erase: the hole a surface the host owns shows through. One per
/// renderer, as `Pipelines::of` keeps.
pub struct Hole {
    pub pipelines: Pipelines,
    pub white: Bound,
}

thread_local! {
    static HOLES: RefCell<Vec<(u64, Rc<Hole>)>> = const { RefCell::new(Vec::new()) };
}

impl Hole {
    pub fn of(device: &wgpu::Device, queue: &wgpu::Queue, at: &DrawAt) -> Rc<Self> {
        HOLES.with_borrow_mut(|holes| {
            if let Some((_, hole)) = holes.iter().find(|(id, _)| *id == at.renderer) {
                return hole.clone();
            }
            let hole = Rc::new(Self::new(device, queue));
            if holes.len() == KEPT_RENDERERS {
                holes.remove(0);
            }
            holes.push((at.renderer, hole.clone()));
            hole
        })
    }

    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let size = wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        };
        let white = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("texture quad hole"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            white.as_image_copy(),
            &[255; 4],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            size,
        );
        let pipelines = Pipelines::erasing(device);
        Self {
            white: pipelines.bind(&white),
            pipelines,
        }
    }
}
