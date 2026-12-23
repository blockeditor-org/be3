use crate::root::{ROOT_PASSES, another_root_pass};
use std::time::{Duration, Instant};

#[test]
fn a_host_frame_steps_the_root_again_only_for_answers_within_its_bound_and_deadline() {
    let now = Instant::now();
    let deadline = now + Duration::from_millis(4);
    assert!(
        another_root_pass(true, 1, (now, Duration::ZERO), deadline, None),
        "answers served after its frame"
    );
    assert!(
        !another_root_pass(false, 1, (now, Duration::ZERO), deadline, None),
        "nothing to take in"
    );
    assert!(
        another_root_pass(true, ROOT_PASSES - 1, (now, Duration::ZERO), deadline, None)
            && !another_root_pass(true, ROOT_PASSES, (now, Duration::ZERO), deadline, None),
        "an app that answers every answer with another call holds no frame"
    );
    assert!(
        !another_root_pass(true, 1, (deadline, Duration::ZERO), deadline, None),
        "never past the frame's deadline"
    );
    assert!(
        !another_root_pass(true, 1, (now, Duration::from_millis(5)), deadline, None),
        "nor when another pass as long as the root's work would end past it"
    );
}
