use super::*;

#[test]
fn a_part_drawn_alone_is_as_it_is_in_the_whole() {
    let bench = bench();
    for look in [frosted(), hoary()] {
        let slabs = [slab(vec![pane(20.0, 40.0, 216.0, 100.0, look)])];
        let whole = bench.drawn(halves, &slabs);
        let part = Rect::from_min_max(pos2(100.0, 60.0), pos2(150.0, 110.0));
        let part = bench.drawn_within(halves, &slabs, part);
        for (x, y) in [(101, 61), (128, 90), (148, 108)] {
            let (one, other) = (at(&whole, x, y), at(&part, x, y));
            assert!(
                one.iter()
                    .zip(other)
                    .all(|(one, other)| one.abs_diff(other) <= 1),
                "{one:?} {other:?}"
            );
        }
        assert_eq!(at(&part, 60, 90), [255; 4]);
    }
}
