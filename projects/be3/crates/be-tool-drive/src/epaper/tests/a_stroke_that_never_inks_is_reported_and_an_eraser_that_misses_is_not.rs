use super::*;

/// Two samples, the first over a cell its frame changes, the second over one nothing changes.
fn pen_over(before: Grey, after: Grey) -> Report {
    let recording = Recording {
        ticks: vec![
            drawn(0.0, 0),
            Tick {
                held: true,
                pen: vec![(10.0, 10.0), (60.0, 10.0)],
                ..drawn(20.0, 1)
            },
        ],
        frames: vec![before, after],
    };
    recording.report(None).unwrap()
}

#[test]
fn a_stroke_that_never_inks_is_reported_and_an_eraser_that_misses_is_not() {
    let stroke = pen_over(picture(&[]), picture(&[(5, 5)]));
    assert_eq!(stroke.problems, 1, "{}", stroke.text);
    assert!(
        stroke
            .text
            .contains("#1 late ink: 1 samples are never inked, the first at"),
        "{}",
        stroke.text
    );

    let eraser = pen_over(picture(&[(5, 5)]), picture(&[]));
    assert_eq!(eraser.problems, 0, "{}", eraser.text);
    assert!(eraser.text.contains("never inked: 1"), "{}", eraser.text);
}
