use be_host_root::keeper::Fault;

use super::*;
use crate::tests::reports_are_read_back_as_they_were_kept::moment;

/// Those that nobody wrote in are kept up to a number of them, and none while it does not record.
#[test]
fn a_module_marks_its_faults_once_a_run() {
    let run = Run::new("a_module_marks_its_faults_once_a_run");
    let reports = &run.reports;
    let fault = |guest: &str| Fault {
        guest: guest.to_owned(),
        why: "it panicked".to_owned(),
    };
    for guest in ["text.wasm", "text.wasm", "canvas.wasm"] {
        reports.fault(fault(guest));
    }
    let faults = reports.take_faults();
    assert_eq!(faults, [fault("text.wasm"), fault("canvas.wasm")]);
    reports.fault(fault("text.wasm"));
    assert!(reports.take_faults().is_empty());

    let first = reports.mark(moment(1_000, Some(fault("text.wasm"))));
    reports.write(first, "it closed".to_owned());
    for at in 2..14 {
        reports.mark(moment(at * 1_000, Some(fault("text.wasm"))));
    }
    let left = reports.reports().into_iter().map(|report| report.id);
    let left: Vec<u64> = left.collect();
    assert_eq!(left.len(), 11);
    assert_eq!((left[9], left[10]), (4_000, first));

    reports.record(false);
    reports.fault(fault("sheet.wasm"));
    assert!(reports.take_faults().is_empty());
}
