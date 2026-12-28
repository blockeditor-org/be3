use super::*;

/// What is drawn of a slab is drawn with the pieces near it alone.
#[test]
fn a_piece_far_from_another_looks_as_it_does_without_it() {
    let bench = bench();
    let grain = |x: u32, y: u32| [(x * 3 % 200) as u8, (y * 7 % 200) as u8, 90, 255];
    let row = |shown: std::ops::Range<u32>| {
        let panes = shown.map(|at| pane(4.0 + 31.0 * at as f32, 40.0, 30.0, 40.0, hoary()));
        // Either way it is as wide, which is how what lies over it would meet it.
        let ends = [
            pane(4.0, 150.0, 10.0, 20.0, hoary()),
            pane(240.0, 150.0, 10.0, 20.0, hoary()),
        ];
        bench.drawn(grain, &[slab(panes.chain(ends).collect())])
    };
    let (all, some) = (row(0..8), row(0..4));
    for (x, y) in (0..4 + 31 * 3 - SPILL as u32).flat_map(|x| (0..SIZE.1).map(move |y| (x, y))) {
        assert_eq!(at(&all, x, y), at(&some, x, y), "{x} {y}");
    }
}
