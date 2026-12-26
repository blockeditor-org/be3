use super::{a_frame_past_its_deadline_draws_without_the_child_it_waits_for::late, *};

/// A window nobody sees draws no frames, which step the root otherwise: told of it, the root and
/// its child still do what they were at, such as saving, before the host may be ended.
#[test]
fn an_unseen_root_takes_in_what_its_child_answers_with_no_frame_drawn() {
    let mut root = root_unpaced().with_patience(PATIENT);
    assert_eq!(shown(&late(&mut root, 1, Instant::now())), vec![ROOT_LAYER]);
    root.leave(PATIENT).expect("the root hears it");
    assert_eq!(root.core.apps_unsettled(), None);
}
