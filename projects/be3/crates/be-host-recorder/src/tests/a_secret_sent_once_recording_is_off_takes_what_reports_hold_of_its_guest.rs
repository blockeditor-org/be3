use super::*;
use crate::tests::reports_are_read_back_as_they_were_kept::moment;

#[test]
fn a_secret_sent_once_recording_is_off_takes_what_reports_hold_of_its_guest() {
    let run = Run::new("a_secret_sent_once_recording_is_off");
    // The first byte of a frame that holds a secret.
    let held = "(i32.store8 (i32.const 7) (i32.const 0x80)) (call $send)";
    let mut app = recorded(&guest(held), &run);
    app.start().unwrap();
    run.reports.mark(moment(5_000, None));
    run.reports.record(false);
    assert_eq!(run.recordings().len(), 1, "the report holds it");
    app.step().unwrap();
    assert_eq!(run.recordings(), []);
}
