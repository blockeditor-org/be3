use super::*;

#[test]
fn an_active_child_that_gave_its_frame_back_reads_inactive_to_its_placer() {
    // An active and a live child, both taking their placer's frame.
    let mut children = placing(vec![up(1, ChildMode::Active(1)), up(2, ChildMode::Live)]);
    children.shown[0].framing = true;
    let active = |children: &Children, index: usize| {
        children.shown[index].active(&children.revoked, &children.frame_revoked)
    };
    assert!(active(&children, 0) && active(&children, 1));

    // Escape in the placer gives the frame back, as the framework's exit in the child does: its
    // placer hears the active child let go, so a canvas demotes it and a click promotes it
    // again, as under be-host. The live child stays active, as it always is.
    children.revoke(&[Pressed {
        layer: PLACER,
        escape: true,
    }]);
    assert!(
        children
            .frame_revoked
            .contains_key(&(EditorInstanceId(1), ViewId::MAIN, ChildId(1)))
    );
    assert!(!active(&children, 0), "the active child reads let go");
    assert!(active(&children, 1), "the live child reads active still");
}
