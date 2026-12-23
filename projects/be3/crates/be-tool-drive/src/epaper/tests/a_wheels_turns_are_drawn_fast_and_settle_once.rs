use super::*;

#[test]
fn a_wheels_turns_are_drawn_fast_and_settle_once() {
    let turned = |ms, frame| Tick {
        turned: true,
        ..drawn(ms, frame)
    };
    let recording = Recording {
        ticks: vec![
            drawn(0.0, 0),
            turned(20.0, 1),
            turned(200.0, 2),
            Tick {
                ms: 900.0,
                ..Tick::default()
            },
        ],
        frames: vec![
            picture(&[]),
            picture(&block(2, 2, 8)),
            picture(&block(2, 2, 12)),
        ],
    };
    let report = recording.report(None).unwrap().text;
    assert!(
        report.contains("2 changing frames: 2 fast, 0 heavy; 1 settles"),
        "{report}"
    );
    assert!(report.contains("     450  settle"), "{report}");
}
