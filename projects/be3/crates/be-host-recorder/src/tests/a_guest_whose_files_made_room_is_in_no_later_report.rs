use super::*;
use crate::tests::reports_are_read_back_as_they_were_kept::moment;

/// The guests run on, and the one that was given nothing the longest goes first.
#[test]
fn a_guest_whose_files_made_room_is_in_no_later_report() {
    let run = Run::new("a_guest_whose_files_made_room_is_in_no_later_report");
    run.reports.read();
    let module = guest("(nop)");
    let mut idle = recorded(&module, &run);
    let mut used = recorded(&module, &run);
    idle.start().unwrap();
    used.start().unwrap();
    let before = run.reports.mark(moment(5_000, None));
    let deleted = run.reports.mark(moment(6_000, None));
    let files = named(&run, before);
    let idles = run.data.0.join("reports/logs").join(&files[0].files[0]);
    let idles = std::fs::File::options().write(true).open(idles).unwrap();
    idles.set_len(300 << 20).expect("it holds nothing more");
    idles
        .set_modified(std::time::SystemTime::UNIX_EPOCH)
        .unwrap();
    // Which goes through all there is.
    run.reports.delete(vec![deleted]);
    run.reports.forget_deleted();
    run.reports.finish();
    let reports = run.reports.reports();
    assert!(reports[0].lost, "what it names went");
    idle.step().unwrap();
    used.step().unwrap();
    let after = named(&run, run.reports.mark(moment(7_000, None)));
    assert!(after[0].files.is_empty(), "{after:?}");
    assert_eq!(
        after[0].left_out.as_deref(),
        Some("the others took its room")
    );
    assert!(!after[1].files.is_empty() && after[1].left_out.is_none());
}
