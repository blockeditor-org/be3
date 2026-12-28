use super::*;

#[test]
fn a_place_is_chosen_in_each_of_its_zones_and_aimed_at_in_the_middlemost() {
    let root = RootScope::new();
    let node = origin(&root);
    let zone = |x: f32, width: f32| Rect::from_min_size(pos2(x, 0.0), vec2(width, 100.0));
    let place = slot(node, 1, 0.0);
    let zones = [zone(0.0, 50.0), zone(100.0, 50.0), zone(200.0, 60.0)];
    let spec = closest([zones.into_iter().fold(place, Candidate::zoned)]);
    let over = |x: f32| frame(&spec, at(pos2(x, 50.0)), &DragFrame::default()).drop;
    assert_eq!(
        [over(20.0), over(75.0), over(125.0), over(230.0)],
        [Some(1), None, Some(1), Some(1)]
    );

    let rests = rests(&spec, &placed);
    assert_eq!(rests.len(), 1);
    assert_eq!(rests[0].aim(), pos2(125.0, 50.0));
}
