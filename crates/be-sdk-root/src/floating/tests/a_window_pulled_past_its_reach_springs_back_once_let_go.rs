use super::*;

#[test]
fn a_window_pulled_past_its_reach_springs_back_once_let_go() {
    // Its opener keeps a bar 40 points tall along its bottom. Moved down until its grip is past
    // the work area, the window follows the pointer on a rubber band, less far than the pointer
    // went; let go, it springs back on the frames after, and comes to rest with its grip on the
    // work area again, wanted there.
    set_window_room(WindowRoom::Displays);
    let mut windows = Vec::new();
    let _ = hear(
        &mut windows,
        &[main_screen(true)],
        vec![open(7, 1, pos2(40.0, 300.0))],
        None,
        Pos2::ZERO,
    );
    let pressed = press(&mut windows, ScreenId::opened(1), pos2(50.0, 305.0), None);
    let (_, held) = hear(
        &mut windows,
        &[main_screen(true)],
        vec![WindowRequest::BeginMove(ViewId(7))],
        pressed,
        pos2(50.0, 305.0),
    );
    let mut held = held.expect("the move begins");
    let work = Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 560.0)));
    let areas = [areas_of(&windows[0], work)];
    let mut spring = Sprung::default();
    spring.grab(&mut windows, &mut held, &areas);
    let reach = 560.0 - be_sdk_window_stack::KEPT.y;
    let frame = Duration::from_millis(16);
    for step in 1..=4u32 {
        let at = pos2(50.0, 305.0 + 100.0 * step as f32);
        drag(&mut windows, held, at, &mut spring, &areas, frame * step);
    }
    let pulled = windows[0].rect.min.y;
    assert!(
        pulled > reach && pulled < 700.0,
        "the window follows on the band, past its reach but short of the pointer: {pulled}"
    );
    assert_eq!(spring.settling(), Some(ViewId(7)));
    assert!(!spring.moving(), "held, it does not spring back");

    spring.release(frame * 4);
    assert!(spring.moving(), "let go, it springs back");
    let mut now = frame * 4;
    let mut frames = 0;
    while spring.moving() && frames < 200 {
        now += frame;
        frames += 1;
        spring.step(&mut windows, &areas, now);
    }
    assert!(frames > 1, "it springs back over frames, not at once");
    assert_eq!(spring.settling(), None, "it comes to rest");
    assert_eq!(
        windows[0].rect.min.y, reach,
        "with its grip on the work area"
    );
    assert_eq!(
        windows[0].wanted.min.y, reach,
        "wanted where it came to rest"
    );
}
