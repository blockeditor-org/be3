use super::*;

#[test]
fn a_part_drawn_alone_is_as_it_is_in_the_whole() {
    let bench = bench();
    let slabs = [vec![pane(20.0, 40.0, 216.0, 100.0, frosted())]];
    let whole = bench.drawn(halves, &slabs);
    let part = bench.drawn_within(halves, &slabs, [100.0, 60.0, 150.0, 110.0]);
    for (x, y) in [(101, 61), (128, 90), (148, 108)] {
        let (one, other) = (at(&whole, x, y), at(&part, x, y));
        assert!(
            one.iter()
                .zip(other)
                .all(|(one, other)| one.abs_diff(other) < 4),
            "{one:?} {other:?}"
        );
    }
    assert_eq!(at(&part, 60, 90), [255; 4]);
}
