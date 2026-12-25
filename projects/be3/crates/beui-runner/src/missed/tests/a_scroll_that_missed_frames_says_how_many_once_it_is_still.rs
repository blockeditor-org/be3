use super::*;

#[test]
fn a_scroll_that_missed_frames_says_how_many_once_it_is_still() {
    let refresh = Duration::from_micros(8_333);
    let start = Instant::now();
    let mut missed = Missed::default();
    let mut vain = Vec::new();
    let mut scroll = |refreshes: &[u32]| {
        let (last, moving) = refreshes.split_last().expect("a frame");
        for at in moving {
            let took = Duration::from_millis(u64::from(*at));
            let (passed, line) = missed.frame(start + refresh * *at, took, refresh, true);
            vain.push(passed);
            assert_eq!(line, None);
        }
        let (passed, line) =
            missed.frame(start + refresh * *last, Duration::ZERO, refresh, false);
        vain.push(passed);
        line
    };
    assert_eq!(scroll(&[0, 1, 2, 3]), None, "a smooth one says nothing");
    assert_eq!(
        scroll(&[100, 101, 104, 105, 107]).as_deref(),
        Some(
            "beui: 5 frames one after another missed 3 refreshes at 120 Hz, the longest took 105.0 ms"
        ),
        "and the time between two is not counted"
    );
    assert_eq!(
        vain,
        [0, 0, 0, 0, 0, 0, 2, 0, 1],
        "each frame says how many passed in vain before it"
    );
}
