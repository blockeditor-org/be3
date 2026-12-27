use super::*;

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
    assert_eq!(
        logs_in(zipped.bytes).len(),
        2,
        "its own and its large frame"
    );
}
