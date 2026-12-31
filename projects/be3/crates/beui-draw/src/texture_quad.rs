use std::cell::RefCell;
use std::rc::Rc;

use be_lib_texture_quad::{Bound, Pipelines, Quad, Quads};

use crate::{Draw, DrawAt};

pub struct TextureDraw<K: 'static = ()> {
    texture: Rc<wgpu::Texture>,
    quad: Quad,
    radius: f32,
    _kept: K,
    bound: RefCell<Option<(u64, Bound)>>,
    quads: Quads,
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
            radius: 0.0,
            _kept: kept,
            bound: RefCell::new(None),
            quads: Quads::default(),
        }
    }

    pub fn with(mut self, quad: Quad) -> Self {
        self.quad = quad;
        self
    }

    /// Rounds its corners by `radius`, in points.
    pub fn rounded(mut self, radius: f32) -> Self {
        self.radius = radius;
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
            corner_radii: [self.radius * at.pixels_per_point; 4],
            ..self.quad
        };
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
}
