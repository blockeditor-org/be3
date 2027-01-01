use super::*;

/// A recording that goes on from a copy of the root's memory begins with what its windows showed.
#[test]
fn what_a_window_showed_reads_back_from_a_copy_on() {
    let limits = Limits {
        due: 0,
        rests: Duration::ZERO,
        must: u64::MAX,
        long: u64::MAX,
        before: Duration::ZERO,
    };
    let run = Run::within("frames-copied", limits);
    run.reports.read();
    let module = guest(COUNTS);
    let mut app = recorded(&module, &run);
    app.start().unwrap();
    let showed = window(None, vec![placed(1, 0.0, None)]);
    run.reports
        .framed(Instant::now(), None, vec![showed.clone()]);

    steps_until_copied(&run, &mut app, Duration::from_millis(5));
    let recording = run.recording();
    assert!(Header::read(&recording).unwrap().from.is_some());
    let frames = frames(&recording).unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!((frames[0].steps, made(&frames[0])), (0, showed));
}
