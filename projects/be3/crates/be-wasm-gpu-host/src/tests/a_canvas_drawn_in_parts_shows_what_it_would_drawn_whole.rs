use super::looking::*;
use super::web::*;
use super::*;

/// The largest canvas the test draws, a phone's app screen an eighth as large.
const LARGEST: (u32, u32) = (135, 220);
const STEPS: u32 = 240;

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

/// Fills a scissored part of what it draws on with the color its instance's number is.
fn filling(device: &wgpu::Device) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(
            "struct Filled {
                @builtin(position) at: vec4f,
                @location(0) @interpolate(flat) color: u32,
            }
            @vertex fn cover(
                @builtin(vertex_index) at: u32,
                @builtin(instance_index) color: u32,
            ) -> Filled {
                let corner = vec2f(f32(at & 1u), f32(at >> 1u)) * 4.0 - 1.0;
                return Filled(vec4f(corner, 0.0, 1.0), color);
            }
            @fragment fn fill(filled: Filled) -> @location(0) vec4f {
                return unpack4x8unorm(filled.color);
            }"
            .into(),
        ),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("cover"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fill"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// A part of the canvas and what fills it.
#[derive(Clone, Copy, Debug)]
struct Part {
    rect: [u32; 4],
    color: [u8; 4],
}

/// Fills `parts` of `texture` in one pass, which keeps the rest of what it holds.
fn fill(gpu: &Gpu, pipeline: &wgpu::RenderPipeline, texture: &wgpu::Texture, parts: &[Part]) {
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &texture.create_view(&Default::default()),
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    for Part {
        rect: [x, y, width, height],
        color,
    } in parts
    {
        let color = u32::from_le_bytes(*color);
        pass.set_scissor_rect(*x, *y, *width, *height);
        pass.draw(0..3, color..color + 1);
    }
    drop(pass);
    gpu.queue.submit([encoder.finish()]);
}

/// Has the memory that is freed hold a picture as wide as the canvas, as a window's is on a phone.
fn leave_a_picture(gpu: &Gpu, pipeline: &wgpu::RenderPipeline) {
    let (width, height) = (LARGEST.0, LARGEST.1 * 3 / 2);
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("a picture that goes"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let whole = Part {
        rect: [0, 0, width, height],
        color: [255, 0, 255, 255],
    };
    fill(gpu, pipeline, &texture, &[whole]);
    drop(texture);
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("it is drawn");
}

fn read(gpu: &Gpu, texture: &wgpu::Texture, size: (u32, u32)) -> Vec<u8> {
    let (sender, receiver) = std::sync::mpsc::channel();
    read_picture(&gpu.device, &gpu.queue, texture, size, move |read| {
        sender.send(read).expect("the test waits for it");
    });
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the copy finishes");
    let read = receiver.recv().expect("it is read");
    read.expect("it is a picture").0
}

/// An app that draws of each frame only what its texture lacks by its age, on a canvas that is
/// still for long now and then, and resized, shows every pixel of what it drew, also those beside
/// what it says it changed: a host samples a few of them where it shows a part.
#[test]
fn a_canvas_drawn_in_parts_shows_what_it_would_drawn_whole() {
    let mut gpu = drawing().growing();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let pipeline = filling(&gpu.device);
    let mut size = LARGEST;
    let context = canvas(&mut gpu, device, 0, size, Vec::new());
    let mut random = Random(0x51ed_270b);
    let mut pixels = Vec::new();
    let mut last: Vec<Part> = Vec::new();
    let (mut whole, mut copied) = (0, 0);
    for step in 0..STEPS {
        let resized = step > 0 && random.below(24) == 0;
        if resized {
            size = (
                LARGEST.0 - random.below(LARGEST.0 / 3),
                LARGEST.1 - random.below(LARGEST.1 / 3),
            );
            gpu.resize(context, size.0, size.1);
        }
        let still = random.below(5) == 0;
        if still {
            leave_a_picture(&gpu, &pipeline);
            gpu.surfaces[&0].resting.let_go_now();
        }
        let texture = current(&mut gpu, context);
        let age = gpu.age(context);
        let mut parts: Vec<Part> = (0..1 + random.below(3))
            .map(|_| {
                let (x, y) = (random.below(size.0), random.below(size.1));
                Part {
                    rect: [
                        x,
                        y,
                        1 + random.below((size.0 - x).min(40)),
                        1 + random.below((size.1 - y).min(40)),
                    ],
                    color: [0, 0, 0, 255].map(|least| least.max(random.below(200) as u8)),
                }
            })
            .collect();
        let drawn = match age {
            0 => {
                whole += 1;
                parts.insert(
                    0,
                    Part {
                        rect: [0, 0, size.0, size.1],
                        color: [20, 40, 60, 255],
                    },
                );
                pixels = vec![0; (size.0 * size.1 * 4) as usize];
                parts.clone()
            }
            1 => {
                copied += 1;
                parts.clone()
            }
            2 => last.iter().chain(&parts).copied().collect(),
            age => panic!("two textures are drawn in turn: {age}"),
        };
        assert!(!resized || age == 0, "a resized canvas is drawn whole");
        fill(&gpu, &pipeline, &texture, &drawn);
        for Part { rect, color } in &parts {
            let [x, y, width, height] = *rect;
            for row in y..y + height {
                let from = ((row * size.0 + x) * 4) as usize;
                let row = &mut pixels[from..from + (width * 4) as usize];
                row.as_chunks_mut().0.fill(*color);
            }
        }
        last = parts;
        gpu.present(context, None);
        let shown = gpu.presented_surface(0).expect("it was presented");
        let shown = read(&gpu, &shown.texture, shown.canvas);
        let wrong = shown
            .iter()
            .zip(&pixels)
            .position(|(one, other)| one != other);
        let place = wrong.map(|at| (at as u32 / 4 % size.0, at as u32 / 4 / size.0));
        assert_eq!(
            place, None,
            "step {step} of age {age}, still {still}, resized {resized}, which drew {drawn:?}"
        );
    }
    assert!(whole > 5 && copied > 20, "{whole} whole, {copied} copied");
    let logged = gpu.take_logged();
    assert!(logged.is_empty(), "{logged:?}");
}
