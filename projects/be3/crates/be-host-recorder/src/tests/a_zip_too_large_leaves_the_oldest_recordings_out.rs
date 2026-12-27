use super::*;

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
    let mut packed = Archive::open(zip(&run, vec![newer]).bytes).expect("it is a zip");
    let recording = packed.recording(&of[0]).expect("it is in it").recording;
    assert_eq!(steps(&mut replay(recording, &module)).len(), 2);
}
