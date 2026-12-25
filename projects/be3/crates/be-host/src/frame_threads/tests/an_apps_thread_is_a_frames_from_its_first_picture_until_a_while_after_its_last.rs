use std::time::Instant;

use be_wasm_guest_host::Steps;

use crate::frame_threads::{FrameThreads, PAUSES};

#[test]
fn an_apps_thread_is_a_frames_from_its_first_picture_until_a_while_after_its_last() {
    let steps = |thread, painted| Steps {
        thread: Some(thread),
        painted,
        ..Steps::default()
    };
    let start = Instant::now();
    let mut threads = FrameThreads::default();
    let painting = |threads: &mut FrameThreads, now| threads.painting(now).collect::<Vec<_>>();

    threads.stepped(&steps(7, 100), start);
    threads.stepped(&steps(8, 0), start);
    threads.stepped(&steps(9, 100), start);
    assert_eq!(painting(&mut threads, start), [7, 9], "8 painted nothing");

    threads.stepped(&steps(9, 100), start + PAUSES / 2);
    assert_eq!(painting(&mut threads, start + PAUSES), [9], "7 is hidden");
    threads.rest();
    assert!(painting(&mut threads, start + PAUSES).is_empty());
}
