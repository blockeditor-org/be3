use super::*;

#[test]
fn a_child_takes_the_presses_only_where_it_shows() {
    // A child placed at 20..220 across, clipped to its placer's view at 150, in a placer drawn
    // at two pixels a point and shown up to its pixel 360: the hole it cuts in its placer's
    // hits is the part of it that shows, in the placer's pixels.
    let mut placement = placed(rect((20.0, 10.0), (220.0, 60.0)), ChildMode::Live);
    placement.clip = rect((0.0, 0.0), (150.0, 400.0));
    let placer_clip = rect((0.0, 0.0), (360.0, 800.0));
    let cut = hole(&placement, placement.rect.size(), 2.0, placer_clip);
    assert!(cut.contains(pos2(41.0, 21.0)) && cut.contains(pos2(299.0, 119.0)));
    assert!(!cut.contains(pos2(39.0, 50.0)), "left of its place");
    assert!(!cut.contains(pos2(301.0, 50.0)), "where it is clipped away");
    assert!(!cut.contains(pos2(100.0, 121.0)), "below its place");
    let shown_less = rect((0.0, 0.0), (100.0, 800.0));
    let cut = hole(&placement, placement.rect.size(), 2.0, shown_less);
    assert!(cut.contains(pos2(99.0, 50.0)));
    assert!(
        !cut.contains(pos2(101.0, 50.0)),
        "nor where its placer is clipped away"
    );
}
