use super::sharing::*;
use super::web::*;

#[test]
fn a_pipeline_no_app_holds_any_more_is_let_go_of() {
    let ([(mut first, own), (mut second, theirs)], shared) = apps();
    let ask = |gpu: &mut super::Gpu, device: GpuDevice| {
        let group = group_layout(gpu, device, GpuShaderStage::FRAGMENT);
        let layout = layout(gpu, device, group);
        let module = module(gpu, device, SHADER);
        gpu.gpu_device_create_render_pipeline(device, render(module, layout))
    };
    let held = ask(&mut first, own);
    ask(&mut second, theirs);
    assert_eq!(shared.held(), 1);
    first.gpu_render_pipeline_drop(held);
    assert_eq!(shared.held(), 1, "the other app still holds it");
    drop(second);
    assert_eq!(shared.held(), 0, "it went with the last app that held it");
}
