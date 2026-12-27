use std::sync::mpsc;

use super::*;
use crate::tests::reports_are_read_back_as_they_were_kept::moment;

/// A frame with no head that no compression makes smaller.
fn noise(bytes: usize) -> Vec<u8> {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let words = std::iter::repeat_with(|| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state.to_le_bytes()
    });
    [0].into_iter()
        .chain(words.take(bytes / 8).flatten())
        .collect()
}

/// The newer of two reports needs less than a file may hold and both more; and a file both need is
/// in it once.
#[test]
fn a_zip_too_large_leaves_the_oldest_recordings_out() {
    let run = Run::new("a_zip_too_large_leaves_the_oldest_recordings_out");
    let module = guest("(nop)");
    let mut app = recorded(&module, &run);
    app.start().unwrap();
    let small = run.reports.mark(moment(5_000, None));
    let mut large = recorded(&module, &run);
    large.deliver(vec![noise(26_000_000)]);
    let older = run.reports.mark(moment(6_000, None));
    let zip = |reports: Vec<u64>| {
        let (zips, zipped) = mpsc::channel();
        run.reports.zip(
            reports,
            Box::new(move |zip| {
                let _ = zips.send(zip);
            }),
        );
        zipped.recv().expect("it answers").expect("it zips")
    };
    let fits = zip(vec![small]);
    assert!(fits.without.is_empty());
    let mut fits = Archive::open(fits.bytes).expect("it is a file of reports");
    let mut about = fits.reports().unwrap().remove(0).about.unwrap();
    let of = about.recordings.remove(0);
    let recording = fits.recording(&of).unwrap().recording;
    assert_eq!(steps(&mut replay(recording, &module)).len(), 1);
    let both = zip(vec![older, small]);
    assert_eq!(both.without, [older, small]);
    let read = zip::ZipArchive::new(std::io::Cursor::new(both.bytes)).expect("it is a zip");
    let mut names: Vec<_> = read.file_names().collect();
    names.sort_unstable();
    assert_eq!(names.len(), 6, "{names:?}");
    assert_eq!(names[5], "without-recordings.txt");
}
