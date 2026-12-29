use super::{
    a_copy_of_a_guests_memory_takes_the_place_of_what_came_before::COUNTS,
    reports_are_read_back_as_they_were_kept::moment, *,
};

/// An early mark keeps the first part of a guest's recording, and what came between it and the
/// copies of the guest's memory went.
#[test]
fn a_run_that_ended_is_replayed_from_past_what_went() {
    let limits = Limits {
        due: 0,
        rests: Duration::from_secs(3600),
        must: 0,
        long: u64::MAX,
        before: Duration::ZERO,
    };
    let run = Run::within("a_run_that_ended_is_replayed", limits);
    run.reports.read();
    run.reports.in_front(Some(&moment(0, None).device));
    let module = guest(COUNTS);
    let mut app = recorded(&module, &run);
    app.start().unwrap();
    app.step().unwrap();
    run.reports.mark(moment(5_000, None));
    let logs = run.data.0.join("reports/logs");
    let parts = || -> Vec<usize> {
        let files = found(&logs).into_iter();
        files.map(|file| file.name.part).collect()
    };
    let patience = Instant::now() + Duration::from_secs(60);
    while !matches!(parts()[..], [0, second, _, ..] if second > 1) {
        assert!(Instant::now() < patience, "it was not copied twice");
        app.step().unwrap();
    }
    run.reports.finish();

    // The host is gone at once: what is on the disk is all there is.
    let left = Directory::new("what_a_run_that_ended_left");
    for directory in ["reports/logs", "reports/5000"] {
        std::fs::create_dir_all(left.0.join(directory)).unwrap();
        for file in std::fs::read_dir(run.data.0.join(directory)).unwrap() {
            let file = Path::new(directory).join(file.unwrap().file_name());
            std::fs::copy(run.data.0.join(&file), left.0.join(&file)).unwrap();
        }
    }
    let next = Run {
        reports: Reports::open(&left.0),
        data: left,
    };
    next.reports.read();
    next.reports.finish();
    let reports = next.reports.reports();
    let ended = reports.iter().find(|report| report.fault.is_some());
    let about = named(&next, ended.expect("it is a report").id).remove(0);
    let first = &found(&next.data.0.join("reports/logs"))[0].name;
    assert_eq!(first.part, 0, "what the mark named is still there");
    assert!(!about.files.contains(&first.file()), "{:?}", about.files);

    let zip = zip(&next, vec![ended.unwrap().id]);
    let recording = Archive::open(zip.bytes).unwrap().recording(&about).unwrap();
    assert_eq!(recording.cut, None);
    let header = Header::read(&recording.recording).unwrap();
    let began = nanos(header.at + header.from.expect("it begins with a copy"));
    assert_eq!(about.began, began);
    let mut again = replay(recording.recording, &module);
    assert!(!steps(&mut again).is_empty());
    assert_eq!(again.app.copy_memory(), app.copy_memory());
}
