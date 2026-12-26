use super::*;

#[test]
fn black_behind_glass_that_does_not_reflect_stays_black() {
    let look = GlassLook {
        stain: GlassStain::AtMost(0.085),
        reflects: false,
        ..frosted()
    };
    let pixels = bench().drawn(
        |_, _| [0, 0, 0, 255],
        &[slab(vec![pane(40.0, 40.0, 160.0, 100.0, look)])],
    );
    assert_eq!(at(&pixels, 120, 90), [0, 0, 0, 255]);
}
