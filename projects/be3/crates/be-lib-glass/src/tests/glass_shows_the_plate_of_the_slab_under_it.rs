use super::*;

#[test]
fn glass_shows_the_plate_of_the_slab_under_it() {
    let pixels = bench().drawn(
        halves,
        &[
            slab(vec![pane(20.0, 20.0, 216.0, 150.0, plate())]),
            slab(vec![pane(60.0, 60.0, 120.0, 60.0, GlassLook::CLEAR)]),
        ],
    );
    let [red, green, blue, _] = at(&pixels, 120, 90);
    assert!(
        red < green && green < blue && blue < 130,
        "{red} {green} {blue}"
    );
}
