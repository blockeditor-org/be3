use super::*;

#[test]
fn a_pan_drag_takes_over_the_editors_press_until_its_release() {
    // With the mouse: the editor's press is cancelled, the moves pan, the release ends it.
    let mut cameras = kept(PanMode::OneFinger);
    let at = pos2(400.0, 300.0);
    assert_eq!(
        route(&mut cameras, SCREEN, button(at, PointerButton::Primary, true)).len(),
        1,
        "the editor hears its press"
    );
    route(&mut cameras, SCREEN, Input::PointerMoved(pos2(410.0, 300.0)));
    let cancels = keep(&mut cameras, 
        vec![spec(PanMode::OneFinger)],
        vec![(1, EditorInstanceId(2), ViewChange::PanDrag)],
        &[1],
    );
    assert_eq!(cancels.len(), 1);
    assert_eq!(cancels[0].target, SCREEN);
    assert_eq!(cancels[0].input, Input::PointersCancelled);
    assert_eq!(
        shown(&mut cameras).map(|rect| rect.min),
        Some(pos2(110.0, 0.0)),
        "it pans by how far the press moved before it was handed over"
    );
    assert!(route(&mut cameras, SCREEN, Input::PointerMoved(pos2(420.0, 310.0))).is_empty());
    assert_eq!(shown(&mut cameras).map(|rect| rect.min), Some(pos2(120.0, 10.0)));
    assert!(route(&mut cameras, SCREEN, button(pos2(420.0, 310.0), PointerButton::Primary, false)).is_empty());
    assert_eq!(
        route(&mut cameras, SCREEN, Input::PointerMoved(pos2(500.0, 310.0))).len(),
        1,
        "after the release the editor hears the pointer again"
    );
    assert_eq!(shown(&mut cameras), None);

    // With a finger: the press is cancelled as a touch.
    let mut cameras = kept(PanMode::OneFinger);
    let id = TouchId {
        device: 0,
        finger: 1,
    };
    let touch = |phase, at| Input::Touch {
        id,
        phase,
        pos: at,
        force: None,
    };
    route(&mut cameras, SCREEN, touch(TouchPhase::Start, at));
    let cancels = keep(&mut cameras, 
        vec![spec(PanMode::OneFinger)],
        vec![(1, EditorInstanceId(2), ViewChange::PanDrag)],
        &[1],
    );
    assert_eq!(cancels.len(), 1);
    assert!(matches!(
        cancels[0].input,
        Input::Touch {
            phase: TouchPhase::Cancel,
            ..
        }
    ));
    assert!(route(&mut cameras, SCREEN, touch(TouchPhase::Move, pos2(400.0, 340.0))).is_empty());
    assert_eq!(shown(&mut cameras).map(|rect| rect.min), Some(pos2(100.0, 40.0)));
    assert!(route(&mut cameras, SCREEN, touch(TouchPhase::End, pos2(400.0, 340.0))).is_empty());

    // An editor that does not pan with one finger hands nothing over.
    let mut cameras = kept(PanMode::TwoFinger);
    route(&mut cameras, SCREEN, button(at, PointerButton::Primary, true));
    let cancels = keep(&mut cameras, 
        vec![spec(PanMode::TwoFinger)],
        vec![(1, EditorInstanceId(2), ViewChange::PanDrag)],
        &[1],
    );
    assert!(cancels.is_empty());
    assert_eq!(route(&mut cameras, SCREEN, Input::PointerMoved(pos2(500.0, 300.0))).len(), 1);
}

#[test]
fn a_pan_ends_when_the_pointer_leaves_the_window() {
    let mut cameras = kept(PanMode::TwoFinger);
    let at = pos2(400.0, 300.0);
    route(&mut cameras, SCREEN, Input::PointerMoved(at));
    assert!(route(&mut cameras, SCREEN, button(at, PointerButton::Middle, true)).is_empty());
    route(&mut cameras, SCREEN, Input::PointerLeft);
    // Back over the window with the button up: the editor hears the pointer, nothing pans.
    assert_eq!(
        route(&mut cameras, SCREEN, Input::PointerMoved(pos2(450.0, 300.0))).len(),
        1
    );
    assert_eq!(shown(&mut cameras), None);
}
