use super::web::*;
use super::*;

fn compute(module: GpuShaderModule, entry_point: &str) -> GpuComputePipelineDescriptor {
    GpuComputePipelineDescriptor {
        compute: GpuProgrammableStage {
            module,
            entry_point: Some(entry_point.to_owned()),
            constants: None,
        },
        layout: GpuLayoutMode::Auto,
        label: None,
    }
}

#[test]
fn a_lost_devices_async_pipeline_is_invalid_not_refused() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let module = module(&mut gpu, device, "@compute @workgroup_size(1) fn main() {}");

    // One being made as its device is destroyed.
    gpu.gpu_device_create_compute_pipeline_async(
        device,
        compute(module, "main"),
        be_wasm_ops::local::Promise::new(4),
    );
    gpu.gpu_device_destroy(device);
    let made: Result<GpuComputePipeline, CreatePipelineError> = settled(&mut gpu, 4);
    let made = made.expect("a pipeline made as its device was lost is resolved, as in WebGPU");
    assert!(
        gpu.compute_pipelines.get(made.0, "pipeline").is_err(),
        "it is invalid"
    );

    // One asked for on the lost device, even one that would be refused on a live one.
    gpu.gpu_device_create_compute_pipeline_async(
        device,
        compute(module, "missing"),
        be_wasm_ops::local::Promise::new(5),
    );
    let asked: Result<GpuComputePipeline, CreatePipelineError> = settled(&mut gpu, 5);
    let asked = asked.expect("a pipeline asked for on a lost device is resolved");
    assert!(gpu.compute_pipelines.get(asked.0, "pipeline").is_err());

    let render = GpuRenderPipelineDescriptor {
        vertex: GpuVertexState {
            module,
            entry_point: Some("missing".to_owned()),
            constants: None,
            buffers: None,
        },
        primitive: None,
        depth_stencil: None,
        multisample: None,
        fragment: None,
        layout: GpuLayoutMode::Auto,
        label: None,
    };
    gpu.gpu_device_create_render_pipeline_async(
        device,
        render,
        be_wasm_ops::local::Promise::new(6),
    );
    let render: Result<GpuRenderPipeline, CreatePipelineError> = settled(&mut gpu, 6);
    let render = render.expect("a render pipeline asked for on a lost device is resolved");
    assert!(gpu.pipelines.get(render.0, "pipeline").is_err());

    // Using them raises nothing: their device is lost.
    gpu.gpu_compute_pipeline_get_bind_group_layout(made, 0);
    gpu.gpu_render_pipeline_get_bind_group_layout(render, 0);
    assert_eq!(gpu.take_logged(), Vec::<String>::new());
}
