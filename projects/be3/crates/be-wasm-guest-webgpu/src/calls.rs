use be_wasm_gpu_abi::{tickets, webgpu as web};

/// How many times a step makes the call it was sent the name of.
pub const REPEATS: u32 = 100_000;

/// The calls a frame may name.
pub const NAMES: [&str; 5] = [
    "set-pipeline",
    "set-bind-group",
    "set-viewport",
    "set-scissor-rect",
    "draw",
];

const SHADER: &str = "
@vertex fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(index), 0.0, 0.0, 1.0);
}
@fragment fn fs_main() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0, 0.0, 0.0, 1.0);
}
";

/// A render pass the calls are made on, and what they are given.
pub(crate) struct Calls {
    pass: web::GpuRenderPassEncoder,
    pipeline: web::GpuRenderPipeline,
    group: web::GpuBindGroup,
}

impl Calls {
    pub(crate) async fn new() -> Self {
        let adapter = tickets::request_adapter(&web::get_gpu(), None)
            .await
            .expect("the host has an adapter");
        let device = tickets::request_device(&adapter, None)
            .await
            .expect("a device is given");
        let layout = device.create_bind_group_layout(&web::GpuBindGroupLayoutDescriptor {
            entries: Vec::new(),
            label: None,
        });
        let group = device.create_bind_group(&web::GpuBindGroupDescriptor {
            layout: &layout,
            entries: Vec::new(),
            label: None,
        });
        let layout = device.create_pipeline_layout(&web::GpuPipelineLayoutDescriptor {
            bind_group_layouts: vec![Some(&layout)],
            immediate_size: None,
            label: None,
        });
        let module = device.create_shader_module(&web::GpuShaderModuleDescriptor {
            code: SHADER.to_owned(),
            compilation_hints: None,
            label: None,
        });
        let format = web::GpuTextureFormat::Rgba8unorm;
        let pipeline = device.create_render_pipeline(web::GpuRenderPipelineDescriptor {
            vertex: web::GpuVertexState {
                buffers: None,
                module: &module,
                entry_point: None,
                constants: None,
            },
            primitive: None,
            depth_stencil: None,
            multisample: None,
            fragment: Some(web::GpuFragmentState {
                targets: vec![Some(web::GpuColorTargetState {
                    format,
                    blend: None,
                    write_mask: None,
                })],
                module: &module,
                entry_point: None,
                constants: None,
            }),
            layout: web::GpuLayoutMode::Specific(&layout),
            label: None,
        });
        let texture = device.create_texture(&web::GpuTextureDescriptor {
            size: web::GpuExtent3D {
                width: 64,
                height: Some(64),
                depth_or_array_layers: None,
            },
            mip_level_count: None,
            sample_count: None,
            dimension: None,
            format,
            usage: web::GpuTextureUsage::RENDER_ATTACHMENT,
            view_formats: None,
            texture_binding_view_dimension: None,
            label: None,
        });
        let view = texture.create_view(None);
        let encoder = device.create_command_encoder(None);
        let pass = encoder.begin_render_pass(&web::GpuRenderPassDescriptor {
            color_attachments: vec![Some(web::GpuRenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                clear_value: None,
                load_op: web::GpuLoadOp::Load,
                store_op: web::GpuStoreOp::Store,
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
            max_draw_count: None,
            label: None,
        });
        Self {
            pass,
            pipeline,
            group,
        }
    }

    pub(crate) fn repeat(&self, name: &str) {
        let pass = &self.pass;
        match name {
            "set-pipeline" => repeat(|| pass.set_pipeline(&self.pipeline)),
            "set-bind-group" => repeat(|| {
                pass.set_bind_group(0, Some(&self.group), None, None, None)
                    .expect("no offsets are none too many");
            }),
            "set-viewport" => repeat(|| pass.set_viewport(0.0, 0.0, 64.0, 64.0, 0.0, 1.0)),
            "set-scissor-rect" => repeat(|| pass.set_scissor_rect(0, 0, 32, 32)),
            "draw" => repeat(|| pass.draw(3, Some(1), Some(0), Some(0))),
            _ => panic!("{name} is not a call to repeat"),
        }
    }
}

fn repeat(call: impl Fn()) {
    for _ in 0..REPEATS {
        call();
    }
}
