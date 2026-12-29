use super::{a_copy_of_a_guests_memory_takes_the_place_of_what_came_before::COUNTS, *};

/// Or with the one before that, which is all that is kept, if the last is of just before the mark.
#[test]
fn a_report_begins_with_the_last_copy_made_long_enough_before_its_mark() {
    for (name, before, copies) in [
        ("last-copy", Duration::ZERO, 1),
        ("copy-before", Duration::from_secs(3600), 2),
    ] {
        let run = Run::within(
            name,
            Limits {
                due: 0,
                rests: Duration::from_secs(3600),
                must: 0,
                long: u64::MAX,
                before,
            },
        );
        run.reports.read();
        let module = guest(COUNTS);
        let mut app = recorded(&module, &run);
        app.start().unwrap();
        let logs = run.data.0.join("reports/logs");
        // What came before the first copy goes with the second.
        let copied = || {
            let files = found(&logs);
            !files.is_empty() && files.iter().all(|file| file.name.part > 0)
        };
        let patience = Instant::now() + Duration::from_secs(60);
        while !copied() {
            assert!(Instant::now() < patience, "{name}: it was never copied");
            app.step().unwrap();
        }
        let report = run.reports.mark(moment(5_000, None));
        let zip = zip(&run, vec![report]).bytes;
        let mut archive = Archive::open(zip).expect("it is a zip");
        let about = archive.reports().expect("it holds one").remove(0).about;
        let of = about.expect("this build wrote it").recordings.remove(0);
        let begins = of.files.iter().filter(|file| {
            let only = Recorded {
                files: vec![(*file).clone()],
                ..Recorded::default()
            };
            let recording = archive.recording(&only).expect("it is in it").recording;
            Header::read(&recording).is_ok()
        });
        assert_eq!(begins.count(), copies, "{name}");
        let recording = archive.recording(&of).expect("it is in it").recording;
        let began = Header::read(&recording).expect("a header");
        let since = began.at + began.from.expect("it begins with a copy");
        // The header has both to the microsecond.
        assert!(of.began.abs_diff(nanos(since)) < 2_000, "{name}");
        let mut again = replay(recording, &module);
        assert_eq!(steps(&mut again).len() as u64, of.steps.unwrap(), "{name}");
        assert_eq!(again.app.copy_memory(), app.copy_memory(), "{name}");
    }
}
