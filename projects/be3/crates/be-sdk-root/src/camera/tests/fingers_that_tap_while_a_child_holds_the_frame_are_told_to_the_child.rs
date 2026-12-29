use super::*;

/// As Ctrl+Z does, they undo in the card being edited, wherever on the content they tap.
#[test]
fn fingers_that_tap_while_a_child_holds_the_frame_are_told_to_the_child() {
    let mut cameras = kept(PanMode::TwoFinger);
    for (edited, hears) in [(Vec::new(), SCREEN), (vec![editing(Vec::new())], CHILD)] {
        let spec = CameraSpec {
            edited,
            ..spec(PanMode::TwoFinger)
        };
        keep(&mut cameras, vec![spec], Vec::new(), &[1]);
        for target in [SCREEN, CHILD] {
            let told: Vec<LayerId> = tap(&mut cameras, target, |_| {});
            assert_eq!(told, [hears], "tapped on {target:?}");
        }
    }
}
