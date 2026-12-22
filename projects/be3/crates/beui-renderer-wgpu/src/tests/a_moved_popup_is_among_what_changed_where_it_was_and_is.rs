use std::rc::Rc;

use be_lib_layers::{LayerId, Surface};
use be_lib_texture_quad::{Pipelines, Quad, Quads};
use be_lib_window_system::platform::Changed;
use beui_draw::compose::{Placed, layer_of};

use super::*;

/// Shows a texture as an anchored view, a layer the renderer composites, 8 pixels right of the
/// drawing's rect, as a popup reaches past the view that opened it.
struct Shows {
    texture: wgpu::Texture,
    quads: Quads,
    placed: RefCell<Vec<Placed>>,
}

impl Draw for Shows {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
        at: DrawAt,
    ) {
        let left = at.rect[0] + 8.0;
        let quad = Quad {
            rect: [left, at.rect[1], left + 4.0, at.rect[1] + 4.0],
            clip: at.clip,
            ..Quad::default()
        };
        let layer = layer_of(
            &quad,
            (1, 1),
            at.pixels_per_point,
            LayerId(5),
            Surface::Anchored {
                instance: 5,
                surface: 0,
            },
        )
        .expect("the screen shows");
        *self.placed.borrow_mut() = vec![Placed {
            layer,
            texture: Pipelines::of(device, at.renderer).bind(&self.texture),
            opaque: true,
            srgb_encoded: false,
            inline: false,
        }];
        self.quads.prepare(
            &Pipelines::of(device, at.renderer),
            queue,
            at.format,
            [at.screen.x, at.screen.y],
            [],
        );
    }

    fn paint(&self, pass: &mut wgpu::RenderPass<'_>, _at: DrawAt) {
        self.quads.paint(pass);
    }

    fn layers(&self) -> Vec<Placed> {
        self.placed.borrow().clone()
    }
}

/// What a frame changed of a picture handed over is where its layers changed, past the damage of
/// the document that placed them.
#[test]
fn a_moved_popup_is_among_what_changed_where_it_was_and_is() {
    beui_draw::compose::composite_windows();
    let mut gpu = offscreen_gpu();
    let mut target = present::Target::offscreen(&gpu, SIZE, SIZE);
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("popup"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let draw: Rc<dyn Draw> = Rc::new(Shows {
        texture,
        quads: Quads::default(),
        placed: RefCell::new(Vec::new()),
    });
    let drawing = crate::Drawing::erased(draw);
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let at = |left: f32| Rect::from_min_size(pos2(left, 0.0), vec2(4.0, 4.0));
    let mut present = |left: f32, damage: Option<Region>| {
        let output = context.run(|context| context.painter().drawing(at(left), &drawing));
        let mut window = output.main().clone();
        window.changed = true;
        window.damage = damage.unwrap_or(Region::NOTHING);
        target.prepare(&mut gpu, &window, 1.0, Color32::BLACK);
        target.present(&mut gpu, Color32::BLACK);
        target.take_drawn().expect("the frame drew").1
    };
    assert!(matches!(present(0.0, None), Changed::Everything));

    // The view that placed the popup moves: its document damages where its drawing was and is,
    // and the popup, which reaches past it, is drawn again where it was and is.
    let moved = Region::from(at(0.0)).union(at(16.0).into());
    let Changed::Parts(parts) = present(16.0, Some(moved)) else {
        panic!("a frame that changes a part names that part");
    };
    for (x, what) in [
        (8, "where the popup was"),
        (24, "where it is"),
        (16, "and the document's own damage"),
    ] {
        assert!(
            parts.iter().any(|[left, top, width, height]| {
                *left <= x && x + 4 <= left + width && *top == 0 && *height >= 4
            }),
            "{what}: {parts:?}"
        );
    }
}
