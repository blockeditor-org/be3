use super::*;

#[test]
fn no_pointer_lands_on_a_layer_a_child_of_it_fills() {
    let mut placer = layer(1, pos2(0.0, 0.0), (400, 200));
    assert!(placer.reached());

    placer.input.holes = vec![Hole::upright(rect(0.0, 0.0, 400.0, 120.0))];
    assert!(placer.reached(), "what the child leaves of it");
    placer.input.holes = vec![Hole::upright(rect(0.0, 0.0, 400.0, 200.0))];
    assert!(!placer.reached());

    placer.input.holes[0].occluders = vec![rect(10.0, 10.0, 40.0, 20.0)];
    assert!(placer.reached(), "what it draws over the child");

    placer.input.holes.clear();
    placer.input.hit = Area::Nowhere;
    assert!(!placer.reached());
}
