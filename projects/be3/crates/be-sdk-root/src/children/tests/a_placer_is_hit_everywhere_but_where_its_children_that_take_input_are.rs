use super::*;

#[test]
fn a_placer_is_hit_everywhere_but_where_its_children_that_take_input_are() {
    assert!(takes_input(ChildMode::Live));
    assert!(takes_input(ChildMode::Active(1)));
    assert!(takes_input(ChildMode::InPlace));
    assert!(!takes_input(ChildMode::Passive));
    assert!(!takes_input(ChildMode::Preview));
    assert!(runs_editor(ChildMode::Preview));
    assert!(!runs_editor(ChildMode::Hidden));

    // A live child at its left, at two pixels a point, takes the presses on its place.
    let whole = rect((0.0, 0.0), (200.0, 160.0));
    let left = placed(rect((0.0, 0.0), (40.0, 80.0)), ChildMode::Live);
    let cut = hole(&left, left.rect.size(), 2.0, whole);
    assert!(cut.contains(pos2(70.0, 150.0)));
    assert!(!cut.contains(pos2(90.0, 80.0)), "beside it");

    // One placed to fit, only where it took room.
    let fitted = hole(&left, be_lib_geometry::vec2(40.0, 20.0), 2.0, whole);
    assert!(fitted.contains(pos2(70.0, 30.0)));
    assert!(!fitted.contains(pos2(70.0, 50.0)), "below the room it took");

    // A turned one, turned as it is drawn: not the corners of its upright bounds.
    let mut turned = placed(rect((30.0, 30.0), (70.0, 70.0)), ChildMode::Live);
    turned.clip = whole;
    turned.rotation = std::f32::consts::FRAC_PI_4;
    let cut = hole(&turned, turned.rect.size(), 1.0, whole);
    assert!(cut.contains(pos2(50.0, 50.0)), "its middle");
    assert!(
        cut.contains(pos2(50.0, 24.0)),
        "its top corner, above its place unturned"
    );
    assert!(
        !cut.contains(pos2(33.0, 33.0)),
        "the top left of its place, outside it turned"
    );
}
