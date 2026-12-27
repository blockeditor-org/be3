use super::*;
use crate::tests::reports_are_read_back_as_they_were_kept::moment;

/// It panicked before the secret, which is sent with nothing said before, so what it said then may
/// quote it too.
#[test]
fn what_a_guest_given_a_secret_said_as_it_stopped_is_left_out() {
    let run = Run::new("what_a_guest_given_a_secret_said_as_it_stopped_is_left_out");
    let mut first = recorded(&guest("(unreachable)"), &run);
    first.start().unwrap();
    first.step().unwrap_err();
    let fault = run.reports.take_faults().remove(0);
    run.reports.mark(moment(5_000, Some(fault)));
    let said = |run: &Run| run.reports.reports()[0].fault.clone().expect("it stopped");
    assert!(said(&run).contains("unreachable"), "{}", said(&run));

    let held = "(i32.store8 (i32.const 7) (i32.const 0x80)) (call $send)";
    let mut again = recorded(&guest(held), &run);
    again.start().unwrap();
    again.step().unwrap();
    run.reports.finish();
    assert!(!said(&run).contains("unreachable"), "{}", said(&run));
    let about = std::fs::read(run.data.0.join("reports/5000/report.json")).unwrap();
    let about = String::from_utf8(about).unwrap();
    assert!(!about.contains("unreachable"), "{about}");
}
