use super::*;

/// The first sample is inked in the frame that took it, the second only a frame later.
#[test]
fn pen_latency_counts_the_frames_until_ink_covers_each_sample() {
    let pen = |ms, frame, x: f32| Tick {
        held: true,
        pen: vec![(x, 10.0)],
        ..drawn(ms, frame)
    };
    let recording = Recording {
        ticks: vec![
            drawn(0.0, 0),
            pen(20.0, 1, 10.0),
            pen(40.0, 2, 40.0),
            drawn(60.0, 3),
        ],
        frames: vec![
            picture(&[]),
            picture(&[(5, 5)]),
            picture(&[(5, 5), (6, 5)]),
            picture(&[(5, 5), (6, 5), (20, 5)]),
        ],
    };
    let report = recording.report(None).unwrap().text;
    assert!(
        report.starts_with(
            "Pen: 2 samples; frames until inked: 1 after 0, 1 after 1; median 20 ms, longest 20 ms; never inked: 0"
        ),
        "{report}"
    );
    assert!(
        report.contains(
            "#1 late ink: 1 samples are inked only in a later frame than theirs, the first at"
        ),
        "{report}"
    );
}
