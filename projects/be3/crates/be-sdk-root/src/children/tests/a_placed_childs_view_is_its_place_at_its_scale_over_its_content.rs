use super::*;

/// A placed child that pans and zooms is handed its place as its view while it takes its
/// placer's frame, else its whole view (the size of its place, from the origin), each at that
/// rect's scale over the size its content wants, or 1 while it has said none.
#[test]
fn a_placed_childs_view_is_its_place_at_its_scale_over_its_content() {
    let placement = placed(rect((100.0, 50.0), (300.0, 150.0)), ChildMode::Active(1));
    let wants = Some(be_lib_geometry::vec2(400.0, 100.0));

    let framing = placed_view(&placement, true, wants);
    assert_eq!(
        framing.view,
        rect((100.0, 50.0), (300.0, 150.0)),
        "its place in the frame"
    );
    assert_eq!(
        framing.scale, 0.5,
        "200 wide over the 400 its content wants"
    );

    let card = placed_view(&placement, false, wants);
    assert_eq!(
        card.view,
        rect((0.0, 0.0), (200.0, 100.0)),
        "its whole view"
    );
    assert_eq!(card.scale, 0.5);

    assert_eq!(
        placed_view(&placement, false, None).scale,
        1.0,
        "a child whose content has said no size is shown at its place's"
    );
    assert_eq!(
        placed_view(&placement, true, Some(be_lib_geometry::vec2(0.0, 100.0))).scale,
        1.0,
        "nor is an empty size taken"
    );
}
