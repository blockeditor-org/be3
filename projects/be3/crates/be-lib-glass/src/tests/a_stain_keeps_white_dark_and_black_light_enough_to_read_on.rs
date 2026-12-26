use super::*;

#[test]
fn a_stain_keeps_white_dark_and_black_light_enough_to_read_on() {
    let bench = bench();
    let through = |stain| {
        let look = GlassLook { stain, ..frosted() };
        let pixels = bench.drawn(halves, &[slab(vec![pane(8.0, 40.0, 240.0, 100.0, look)])]);
        (at(&pixels, 40, 90)[1], at(&pixels, 216, 90)[1])
    };
    let (white, _) = through(GlassStain::AtMost(0.085));
    assert!(white < 120, "{white}");
    let (_, black) = through(GlassStain::AtLeast(0.44));
    assert!(black > 150, "{black}");
}
