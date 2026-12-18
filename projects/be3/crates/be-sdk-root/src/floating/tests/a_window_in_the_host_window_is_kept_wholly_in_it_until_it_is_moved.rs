use super::*;

#[test]
fn a_window_in_the_host_window_is_kept_wholly_in_it_until_it_is_moved() {
    // With no desktop, windows are kept in the host's window, 800 by 600 points, which has
    // nothing past its edges. One opened reaching past its right and bottom edges is brought in
    // and shrunk from below to what is left under its top; one opened with too little room left
    // under it moves up instead. Once the person moves one, only its grip is kept within reach.
    set_window_room(WindowRoom::HostWindow);
    let mut windows = Vec::new();
    let _ = hear(
        &mut windows,
        &[main_screen(true)],
        vec![
            open_at(
                7,
                1,
                pos2(700.0, 300.0),
                vec2(200.0, 400.0),
                WindowLevel::Normal,
            ),
            open_at(
                8,
                2,
                pos2(40.0, 550.0),
                vec2(200.0, 300.0),
                WindowLevel::Normal,
            ),
        ],
        None,
        Pos2::ZERO,
    );
    let areas: Vec<_> = windows
        .iter()
        .map(|window| areas_of(window, None))
        .collect();
    keep_in_work_areas(&mut windows, None, &areas);
    let rect = |windows: &[Floating], view| {
        windows
            .iter()
            .find(|window| window.view == ViewId(view))
            .map(|window| window.rect)
    };
    assert_eq!(
        rect(&windows, 7),
        Some(Rect::from_min_size(pos2(600.0, 300.0), vec2(200.0, 300.0))),
        "brought in from the right, and shrunk from below to the room under its top"
    );
    assert_eq!(
        rect(&windows, 8),
        Some(Rect::from_min_size(pos2(40.0, 300.0), vec2(200.0, 300.0))),
        "moved up whole, with too little room under it to shrink to"
    );

    let pressed = press(&mut windows, ScreenId::opened(1), pos2(610.0, 305.0), None);
    let (_, held) = hear(
        &mut windows,
        &[main_screen(true)],
        vec![WindowRequest::BeginMove(ViewId(7))],
        pressed,
        pos2(610.0, 305.0),
    );
    let held = held.expect("the move begins");
    dragged(&mut windows, held, pos2(710.0, 305.0));
    let areas: Vec<_> = windows
        .iter()
        .map(|window| areas_of(window, None))
        .collect();
    keep_in_work_areas(&mut windows, None, &areas);
    let moved = rect(&windows, 7).expect("the window is open");
    assert!(
        moved.max.x > 800.0 && moved.min.x < 800.0 - be_sdk_window_stack::KEPT.x + 0.5,
        "moved, it may hang past the edge with its grip in reach: {moved:?}"
    );
}
