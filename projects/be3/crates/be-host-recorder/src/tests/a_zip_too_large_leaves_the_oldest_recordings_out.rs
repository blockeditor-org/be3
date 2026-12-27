use super::*;
use crate::tests::reports_are_read_back_as_they_were_kept::moment;

/// The names of the files `zip` holds that are of `logs`.
fn logs_in(zip: Vec<u8>) -> Vec<String> {
    let read = zip::ZipArchive::new(std::io::Cursor::new(zip)).expect("it is a zip");
    let names = read.file_names().filter_map(|name| name.strip_prefix("logs/"));
    names.map(str::to_owned).collect()
}

/// Three guests hold more together than a file may, and any two of them less: the one that was
/// given nothing the longest is left out, of the newer report and of the older, which has the rest
/// as they are in it already.
#[test]
fn a_zip_too_large_leaves_the_oldest_recordings_out() {
    let run = Run::new("a_zip_too_large_leaves_the_oldest_recordings_out");
    let module = guest("(nop)");
    let mut guests: Vec<_> = (0..3).map(|_| recorded(&module, &run)).collect();
    // The first loaded is the last used.
    for (seed, guest) in guests.iter_mut().enumerate().rev() {
        guest.start().unwrap();
        guest.deliver(vec![noise(seed as u64, 10_000_000)]);
        guest.step().unwrap();
    }
    let older = run.reports.mark(moment(5_000, None));
    let newer = run.reports.mark(moment(6_000, None));
    let both = zip(&run, vec![older, newer]);
    assert_eq!(both.without, [newer, older]);
    let held = logs_in(both.bytes);
    let of = named(&run, newer);
    let whole = |of: &Recorded| of.files.iter().all(|file| held.contains(file));
    assert!(whole(&of[0]) && whole(&of[1]), "{held:?}");
    assert!(!of[2].files.iter().any(|file| held.contains(file)));
}

/// The two guests used last are in it however large that makes it.
#[test]
fn the_newest_report_has_the_guest_in_front_whatever_its_size() {
    let run = Run::new("the_newest_report_has_the_guest_in_front_whatever_its_size");
    let module = guest("(nop)");
    let mut app = recorded(&module, &run);
    app.start().unwrap();
    app.deliver(vec![noise(0, 26_000_000)]);
    let report = run.reports.mark(moment(5_000, None));
    let zipped = zip(&run, vec![report]);
    assert!(zipped.without.is_empty());
    assert_eq!(logs_in(zipped.bytes).len(), 2, "its own and its large frame");
}
