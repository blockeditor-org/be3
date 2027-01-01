use be_lib_glass::{GlassLook, NAME};
use be_lib_layers::{Affine, Layer, LayerId, LayerInput, LayerList, Surface, WindowLayers};
use be_lib_ui_types::effect::{EffectPane, EffectSlab};
use be_lib_window_system::platform::Surface as WindowSurface;
use be_wasm_host::PresentedTexture;
use beui::color::Color32;
use beui::{Pos2, Rect, pos2, vec2};
use beui_renderer_wgpu::offscreen::OffscreenSurface;
use beui_renderer_wgpu::present::{GpuSetup, OpenDevice};
use beui_runner::renderer::Renderer as _;

use crate::root::window::{Shown, Surfaces};

const BACKGROUND: Color32 = Color32::from_rgb(12, 14, 20);

/// The theme's own (beui-components-styled, material.rs).
const THEMES_FROST: f32 = 0.16;

/// Numbers that look random, the same on each run.
struct Random(u64);

impl Random {
    fn below(&mut self, end: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as u32 % end
    }
}

/// A surface an app or the root presents, on two textures in turn, with the pixels it shows.
pub(super) struct Presents {
    size: (u32, u32),
    textures: [wgpu::Texture; 2],
    pixels: Vec<u8>,
    serial: u64,
    changed: Option<[u32; 4]>,
}

impl Presents {
    pub(super) fn new(gpu: &GpuSetup, size: (u32, u32)) -> Self {
        let textures = std::array::from_fn(|_| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("a surface presented"),
                size: extent(size),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        });
        let mut surface = Self {
            size,
            textures,
            pixels: vec![0; (size.0 * size.1 * 4) as usize],
            serial: 0,
            changed: None,
        };
        surface.present(gpu, [0, 0, size.0, size.1], [30, 90, 60, 255]);
        surface.changed = None;
        surface
    }

    /// Presents it with `rect` in `color`, premultiplied, striped so that a pixel off shows.
    pub(super) fn present(&mut self, gpu: &GpuSetup, rect: [u32; 4], color: [u8; 4]) {
        let [left, top, width, height] = rect;
        for y in top..top + height {
            for x in left..left + width {
                let at = ((y * self.size.0 + x) * 4) as usize;
                let shade = |channel: u8| {
                    if (x + y) % 3 == 0 {
                        channel / 2
                    } else {
                        channel
                    }
                };
                let [red, green, blue, alpha] = color;
                self.pixels[at..at + 4].copy_from_slice(&[
                    shade(red),
                    shade(green),
                    shade(blue),
                    alpha,
                ]);
            }
        }
        self.textures.swap(0, 1);
        self.serial += 1;
        self.changed = Some(rect);
        gpu.queue.write_texture(
            self.textures[0].as_image_copy(),
            &self.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.size.0 * 4),
                rows_per_image: Some(self.size.1),
            },
            extent(self.size),
        );
    }

    fn present_part(&mut self, gpu: &GpuSetup, random: &mut Random) {
        let (left, top) = (random.below(self.size.0 - 4), random.below(self.size.1 - 4));
        let width = 1 + random.below((self.size.0 - left).min(60));
        let height = 1 + random.below((self.size.1 - top).min(40));
        let alpha = [255, 255, 130, 0][random.below(4) as usize];
        let color = |random: &mut Random| random.below(alpha + 1) as u8;
        let color = [color(random), color(random), color(random), alpha as u8];
        self.present(gpu, [left, top, width, height], color);
    }

    pub(super) fn shown(&self) -> Shown {
        Shown::Texture(PresentedTexture {
            surface: 0,
            texture: self.textures[0].clone(),
            generation: 0,
            size: self.size,
            serial: self.serial,
            previous: (self.serial > 1).then(|| self.serial - 1),
            changed: self.changed.map(|[x, y, width, height]| {
                vec![be_wasm_gpu_host::CanvasRect {
                    x,
                    y,
                    width,
                    height,
                }]
            }),
        })
    }
}

fn extent((width, height): (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// The layer showing the surface `index` with its top left at `at`, in the window's points.
pub(super) fn layer(index: u32, surface: &Presents, at: Pos2, scale: f32) -> Layer {
    Layer {
        id: LayerId(u64::from(index)),
        surface: Surface::Root(index),
        size: surface.size,
        transform: Affine {
            xx: scale,
            yy: scale,
            x: at.x,
            y: at.y,
            ..Affine::IDENTITY
        },
        clip: Rect::from_min_size(
            Pos2::ZERO,
            vec2(surface.size.0 as f32, surface.size.1 as f32),
        ),
        corner_radii: [0.0; 4],
        opacity: 1.0,
        fill: None,
        effect: None,
        shown: true,
        held: false,
        keeps_finger: false,
        input: LayerInput::default(),
    }
}

/// A pane of glass anywhere on the root's own surface, in its pixels.
fn pane(random: &mut Random, (width, height): (u32, u32)) -> EffectPane {
    let at = pos2(
        random.below(width - 60) as f32,
        random.below(height - 60) as f32,
    );
    let size = vec2(
        20.0 + random.below(60) as f32,
        16.0 + random.below(80) as f32,
    );
    let look = GlassLook {
        plate: (random.below(2) == 0).then_some([200, 90, 30]),
        frost: [0.0, 0.085, THEMES_FROST][random.below(3) as usize],
        ..GlassLook::CLEAR
    };
    EffectPane {
        rect: Rect::from_min_size(at, size),
        radii: [random.below(12) as f32; 4],
        fill: [200, 90, 30, 255],
        params: look.params(),
    }
}

/// `layer` turned by a few degrees around where it is.
fn turn(layer: &mut Layer) {
    let (sin, cos) = 0.05_f32.sin_cos();
    let scale = layer.transform.across().length();
    let place = (layer.transform.x, layer.transform.y);
    layer.transform = Affine {
        xx: cos * scale,
        xy: -sin * scale,
        yx: sin * scale,
        yy: cos * scale,
        x: place.0,
        y: place.1,
    };
}

fn no_slab() -> EffectSlab {
    EffectSlab {
        effect: NAME.to_owned(),
        panes: Vec::new(),
    }
}

#[test]
fn what_the_root_window_repaints_is_what_it_shows_drawn_whole() {
    // A phone's scale.
    repaints((160, 240), 2.625, false);
    // Larger than glass shows what is behind it from one side to the other.
    repaints((480, 400), 1.0, true);
    repaints((960, 800), 2.625, true);
}

/// Repaints a window of `pixels` at `scale` that changes over and over, with `glass` under the
/// root's own surface or not.
fn repaints(pixels: (u32, u32), scale: f32, glass: bool) {
    let mut window = beui_host_window::block_on(OffscreenSurface::new(
        pixels.0,
        pixels.1,
        OpenDevice::default(),
    ))
    .expect("a GPU draws the window");
    let gpu = window.setup();
    let (mut document, mut surfaces) = Surfaces::document(false, Some([12, 14, 20, 255]));
    // The same layers in a window that keeps nothing of its frames.
    let (mut anew, mut unkept) = Surfaces::document(false, Some([12, 14, 20, 255]));
    let mut setup =
        be_lib_window_system::app::Setup::new(be_lib_window_system::app::Waker::new(|| {}));
    window.provide(&mut setup);
    let display = be_wasm_host::Display::pending();
    display.connect(gpu.device.clone(), gpu.queue.clone());
    surfaces.connect(&setup, &display);
    unkept.connect(&setup, &display);
    let [context, beside] = std::array::from_fn(|_| {
        let context = beui_host::native::context();
        context.set_pixels_per_point(scale);
        context
    });
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(pixels.0 as f32, pixels.1 as f32) / scale);
    let mut random = Random(0x51ed_270b);
    // An app's screen, the header over it, a second app's small view and the root's own surface.
    let mut presented = [
        (pixels.0 - 10, pixels.1 - 10),
        (pixels.0, 41),
        (60, 50),
        pixels,
    ]
    .map(|size| Presents::new(&gpu, size));
    presented[3].present(&gpu, [0, 0, pixels.0, pixels.1], [0; 4]);
    let mut layers: Vec<Layer> = presented
        .iter()
        .enumerate()
        .map(|(index, surface)| layer(index as u32, surface, pos2(0.0, 0.0), scale.recip()))
        .collect();
    let mut panes: Vec<EffectPane> = (0..6).map(|_| pane(&mut random, pixels)).collect();
    // Which of the first three surfaces, and which slabs, are there.
    let (mut open, mut laid) = ([true; 3], [true; 2]);
    // The first three surfaces from the bottom up, and which slabs are turned, so not glass.
    let (mut order, mut turned) = ([0, 1, 2], [false; 2]);
    let steps = 300;
    let mut wrong = Vec::new();
    let mut partly = 0;
    for step in 0..steps {
        let mut done = Vec::new();
        // Half the time what lies on the glass is scrolled, as the rows of a sheet are, or the glass
        // moves with it, as a sheet between its stops does, and the page under it changes now and
        // then.
        let scrolled = glass && step / 10 % 2 == 1;
        if scrolled {
            (laid[1], turned[1]) = (true, false);
            if step % 80 == 10 {
                let rows = [20, step as u32 % 10 * 3, pixels.0 - 60, pixels.1 - 80];
                presented[3].present(&gpu, rows, [40, 40, 90, 130]);
            } else {
                // One of two rows beside each other, or a letter of theirs, on the topmost glass.
                let on = panes[3 + random.below(2) as usize].rect.min;
                let (left, top, width, height) = match random.below(2) {
                    0 => (random.below(2) * 10, 0, 10, 14),
                    _ => (random.below(17), random.below(11), 3, 3),
                };
                let left = (on.x as u32 + left).min(pixels.0 - width);
                let row = [
                    left,
                    (on.y as u32 + top).min(pixels.1 - height),
                    width,
                    height,
                ];
                presented[3].present(&gpu, row, [40, 40, 90, 130]);
            }
            done.push("scrolled".to_owned());
            if step / 10 % 4 == 3 {
                for pane in &mut panes[3..] {
                    pane.rect = pane.rect.translate(vec2(0.0, 3.0));
                }
                done.push("with its glass".to_owned());
            }
            if step % 10 == 6 {
                presented[0].present_part(&gpu, &mut random);
                done.push(format!("under it {:?}", presented[0].changed));
            }
        }
        let changes = if scrolled { 0 } else { 1 + random.below(3) };
        for _ in 0..changes {
            let index = random.below(4);
            let at = index as usize;
            match random.below(if glass { 17 } else { 12 }) {
                0..=3 => {
                    presented[at].present_part(&gpu, &mut random);
                    done.push(format!("{index} presented {:?}", presented[at].changed));
                }
                4 | 5 => {
                    let place = pos2(
                        random.below(300) as f32 / 10.0,
                        random.below(500) as f32 / 10.0,
                    );
                    let zoom = [1.0, 1.0, 1.0, 0.83, 1.31][random.below(5) as usize];
                    layers[at] = layer(index, &presented[at], place, zoom / scale);
                    done.push(format!("{index} moved to {place:?} at {zoom}"));
                }
                6 => {
                    let top = random.below(400) as f32 / 10.0;
                    layers[at].clip.min.y = top;
                    done.push(format!("{index} clipped at {top}"));
                }
                8 => {
                    let at = random.below(3) as usize;
                    open[at] = !open[at];
                    done.push(format!("{at} is there: {}", open[at]));
                }
                9 => {
                    let (one, other) = (random.below(3) as usize, random.below(3) as usize);
                    order.swap(one, other);
                    done.push(format!("from the bottom {order:?}"));
                }
                10 => {
                    turn(&mut layers[at]);
                    done.push(format!("{index} turned"));
                }
                11 => {
                    layers[at].fill = Some([90, 40, 120, 160]);
                    if at < 3 {
                        layers[at].surface = Surface::Fill;
                    }
                    done.push(format!("{index} filled"));
                }
                16 => {
                    let slab = random.below(2) as usize;
                    turned[slab] = !turned[slab];
                    done.push(format!("slab {slab} is turned: {}", turned[slab]));
                }
                14 => {
                    let slab = random.below(2) as usize;
                    laid[slab] = !laid[slab];
                    done.push(format!("slab {slab} is there: {}", laid[slab]));
                }
                12 | 13 => {
                    // The root paints anew where a pane of its changes.
                    let held = &mut panes[random.below(6) as usize];
                    let was = std::mem::replace(held, pane(&mut random, pixels)).rect;
                    let place = was.union(held.rect).intersect(Rect::from_min_size(
                        Pos2::ZERO,
                        vec2(pixels.0 as f32, pixels.1 as f32),
                    ));
                    let place = [place.min.x, place.min.y, place.width(), place.height()];
                    presented[3].present(&gpu, place.map(|side| side as u32), [0; 4]);
                    done.push(format!("a pane changed in {place:?}"));
                }
                15 => {
                    surfaces.hide();
                    done.push("the window hidden".to_owned());
                }
                _ => {
                    layers[at].corner_radii = [random.below(80) as f32 / 10.0; 4];
                    layers[at].opacity = [1.0, 0.6][random.below(2) as usize];
                    done.push(format!("{index} rounded or faded"));
                }
            }
        }
        let mut stack: Vec<Layer> = order.iter().map(|at| layers[*at].clone()).collect();
        stack.push(layers[3].clone());
        if glass {
            for (slab, (panes, at)) in panes.chunks(3).zip([1, 3]).enumerate() {
                let effect = EffectSlab {
                    effect: NAME.to_owned(),
                    panes: panes.to_vec(),
                };
                let mut effect = Layer::effect(&layers[3], slab, effect);
                effect.opacity = [1.0, 0.7][slab];
                if turned[slab] {
                    turn(&mut effect);
                }
                stack.insert(at, effect);
            }
        }
        let slab = |slab: usize| Layer::effect(&layers[3], slab, no_slab()).id;
        stack.retain(|layer| {
            let surface = (0..3).any(|at| !open[at] && layer.id == layers[at].id);
            let slab = (0..2).any(|at| !laid[at] && layer.id == slab(at));
            !surface && !slab
        });
        let list = LayerList {
            windows: vec![WindowLayers {
                window: None,
                layers: stack,
            }],
        };
        let shown = |surface| match surface {
            Surface::Root(index) => Some(presented[index as usize].shown()),
            _ => None,
        };
        surfaces.show(false, shown, list.clone(), &mut document);
        unkept.show(false, shown, list, &mut anew);
        unkept.hide();
        let whole_output = beside.run(|context| anew.show(context, screen));
        let output = context.run(|context| document.show(context, screen));
        let output = output.main();
        if output.damaged().is_none() {
            continue;
        }
        if glass && step == 0 {
            surfaces.glass_made(&gpu.device);
            unkept.glass_made(&gpu.device);
        }
        partly += usize::from(!output.unmoved().rects().iter().any(|rect| *rect == screen));
        let mut whole = window
            .beside(
                WindowSurface::Offscreen {
                    width: pixels.0,
                    height: pixels.1,
                },
                pixels.0,
                pixels.1,
            )
            .expect("another is drawn beside it");
        window.prepare(output, scale, BACKGROUND);
        // An app told that its last picture was taken draws its next one, on its other texture,
        // before the window that shows the last is submitted. The window shows that one next.
        if random.below(2) == 0 {
            let ahead = random.below(4) as usize;
            presented[ahead].present_part(&gpu, &mut random);
            done.push(format!("{ahead} drew ahead {:?}", presented[ahead].changed));
        }
        window.present(BACKGROUND);
        whole.prepare(whole_output.main(), scale, BACKGROUND);
        whole.present(BACKGROUND);
        let drawn = [
            &mut window as &mut dyn beui_runner::renderer::Renderer,
            &mut *whole,
        ]
        .map(|renderer| renderer.capture().expect("it is read back").rgba);
        // What frost adds from furthest away is rounded twice.
        let near = if glass { 2 } else { 1 };
        let apart = |at: &usize| drawn[0][*at].abs_diff(drawn[1][*at]) > near;
        let differs: Vec<usize> = (0..drawn[0].len()).filter(apart).collect();
        if let (Some(first), Some(last)) = (differs.first(), differs.last()) {
            let by = |at: &usize| drawn[0][*at].abs_diff(drawn[1][*at]);
            let most = differs.iter().map(by).max().unwrap_or_default();
            let place = |at: usize| (at / 4 % pixels.0 as usize, at / 4 / pixels.0 as usize);
            wrong.push(format!(
                "step {step} ({}): {} bytes up to {most} apart from {:?} to {:?}",
                done.join(", "),
                differs.len(),
                place(*first),
                place(*last)
            ));
        }
    }
    assert!(partly > steps / 3, "most frames repaint a part: {partly}");
    assert!(
        wrong.is_empty(),
        "{} frames with glass {glass}:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
