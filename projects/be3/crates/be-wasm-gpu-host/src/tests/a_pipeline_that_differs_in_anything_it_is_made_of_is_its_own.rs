use super::sharing::*;
use super::web::*;

#[test]
fn a_pipeline_that_differs_in_anything_it_is_made_of_is_its_own() {
    let ([(mut gpu, device), _], _shared) = apps();
    let both = group_layout(
        &mut gpu,
        device,
        GpuShaderStage::FRAGMENT | GpuShaderStage::COMPUTE,
    );
    let both = layout(&mut gpu, device, both);
    let fragment = group_layout(&mut gpu, device, GpuShaderStage::FRAGMENT);
    let fragment = layout(&mut gpu, device, fragment);
    let shader = module(&mut gpu, device, SHADER);
    let twin = module(&mut gpu, device, SHADER);
    let other = module(&mut gpu, device, &SHADER.replace("0.5", "0.25"));

    let base = render(shader, both.clone());
    let mut variants = Vec::new();
    let mut vary = |change: &dyn Fn(&mut GpuRenderPipelineDescriptor)| {
        let mut varied = base.clone();
        change(&mut varied);
        variants.push(varied);
    };
    vary(&|_| {});
    vary(&|it| it.label = None);
    vary(&|it| it.layout = fragment.clone());
    vary(&|it| it.vertex.module = other);
    vary(&|it| it.fragment.as_mut().unwrap().module = other);
    vary(&|it| it.fragment.as_mut().unwrap().entry_point = Some("dimmed".to_owned()));
    vary(&|it| {
        it.fragment.as_mut().unwrap().targets[0]
            .as_mut()
            .unwrap()
            .format = GpuTextureFormat::Bgra8unorm;
    });
    vary(&|it| {
        it.fragment.as_mut().unwrap().targets[0]
            .as_mut()
            .unwrap()
            .write_mask = Some(GpuColorWrite::RED);
    });
    vary(&|it| {
        it.vertex.buffers = Some(vec![Some(GpuVertexBufferLayout {
            array_stride: 4,
            step_mode: None,
            attributes: Vec::new(),
        })]);
    });
    vary(&|it| {
        it.primitive = Some(GpuPrimitiveState {
            topology: Some(GpuPrimitiveTopology::LineList),
            strip_index_format: None,
            front_face: None,
            cull_mode: None,
            unclipped_depth: None,
        });
    });
    vary(&|it| {
        it.multisample = Some(GpuMultisampleState {
            count: Some(4),
            mask: None,
            alpha_to_coverage_enabled: None,
        });
    });
    // An `auto` layout's bind groups fit its pipeline alone, so it shares with none, itself
    // asked for again included.
    vary(&|it| it.layout = GpuLayoutMode::Auto);
    vary(&|it| it.layout = GpuLayoutMode::Auto);
    let mut made: Vec<wgpu::RenderPipeline> = Vec::new();
    for (index, variant) in variants.into_iter().enumerate() {
        let pipeline = gpu.gpu_device_create_render_pipeline(device, variant);
        let pipeline = wgpu_render(&gpu, pipeline);
        assert!(!made.contains(&pipeline), "variant {index} is its own");
        made.push(pipeline);
    }
    for scale in [2.0, 3.0] {
        let constants = gpu.record_gpu_pipeline_constant_value_new();
        gpu.record_gpu_pipeline_constant_value_add(constants, "scale".to_owned(), scale);
        let mut varied = base.clone();
        varied.vertex.constants = Some(constants);
        let pipeline = gpu.gpu_device_create_render_pipeline(device, varied);
        let pipeline = wgpu_render(&gpu, pipeline);
        assert!(!made.contains(&pipeline), "scaled by {scale} is its own");
        made.push(pipeline);
    }

    let again = gpu.gpu_device_create_render_pipeline(device, render(twin, both));
    assert_eq!(wgpu_render(&gpu, again), made[0], "an equal one is shared");
    assert_eq!(gpu.take_logged(), Vec::<String>::new());
}
