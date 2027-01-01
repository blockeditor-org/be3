use std::time::Duration;

use be_host_recorder::Frame;

use crate::shown::within;

/// The frames that were on the screen at some time of a range: the last before it is, unless its
/// window closed by then.
#[test]
fn a_window_that_closed_shows_nothing_from_then_on() {
    let seconds = Duration::from_secs;
    let frame = |window, at, closed: Option<u64>| Frame {
        window,
        at: seconds(at),
        due: None,
        shown: None,
        closed: closed.map(seconds),
        steps: 1,
        size: [200.0, 100.0],
        pixels_per_point: 1.0,
        background: [0; 4],
        layers: Vec::new(),
    };
    let all = [
        (1, frame(None, 1, None)),
        (2, frame(Some(3), 2, None)),
        (3, frame(Some(3), 4, Some(5))),
        (4, frame(None, 8, None)),
    ];
    let numbers = |from, to| -> Vec<usize> {
        let shown = within(&all, (seconds(from), seconds(to)));
        shown.iter().map(|(number, _)| *number).collect()
    };
    assert_eq!(numbers(3, 4), [1, 2, 3]);
    assert_eq!(numbers(4, 6), [1, 3]);
    assert_eq!(numbers(6, 7), [1]);
    assert_eq!(numbers(40, 41), [4]);
}
