use std::time::Instant;

use super::*;

#[test]
fn a_thread_frames_wait_for_is_named_once_and_its_longest_step_told() {
    let ms = Duration::from_millis;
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

    threads.worked_on(7, ms(3));
    threads.worked_on(9, ms(4));
    threads.worked_on(7, ms(3));
    assert_eq!(threads.waited_for, [7, 9]);
    assert_eq!(threads.worked(&timing), ms(8), "none held the frame up");

    threads.worked_on(9, ms(20));
    threads.worked_on(9, ms(4));
    assert_eq!(threads.worked(&timing), ms(20), "the wait ended before it");
    assert_eq!(threads.worked(&timing), ms(8), "told once");
}
