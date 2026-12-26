use super::*;

#[test]
fn fingers_resting_at_the_edge_of_the_hold_do_not_go_to_and_fro() {
    let mut pinch = PinchHold::new(200.0, (0.1, 10.0));
    pinch.moved(232.0);
    let mut zoom = pinch.finish();
    for apart in [228.0, 232.0, 227.0, 233.0] {
        zoom *= pinch.moved(apart);
        assert!(!pinch.moving(), "{apart} apart it stays with the fingers");
        assert!((zoom - apart / 200.0).abs() < 1e-3, "{zoom}");
    }
}
