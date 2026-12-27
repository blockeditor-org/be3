use super::*;

#[test]
fn a_plate_shows_its_own_colour_and_leaves_what_is_outside_it_alone() {
    let pixels = bench().drawn(
        halves,
        &[slab(vec![pane(40.0, 40.0, 160.0, 100.0, plate())])],
    );
    assert_eq!(at(&pixels, 120, 90), [30, 60, 90, 255]);
    assert_eq!(at(&pixels, 20, 90), [255; 4]);
    assert_eq!(at(&pixels, 220, 90), [0, 0, 0, 255]);
}
