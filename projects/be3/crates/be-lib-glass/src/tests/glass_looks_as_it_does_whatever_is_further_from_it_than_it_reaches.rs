use super::*;

#[test]
fn glass_looks_as_it_does_whatever_is_further_from_it_than_it_reaches() {
    let bench = bench();
    // Bright beyond where the pixels at 150 reach, from either side, and of a finer grain there.
    let near = |x: u32, y: u32| [(x * 3 % 200) as u8, (y * 7 % 200) as u8, 90, 255];
    let far = |x: u32, y: u32| match x < 150 - REACH as u32 {
        true => [255 * ((x + y) % 2) as u8, 255, 255, 255],
        false => near(x, y),
    };
    for look in [GlassLook::CLEAR, frosted(), hoary(), plate()] {
        let beside = pane(4.0, 40.0, 50.0, 100.0, plate());
        let glass = pane(60.0, 40.0, 190.0, 100.0, look);
        let one = bench.drawn(near, &[slab(vec![glass.clone()])]);
        let other = bench.drawn(far, &[slab(vec![beside, glass])]);
        for (x, y) in (150..SIZE.0).flat_map(|x| (0..SIZE.1).map(move |y| (x, y))) {
            assert_eq!(at(&one, x, y), at(&other, x, y), "{x} {y} {look:?}");
        }
    }
}
