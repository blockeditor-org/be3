use super::*;

/// Until then it can be brought back. The file that could not be saved elsewhere holds it too, so
/// that goes with it.
#[test]
fn a_report_deleted_goes_once_it_is_forgotten_or_at_the_next_start() {
    let data = Directory::new("a_report_deleted_goes_once_it_is_forgotten");
    let reports = Reports::open(&data.0);
    let marks = [1_000, 2_000, 3_000].map(|at| reports.mark(moment(at, None)));
    let [first, second, third] = marks;
    reports.keep(b"a zip".to_vec(), Box::new(|_| ()));
    let there = |report: u64| data.0.join(format!("reports/{report}")).exists();
    let zip = data.0.join("reports").join(be_host_root::keeper::ZIP);
    reports.delete(vec![first, second]);
    reports.restore(second);
    reports.finish();
    let deleted = reports.reports();
    let deleted = deleted.iter().map(|report| (report.id, report.deleted));
    let expected = [(third, false), (second, false), (first, true)];
    assert_eq!(deleted.collect::<Vec<_>>(), expected);
    assert!(there(first) && zip.exists());
    reports.forget_deleted();
    reports.finish();
    assert_eq!(reports.reports().len(), 2);
    assert!(!there(first) && there(second) && !zip.exists());

    reports.delete(vec![second]);
    reports.finish();
    assert!(there(second));
    drop(reports);
    // Which nobody asks anything.
    let reports = Reports::open(&data.0);
    reports.finish();
    let left: Vec<_> = reports.reports().iter().map(|report| report.id).collect();
    assert_eq!(left, [third]);
    assert!(!there(second) && !data.0.join("reports/deleted.json").exists());
}
