use super::*;
use crate::{ONBOARDING_LAYER, ONBOARDING_SURFACE, SESSION_NOTICE_LAYER};

/// A block stack that starts and then answers nothing loads only for as long as an answer may
/// take: then the root says that it does not respond.
#[test]
fn a_root_whose_stack_never_answers_says_so() {
    let mut root =
        embedding_beside(|path: &str| shipped_with_stack(path, || Ok(SILENT_APP.to_vec())));
    let mut time = 1;
    let mut loaded = 0;
    let deadline = Instant::now() + PATIENT;
    // A second a frame, once it started, which takes as long as it does.
    loop {
        time += 1_000_000_000;
        let done = step(&mut root, time);
        if layer_of(&done, ONBOARDING_LAYER).is_some() {
            break;
        }
        loaded += u32::from(layer_of(&done, SESSION_NOTICE_LAYER).is_some());
        assert!(Instant::now() < deadline, "the page never showed");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(loaded > 5, "it says that it loads until then");
    time += 1;
    let done = step(&mut root, time);
    assert!(layer_of(&done, SESSION_NOTICE_LAYER).is_none());
    beui_paint_snapshot::assert_painting(
        "a_root_whose_stack_never_answers_says_so",
        painting_of(&mut root, &mut time, ONBOARDING_SURFACE),
    );
}
