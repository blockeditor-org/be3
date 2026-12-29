use super::*;

/// The guest used last takes most of the room, the next has more than is left, and the one that was
/// given nothing the longest fits after all, of the newer report and of the older.
#[test]
fn a_zip_leaves_out_only_the_recordings_that_do_not_fit() {
    let run = Run::new("a_zip_leaves_out_only_the_recordings_that_do_not_fit");
    let module = guest("(nop)");
    let sizes = [100_000, 3_000_000, 2_000_000];
    let mut guests = sizes.map(|size| (size, recorded(&module, &run)));
    for (seed, (size, guest)) in guests.iter_mut().enumerate() {
        guest.start().unwrap();
        guest.deliver(vec![noise(seed as u64, *size)]);
        guest.step().unwrap();
    }
    let older = run.reports.mark(moment(5_000, None));
    let newer = run.reports.mark(moment(6_000, None));
    let named = BTreeMap::from([older, newer].map(|report| (report, named(&run, report))));
    let directory = run.data.0.join("reports");
    let both = archive::write(&directory, &[older, newer], &named, 4_000_000).expect("it zips");
    assert_eq!(both.without, [newer, older]);
    assert!(both.bytes.len() < 4_000_000);
    let held = logs_in(both.bytes.clone());
    for report in [older, newer] {
        let of = named[&report].iter();
        let whole = of.map(|of| of.files.iter().all(|file| held.contains(file)));
        assert_eq!(whole.collect::<Vec<_>>(), [true, false, true], "{held:?}");
    }
    let mut packed = Archive::open(both.bytes).expect("it is a zip");
    let recording = packed.recording(&named[&newer][2]);
    let recording = recording.expect("it is in it").recording;
    assert_eq!(steps(&mut replay(recording, &module)).len(), 2);
}
