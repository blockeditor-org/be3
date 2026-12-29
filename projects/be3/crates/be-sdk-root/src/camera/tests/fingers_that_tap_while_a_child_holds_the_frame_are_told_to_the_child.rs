use super::*;

/// As Ctrl+Z does, fingers that tap a card undo in it while it is edited, and else in its placer.
#[test]
fn fingers_that_tap_while_a_child_holds_the_frame_are_told_to_the_child() {
    let mut cameras = kept(PanMode::TwoFinger);
    for (taking, hears) in [
        (Vec::new(), SCREEN),
        (vec![taking(false, Vec::new())], SCREEN),
        (vec![taking(true, Vec::new())], CHILD),
    ] {
        let spec = CameraSpec {
            taking,
            ..spec(PanMode::TwoFinger)
        };
        keep(&mut cameras, vec![spec], Vec::new(), &[1]);
        assert_eq!(tap(&mut cameras, CHILD, |_| {}), [hears]);
    }
}
