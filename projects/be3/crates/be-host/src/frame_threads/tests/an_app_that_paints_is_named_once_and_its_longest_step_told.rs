use std::time::{Duration, Instant};

use be_wasm_guest_host::Steps;
use beui::native::FrameTiming;

use crate::frame_threads::FrameThreads;

#[test]
fn an_app_that_paints_is_named_once_and_its_longest_step_told() {
    let ms = Duration::from_millis;
    let steps = |thread, painted, longest| Steps {
        thread: Some(thread),
        painted,
        longest: ms(longest),
        ..Steps::default()
    };
    let timing = FrameTiming {
        refreshed: None,
        started: Instant::now(),
        updated: ms(6),
        prepared: ms(2),
        presented: ms(5),
        missed: 0,
        moves: true,
    };
    let mut threads = FrameThreads::default();

    threads.stepped(&steps(7, 100, 3));
    threads.stepped(&steps(8, 0, 40));
    threads.stepped(&steps(9, 100, 4));
    threads.stepped(&steps(7, 100, 3));
    assert_eq!(threads.painters, [7, 9], "8 painted nothing");
    assert_eq!(threads.worked(&timing), ms(8), "none held the frame up");

    threads.stepped(&steps(9, 100, 20));
    threads.stepped(&steps(9, 100, 4));
    assert_eq!(threads.worked(&timing), ms(20), "the wait ended before it");
    assert_eq!(threads.worked(&timing), ms(8), "told once");
}
