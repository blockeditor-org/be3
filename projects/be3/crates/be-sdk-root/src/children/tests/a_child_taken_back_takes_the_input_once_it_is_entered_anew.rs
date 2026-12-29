use super::*;

#[test]
fn a_child_taken_back_takes_the_input_once_it_is_entered_anew() {
    let mut children = placing(vec![up(1, entered(1))]);
    let heard = |children: &Children| {
        let child = &children.shown[0];
        let (revoked, frame_revoked) = (&children.revoked, &children.frame_revoked);
        (
            child.active(revoked, frame_revoked),
            child.taken_back(revoked, frame_revoked),
        )
    };
    assert_eq!(heard(&children), (true, None));

    children.revoke(&[Pressed {
        layer: PLACER,
        escape: false,
    }]);
    children.forget_revoked();
    assert_eq!(
        heard(&children),
        (false, 1u64.try_into().ok()),
        "taken back while placed as it was"
    );

    // Its placer, which had yet to hear it, enters it again: it was never placed otherwise.
    children.shown[0].placement.mode = entered(2);
    children.forget_revoked();
    assert_eq!(heard(&children), (true, None));
}
