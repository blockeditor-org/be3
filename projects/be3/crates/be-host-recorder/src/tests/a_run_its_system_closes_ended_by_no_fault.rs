use be_host_root::keeper;

use super::reports_are_read_back_as_they_were_kept::moment;
use super::*;
use crate::reports::LOGS;

#[test]
fn a_run_its_system_closes_ended_by_no_fault() {
    let run = Run::new("a_run_its_system_closes_ended_by_no_fault");
    keeper::keep_with(Reports::open);
    let reports = keeper::open(&run.data.0).expect("the process has a keeper");
    let runs = || logs::runs(&run.data.0.join("reports").join(LOGS)).len();
    reports.in_front(Some(&moment(0, None).device));
    reports.finish();
    assert_eq!(runs(), 1, "it would be a report");
    // As the host does once it hears that it is stopped (`Program::stopped`).
    reports.in_front(None);
    reports.finish();
    assert_eq!(runs(), 0, "at once");
}
