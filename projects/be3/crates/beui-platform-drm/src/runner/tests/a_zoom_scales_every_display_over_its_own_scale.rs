use super::*;

/// Every display holds as many fewer points, one plugged in later too, and a press on one lands
/// in its window's points.
#[test]
fn a_zoom_scales_every_display_over_its_own_scale() {
    let (first, second) = (display(1, "A", 32), display(2, "B", 48));
    let mut rig = Rig::new(vec![first.clone()]);
    rig.session.seat.display.set_zoom(2.0);
    rig.session.idle();
    rig.plug(vec![first, second]);
    let listed: Vec<_> = rig
        .session
        .seat
        .displays
        .displays()
        .into_iter()
        .map(|display| (display.position.x, display.size.x, display.scale))
        .collect();
    assert_eq!(listed, [(0.0, 16.0, 2.0), (16.0, 24.0, 2.0)]);

    rig.shows(&[("A", Some(RED)), ("B", Some(GREEN))]);
    let beside = rig.matched()[1].1.expect("a window is on it");
    rig.session.point(pos2(20.0, 10.0));
    let heard = std::mem::take(&mut rig.asked.borrow_mut().heard);
    assert_eq!(heard, [(beside, Input::PointerMoved(pos2(8.0, 20.0)))]);

    rig.session.seat.display.set_zoom(1.0);
    rig.session.idle();
    let first = &rig.session.seat.displays.displays()[0];
    assert_eq!((first.size.x, first.scale), (32.0, 1.0));
}
