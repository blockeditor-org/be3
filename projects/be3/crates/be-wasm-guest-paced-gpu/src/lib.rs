//! A guest that draws on the gpu as an app does, awaiting what the gpu does off its thread
//! (projects/be3/guides/test_host.md, Settled, from the executor): it asks for its render pipeline
//! asynchronously, draws a frame once the pipeline is made, and maps a buffer to read the frame
//! back, which it takes in at a later step. Each step tells its spawner what it found
//! (`REPORT`, an op call of its own), and the spawner's answer is what steps it next. Under a
//! test's rounds the gpu delivers each completion at the poll after it was asked for: the
//! pipeline at the poll its future makes as it asks (be-wasm-gpu-guest's), and each map at the
//! next step's, so a step never finds one pending.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use be_wasm_guest_abi::{Flow, Guest};
use be_wasm_ops::{Connection, Method, OpKind, Side};

/// The method each step reports through to its spawner, with what it found as its arguments.
pub const REPORT: Method = Method {
    id: be_wasm_ops::method_id("be3:test/paced-gpu#report"),
    name: "be3:test/paced-gpu#report",
    op: OpKind::Awaited,
};

/// The frames it draws and reads back before it is done.
pub const FRAMES: u8 = 3;

/// The side of the square texture it draws, in pixels: one row is 256 bytes, as a copy to a
/// buffer needs.
pub const SIZE: u32 = 64;

/// What a step reports, as its first byte: the rest of a `FRAME` is the frame's pixels, its
/// number first.
pub const ASKED: u8 = 1;
pub const PIPELINE_PENDING: u8 = 2;
pub const MAP_PENDING: u8 = 3;
pub const FRAME: u8 = 4;

const SHADER: &str = "
@vertex fn corner(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    let x = f32(i32(index) - 1);
    let y = f32(i32(index & 1u) * 2 - 1);
    return vec4f(x * 0.5, y * 0.5, 0.0, 1.0);
}
@fragment fn fill() -> @location(0) vec4f { return vec4f(1.0, 0.5, 0.25, 1.0); }
";

type Made = Pin<Box<dyn Future<Output = Result<wgpu::RenderPipeline, String>>>>;

enum Stage {
    Making(Made),
    Mapping {
        frame: u8,
        mapped: Arc<Mutex<Option<bool>>>,
    },
    Done,
}

pub struct PacedGpu {
    connection: Connection,
    device: wgpu::Device,
    queue: wgpu::Queue,
    texture: wgpu::Texture,
    buffer: wgpu::Buffer,
    pipeline: Option<wgpu::RenderPipeline>,
    stage: Stage,
}

impl PacedGpu {
    fn report(&mut self, report: Vec<u8>, outbound: &mut Vec<Vec<u8>>) {
        self.connection.start(None, REPORT, report);
        outbound.extend(self.connection.take_outbound());
    }

    /// Takes in what settled, as far as it goes: the pipeline once made, which draws the first
    /// frame, and each frame's map once it landed, which draws the next. What it found, as it
    /// reports it.
    fn advance(&mut self) -> Result<Vec<u8>, String> {
        let stage = std::mem::replace(&mut self.stage, Stage::Done);
        let (stage, report) = match stage {
            Stage::Making(mut made) => {
                match made.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                    Poll::Pending => (Stage::Making(made), vec![PIPELINE_PENDING]),
                    Poll::Ready(made) => {
                        self.pipeline = Some(made?);
                        (self.draw(0), vec![ASKED])
                    }
                }
            }
            Stage::Mapping { frame, mapped } => {
                let settled = *mapped.lock().unwrap_or_else(|held| held.into_inner());
                match settled {
                    None => (Stage::Mapping { frame, mapped }, vec![MAP_PENDING]),
                    Some(false) => return Err(format!("frame {frame}'s map failed")),
                    Some(true) => {
                        let mut report = vec![FRAME, frame];
                        let mapped = self.buffer.slice(..).get_mapped_range().map_err(|error| {
                            format!("frame {frame}'s map reads nothing: {error}")
                        })?;
                        report.extend_from_slice(&mapped);
                        drop(mapped);
                        self.buffer.unmap();
                        match frame + 1 {
                            next if next < FRAMES => (self.draw(next), report),
                            _ => (Stage::Done, report),
                        }
                    }
                }
            }
            Stage::Done => (Stage::Done, Vec::new()),
        };
        self.stage = stage;
        Ok(report)
    }

    /// Draws frame `frame` (cleared to a shade of its own, the triangle over it), copies it to
    /// the buffer and maps the buffer to read it.
    fn draw(&mut self, frame: u8) -> Stage {
        let pipeline = self.pipeline.as_ref().expect("the pipeline is made");
        let view = self
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let shade = f64::from(frame) / f64::from(FRAMES);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("paced"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.0,
                            g: shade,
                            b: 1.0 - shade,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE * 4),
                    rows_per_image: Some(SIZE),
                },
            },
            wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let mapped = Arc::new(Mutex::new(None));
        let settled = Arc::clone(&mapped);
        self.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                *settled.lock().unwrap_or_else(|held| held.into_inner()) = Some(result.is_ok());
            });
        Stage::Mapping { frame, mapped }
    }
}

impl Guest for PacedGpu {
    fn start(
        _waker: be_wasm_guest_abi::Waker,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Self, String> {
        let (device, queue) = be_wasm_gpu_guest::request_device(&wgpu::DeviceDescriptor {
            required_limits: be_wasm_gpu_guest::limits(),
            ..Default::default()
        })?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("paced"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: u64::from(SIZE * SIZE * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let made: Made = {
            let device = device.clone();
            Box::pin(async move {
                let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("paced"),
                    source: wgpu::ShaderSource::Wgsl(SHADER.into()),
                });
                let targets = [Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })];
                be_wasm_gpu_guest::create_render_pipeline_async(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("paced"),
                        layout: None,
                        vertex: wgpu::VertexState {
                            module: &shader,
                            entry_point: Some("corner"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: wgpu::PrimitiveState::default(),
                        depth_stencil: None,
                        multisample: wgpu::MultisampleState::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &shader,
                            entry_point: Some("fill"),
                            compilation_options: Default::default(),
                            targets: &targets,
                        }),
                        multiview_mask: None,
                        cache: None,
                    },
                )
                .await
            })
        };
        let mut guest = Self {
            connection: Connection::new(Side::Guest),
            device,
            queue,
            texture,
            buffer,
            pipeline: None,
            stage: Stage::Making(made),
        };
        // Its first poll asks the host for the pipeline and polls the gpu, which, paced, delivers
        // it then: the first frame is drawn, and its map asked for, in this step.
        let report = guest.advance()?;
        guest.report(report, outbound);
        Ok(guest)
    }

    fn step(
        &mut self,
        inbound: Vec<Vec<u8>>,
        _woken: bool,
        outbound: &mut Vec<Vec<u8>>,
    ) -> Result<Flow, String> {
        for frame in &inbound {
            self.connection
                .receive(frame)
                .map_err(|error| format!("its spawner sent a frame that is not one: {error:?}"))?;
        }
        while self.connection.next_event().is_some() {}
        // What settled since the last step: paced, everything asked for then.
        be_wasm_gpu_guest::poll();
        if matches!(self.stage, Stage::Done) {
            return Ok(Flow::Finished);
        }
        let report = self.advance()?;
        self.report(report, outbound);
        Ok(Flow::Running)
    }
}

be_wasm_guest_abi::guest!(PacedGpu);
