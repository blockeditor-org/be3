use super::*;

/// As a dialog or the lock screen opens: a key held is let go, the pointer and the fingers are
/// cancelled, a touchpad's gesture ends, and the rest of each reaches nothing, while what the one that stays holds goes on.
#[test]
fn what_a_surface_holds_ends_once_another_opens_over_it() {
    let test = canvas_with_editor();
    let mut router = Router::new(ROOT);
    let at = pos2(250.0, 250.0);
    let press = |pressed| Input::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
    };
    let finger = |phase| Input::Touch {
        id: TouchId {
            device: 0,
            finger: 1,
        },
        phase,
        pos: at,
        force: None,
    };
    let holder = targets(&router.route(&test, press(true)))[0];
    router.route(&test, finger(TouchPhase::Start));
    router.focus(Some(holder));
    router.route(&test, key(Key::A, true));
    router.focus(Some(ROOT));
    router.route(&test, key(Key::B, true));

    let ended = router.let_go(|target| target == ROOT);
    let ended: Vec<_> = ended
        .into_iter()
        .map(|routed| match routed {
            Routed::Input { target, input } => (target, input),
            Routed::Drag { .. } => panic!("nothing is carried"),
        })
        .collect();
    assert_eq!(
        ended,
        [
            (holder, key(Key::A, false)),
            (holder, Input::PointersCancelled)
        ],
        "each surface hears its pointers cancelled once"
    );
    for rest in [
        key(Key::A, false),
        Input::PointerMoved(at),
        press(false),
        finger(TouchPhase::Move),
        finger(TouchPhase::End),
    ] {
        assert_eq!(targets(&router.route(&test, rest)), []);
    }
    assert_eq!(targets(&router.route(&test, key(Key::B, false))), [ROOT]);
}
