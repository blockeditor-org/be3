use super::*;

#[test]
fn a_fullscreen_window_is_left_over_the_bars_its_opener_keeps_others_clear_of() {
    // On a desktop whose bar along the bottom insets its work area, a fullscreen window (a dock
    // tab shown full screen) covers the whole display, bar and all, while a normal window opened
    // the same is fitted to the work area.
    set_window_room(WindowRoom::Displays);
    let mut windows = Vec::new();
    let _ = hear(
        &mut windows,
        &[main_screen(true)],
        vec![
            open_at(
                7,
                1,
                pos2(0.0, 0.0),
                vec2(800.0, 600.0),
                WindowLevel::Fullscreen,
            ),
            open_at(
                8,
                2,
                pos2(0.0, 0.0),
                vec2(800.0, 600.0),
                WindowLevel::Normal,
            ),
        ],
        None,
        Pos2::ZERO,
    );
    let work = Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 560.0)));
    let areas: Vec<_> = windows
        .iter()
        .map(|window| areas_of(window, work))
        .collect();
    keep_in_work_areas(&mut windows, None, &areas);
    let rect = |view| {
        windows
            .iter()
            .find(|window| window.view == ViewId(view))
            .map(|window| window.rect)
    };
    assert_eq!(
        rect(7),
        Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
        "the fullscreen window covers the display"
    );
    assert_eq!(
        rect(8).map(|rect| rect.max.y),
        Some(560.0),
        "the normal window is fitted above the bar"
    );
}
