use super::*;

/// A stroke drawn while the pen is down is drawn fast, frame after frame, and settles in one
/// heavy redraw a quiet spell after the pen lifts.
#[test]
fn frames_drawn_while_the_pen_is_held_are_fast_and_settle_once() {
    let held = |ms, frame| Tick {
        held: true,
        ..drawn(ms, frame)
    };
    let recording = Recording {
        ticks: vec![
            drawn(0.0, 0),
            held(20.0, 1),
            held(40.0, 2),
            Tick {
                ms: 60.0,
                released: true,
                ..Tick::default()
            },
            Tick {
                ms: 300.0,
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
    assert!(report.contains("     160  settle"), "{report}");
    assert!(report.ends_with("Problems:\n  none\n"), "{report}");
}
