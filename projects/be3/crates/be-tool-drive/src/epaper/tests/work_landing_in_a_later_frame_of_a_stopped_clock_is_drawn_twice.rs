use super::*;

/// Under a stopped clock a tap's release and what it opens come at one moment, however long the
/// work takes for a person: the panel may have settled between the two.
#[test]
fn work_landing_in_a_later_frame_of_a_stopped_clock_is_drawn_twice() {
    let press = Tick {
        held: true,
        ..drawn(20.0, 1)
    };
    let release = Tick {
        released: true,
        ..drawn(20.0, 2)
    };
    let frames = vec![
        picture(&[]),
        picture(&block(2, 2, 8)),
        picture(&block(4, 2, 8)),
        picture(&block(6, 2, 8)),
    ];
    let whole = Recording {
        ticks: vec![drawn(0.0, 0), press.clone(), release.clone()],
        frames: frames[..3].to_vec(),
    };
    assert_eq!(whole.report(None).unwrap().problems, 0);
    let later = Recording {
        ticks: vec![drawn(0.0, 0), press, release, drawn(20.0, 3)],
        frames,
    };
    let report = later.report(None).unwrap();
    assert_eq!(report.problems, 1, "{}", report.text);
    assert!(
        report
            .text
            .contains("#1 twice: the settle at 20 ms and frame 3 at 20 ms"),
        "{}",
        report.text
    );
}
