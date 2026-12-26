use super::sharing::*;
use super::web::*;

#[test]
fn a_pipeline_that_fails_is_refused_to_each_app_that_asks() {
    let (apps, shared) = apps();
    for (mut gpu, device) in apps {
        let group = group_layout(&mut gpu, device, GpuShaderStage::FRAGMENT);
        let layout = layout(&mut gpu, device, group);
        let module = module(&mut gpu, device, SHADER);
        let mut descriptor = render(module, layout);
        descriptor.vertex.entry_point = Some("missing".to_owned());
        let refused = scoped(&mut gpu, device, |gpu| {
            gpu.gpu_device_create_render_pipeline(device, descriptor.clone());
        });
        assert!(
            refused.is_some_and(|message| message.contains("missing")),
            "each hears why in its own scope"
        );
        assert_eq!(gpu.take_logged(), Vec::<String>::new());
        assert_eq!(shared.live(), 0);
    }
}
