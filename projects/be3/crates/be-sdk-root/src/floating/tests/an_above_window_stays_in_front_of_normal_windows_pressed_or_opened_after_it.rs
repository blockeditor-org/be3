use super::*;

#[test]
fn an_above_window_stays_in_front_of_normal_windows_pressed_or_opened_after_it() {
    // A window opened above the others (a desktop's notice) stays in front of a normal window
    // opened after it, and of one a press raises, as be-host's desktop keeps it.
    let mut windows = Vec::new();
    let _ = hear(
        &mut windows,
        &[main_screen(true)],
        vec![
            open_at(
                7,
                1,
                pos2(40.0, 30.0),
                vec2(200.0, 100.0),
                WindowLevel::Normal,
            ),
            open_at(
                8,
                2,
                pos2(60.0, 50.0),
                vec2(200.0, 100.0),
                WindowLevel::Above,
            ),
            open_at(
                9,
                3,
                pos2(80.0, 70.0),
                vec2(200.0, 100.0),
                WindowLevel::Normal,
            ),
        ],
        None,
        Pos2::ZERO,
    );
    let order = |windows: &[Floating]| {
        windows
            .iter()
            .map(|window| window.view.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        order(&windows),
        [7, 9, 8],
        "opened after it, a normal window opens beneath it"
    );
    press(&mut windows, ScreenId::opened(1), pos2(50.0, 35.0), None);
    assert_eq!(
        order(&windows),
        [9, 7, 8],
        "pressed, a normal window comes in front of the normal ones only"
    );
}
