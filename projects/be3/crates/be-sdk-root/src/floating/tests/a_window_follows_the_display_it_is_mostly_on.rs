use super::*;

#[test]
fn a_window_follows_the_display_it_is_mostly_on() {
    // A second display right of its opener's, at a pixel a point, with a bar along its top.
    let second = DisplayRoom {
        area: Rect::from_min_max(pos2(800.0, 0.0), pos2(1600.0, 600.0)),
        work: Rect::from_min_max(pos2(800.0, 40.0), pos2(1600.0, 600.0)),
        pixels_per_point: 1.0,
    };
    set_window_room(WindowRoom::Displays(vec![BARRED, second]));
    let mut windows = Vec::new();
    let _ = hear(
        &mut windows,
        &[main_screen(true)],
        vec![open(7, 1, pos2(750.0, 0.0))],
        None,
        Pos2::ZERO,
    );
    follow_openers(&mut windows, &[main_screen(true)]);
    let areas = [areas_of(&windows[0])];
    keep_in_work_areas(&mut windows, None, &areas);

    // Opened from the first but mostly over the second: laid out at the second's pixels, its
    // views anchored there, and its grip kept on the second, clear of its bar.
    let request = windows[0].request();
    assert_eq!(request.metrics.raster, 1.0);
    assert_eq!(
        request.anchor_space.map(|space| space.bounds),
        Some(second.area)
    );
    assert_eq!(windows[0].rect.min, pos2(800.0, 40.0));

    // The second unplugged, it comes back to the first.
    set_window_room(WindowRoom::Displays(vec![BARRED]));
    follow_openers(&mut windows, &[main_screen(true)]);
    let areas = [areas_of(&windows[0])];
    keep_in_work_areas(&mut windows, None, &areas);
    assert_eq!(windows[0].request().metrics.raster, 2.0);
    let reach = 800.0 - be_sdk_window_stack::KEPT.x;
    assert_eq!(windows[0].rect.min, pos2(reach, 0.0));
}
