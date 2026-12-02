use super::*;

/// Work that takes some real time on any machine.
fn work() -> u64 {
    (0..1_000_000u64).fold(0, |sum, value| {
        std::hint::black_box(sum ^ value.wrapping_mul(31))
    })
}

fn layout_of_a_frame() -> PerformanceTimings {
    let mut measurement = FrameMeasurement::new();
    FrameMeasurement::measure(&mut measurement.timings.layout, work);
    measurement.finish(1, 1).timings
}

/// With frames untimed, as a test runs them, a frame's timings are zero however long its work
/// takes, so a page showing them paints the same every run; timed again, they read the clock.
#[test]
fn untimed_frames_measure_no_time_whatever_their_work_takes() {
    time_frames(false);
    let untimed = layout_of_a_frame();
    time_frames(true);
    assert_eq!(untimed, PerformanceTimings::default());

    let timed = layout_of_a_frame();
    assert!(timed.layout > Duration::ZERO);
    assert!(timed.total >= timed.layout);
}
