use super::*;

#[test]
fn everything_shows_through_a_slab_but_the_insides_of_its_plates() {
    // A clear title bar with a shown tab in it, which goes on into the plate under both.
    let square = |x, y, width, height, look| GlassPane {
        radii: [0.0; 4],
        ..pane(x, y, width, height, look)
    };
    let slab = slab(vec![
        square(0.0, 0.0, 200.0, 28.0, GlassLook::CLEAR),
        square(40.0, 0.0, 60.0, 36.0, plate()),
        square(0.0, 28.0, 200.0, 100.0, plate()),
    ]);
    let sees = slab.sees(1.0);
    let shows = |x, y| sees.iter().any(|part| part.contains(pos2(x, y)));
    assert!(shows(20.0, 14.0), "the bar");
    assert!(shows(1.0, 80.0), "the plate's edge");
    assert!(!shows(70.0, 14.0), "the tab");
    assert!(!shows(70.0, 35.0), "the tab's edge within the plate");
    assert!(!shows(100.0, 80.0), "the plate");
}
