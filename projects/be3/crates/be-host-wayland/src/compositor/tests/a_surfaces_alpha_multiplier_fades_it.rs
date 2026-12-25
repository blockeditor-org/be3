use super::*;

#[test]
fn a_surfaces_alpha_multiplier_fades_it() {
    let (mut harness, _device, _queue) = Harness::with_gpu();
    let (window, id) = harness.open();
    let modifier = harness.client.alpha_modifier(&window.surface);
    modifier.set_multiplier(u32::MAX / 2);
    harness.client.attach_unsent(&window, 300, 200);
    harness.settle();

    let picture = harness.compositor().windows().picture(id);
    let picture = picture.expect("the window is pictured");
    let alpha = picture.surfaces().next().expect("its surface shows").alpha;
    assert!(
        (alpha - 0.5).abs() < 0.001,
        "the surface shows at half alpha: {alpha}"
    );
}
