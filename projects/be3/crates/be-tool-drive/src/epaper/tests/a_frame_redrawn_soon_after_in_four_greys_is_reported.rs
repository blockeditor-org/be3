use super::*;

/// A placeholder shown for one frame and replaced by what loaded, with nothing held or
/// animating: the panel draws both in four greys, one over the other.
#[test]
fn a_frame_redrawn_soon_after_in_four_greys_is_reported() {
    let recording = Recording {
        ticks: vec![drawn(0.0, 0), drawn(20.0, 1), drawn(40.0, 2)],
        frames: vec![
            picture(&[]),
            picture(&block(2, 2, 8)),
            picture(&block(4, 2, 8)),
        ],
    };
    let report = recording.report(None).unwrap().text;
    assert!(
        report.contains("2 changing frames: 0 fast, 2 heavy"),
        "{report}"
    );
    assert!(
        report.contains("#1 twice: frame 1 at 20 ms and frame 2 at 40 ms"),
        "{report}"
    );
    assert!(
        report.contains("#2 short-lived: heavy frame 1 at 20 ms is drawn over by heavy frame 2"),
        "{report}"
    );
}
