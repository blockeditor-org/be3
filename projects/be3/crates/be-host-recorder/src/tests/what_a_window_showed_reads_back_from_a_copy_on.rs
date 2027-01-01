use super::*;

/// A recording that goes on from a copy of the root's memory begins with what its windows showed.
#[test]
fn what_a_window_showed_reads_back_from_a_copy_on() {
    let limits = Limits {
        due: 0,
        rests: Duration::from_millis(1),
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

    let logs = run.data.0.join("reports/logs");
    let patience = Instant::now() + Duration::from_secs(60);
    let copied = || {
        let files = found(&logs);
        !files.is_empty() && files.iter().all(|file| file.name.part > 0)
    };
    while !copied() {
        assert!(Instant::now() < patience, "it was never copied");
        std::thread::sleep(Duration::from_millis(5));
        app.step().unwrap();
    }
    let recording = run.recording();
    assert!(Header::read(&recording).unwrap().from.is_some());
    let frames = frames(&recording).unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!((frames[0].steps, made(&frames[0])), (0, showed));
}
