use be_host_root::keeper::Fault;

use super::Directory;
use crate::Reports;

#[test]
fn a_module_marks_its_faults_once_a_run() {
    let data = Directory::new("a_module_marks_its_faults_once_a_run");
    let reports = Reports::open(&data.0);
    let fault = |guest: &str| Fault {
        guest: guest.to_owned(),
        why: "it panicked".to_owned(),
    };
    for guest in ["text.wasm", "text.wasm", "canvas.wasm"] {
        reports.fault(fault(guest));
    }
    assert_eq!(
        reports.take_faults(),
        [fault("text.wasm"), fault("canvas.wasm")]
    );
    reports.fault(fault("text.wasm"));
    assert!(reports.take_faults().is_empty());
}
