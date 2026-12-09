use super::web::*;
use super::*;

#[test]
fn an_instance_numbers_its_own_generations_alike_however_others_run() {
    let generations = |gpu: &mut Gpu| {
        let device = device(gpu, Vec::new()).unwrap();
        let context = canvas(gpu, device, 0, (320, 200), Vec::new());
        let first = Gpu::surface(gpu, 0).expect("the surface has a texture").1;
        gpu.gpu_canvas_context_get_current_texture(context);
        gpu.present(context, None);
        let second = Gpu::surface(gpu, 0).expect("the surface has a texture").1;
        [first, second]
    };
    // Each instance counts its own (plans/a_deterministic_test_host.md, Rounds): what one numbers
    // during a step depends on nothing another does. Its host puts its own number above them
    // (be-wasm-host's `Host::epoch`), so an instance started again never shows another's.
    let first = generations(&mut gpu());
    let second = generations(&mut gpu());
    assert_eq!(first, second, "two instances number their textures alike");
    assert_ne!(first[0], first[1], "a present shows another texture");
}
