use super::*;

const MILLISECOND: Duration = Duration::from_millis(1);
const REFRESH: Duration = Duration::from_micros(4_167);

#[test]
fn a_wait_the_host_settled_itself_measures_its_composite_at_240_hz() {
    let mut clock = FrameClock::default();
    let start = Duration::from_secs(5);
    // Unmeasured, the host's own work is taken as 4 ms: more than a 240 Hz refresh, so the
    // deadline is set for the present after next.
    clock.begin_frame(Some(start + REFRESH), Some(REFRESH), None);
    assert_eq!(
        clock.deadline(1, false, start),
        start + 2 * REFRESH - UNMEASURED_COMPOSITE - SUBMIT_MARGIN
    );
    // A root's frame, which be-host waited on itself, settled 1 ms in, and the window's frame was
    // prepared 1 ms after that.
    clock.settled(start, start + MILLISECOND, false);
    let next = start + REFRESH;
    clock.begin_frame(
        Some(next + REFRESH),
        Some(REFRESH),
        Some(start + 2 * MILLISECOND),
    );
    assert_eq!(
        clock.deadline(2, false, next),
        next + REFRESH - MILLISECOND - SUBMIT_MARGIN,
        "the next deadline leaves room for the measured millisecond, in this refresh"
    );
}
