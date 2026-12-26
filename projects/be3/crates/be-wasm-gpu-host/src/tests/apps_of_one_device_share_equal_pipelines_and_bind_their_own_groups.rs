use super::sharing::*;
use super::web::*;

#[test]
fn apps_of_one_device_share_equal_pipelines_and_bind_their_own_groups() {
    let (apps, shared) = apps();
    let mut drawn = Vec::new();
    let mut computed = Vec::new();
    let mut apps = apps.map(|(mut gpu, device)| {
        let stages = GpuShaderStage::FRAGMENT | GpuShaderStage::COMPUTE;
        let group_layout = group_layout(&mut gpu, device, stages);
        let layout = layout(&mut gpu, device, group_layout);
        let module = module(&mut gpu, device, SHADER);
        let render = gpu.gpu_device_create_render_pipeline(device, render(module, layout.clone()));
        let compute = gpu.gpu_device_create_compute_pipeline(device, compute(module, layout));
        drawn.push(wgpu_render(&gpu, render));
        let held = gpu.compute_pipelines.get(compute.0, "pipeline").unwrap();
        computed.push(held.pipeline.clone());
        (gpu, device, group_layout, render, compute)
    });
    assert_eq!(drawn[0], drawn[1], "the apps draw with one pipeline");
    assert_eq!(computed[0], computed[1], "and compute with one");
    assert_eq!(shared.made().0, 2, "each made once");

    for (gpu, device, group_layout, render, compute) in &mut apps {
        let uniform = gpu.gpu_device_create_buffer(*device, buffer(GpuBufferUsage::UNIFORM));
        let group = gpu.gpu_device_create_bind_group(
            *device,
            GpuBindGroupDescriptor {
                layout: *group_layout,
                entries: vec![GpuBindGroupEntry {
                    binding: 0,
                    resource: GpuBindingResource::GpuBuffer(uniform),
                }],
                label: None,
            },
        );
        let refused = scoped(gpu, *device, |gpu| {
            let target = texture(gpu, *device, GpuTextureUsage::RENDER_ATTACHMENT);
            let view = gpu.gpu_texture_create_view(target, None);
            let encoder = gpu.gpu_device_create_command_encoder(*device, None);
            let pass = gpu.gpu_command_encoder_begin_render_pass(encoder, pass_into(view));
            gpu.gpu_render_pass_encoder_set_pipeline(pass, *render);
            gpu.gpu_render_pass_encoder_set_bind_group(pass, 0, Some(group), None, None, None)
                .unwrap();
            gpu.gpu_render_pass_encoder_draw(pass, 3, None, None, None);
            gpu.gpu_render_pass_encoder_end(pass);
            let pass = gpu.gpu_command_encoder_begin_compute_pass(encoder, None);
            gpu.gpu_compute_pass_encoder_set_pipeline(pass, *compute);
            gpu.gpu_compute_pass_encoder_set_bind_group(pass, 0, Some(group), None, None, None)
                .unwrap();
            gpu.gpu_compute_pass_encoder_dispatch_workgroups(pass, 1, None, None);
            gpu.gpu_compute_pass_encoder_end(pass);
            gpu.gpu_command_encoder_finish(encoder, None);
        });
        assert_eq!(refused, None, "each binds a group of its own layout");
    }
}
