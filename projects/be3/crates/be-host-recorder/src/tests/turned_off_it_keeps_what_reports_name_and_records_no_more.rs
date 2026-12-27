use super::*;
use crate::tests::reports_are_read_back_as_they_were_kept::moment;

#[test]
fn turned_off_it_keeps_what_reports_name_and_records_no_more() {
    let run = Run::new("turned_off_it_keeps_what_reports_name_and_records_no_more");
    run.reports.read();
    let recorder = run.recorder();
    let start = || {
        let host = Host::on_demand(|| Err("no gpu".to_owned())).unwrap();
        let host = host.with_recorder(Some(Arc::clone(&recorder).into()));
        let mut app = host.load_bytes(&guest("(call $random)")).unwrap();
        app.start().unwrap();
        app
    };
    let mut app = start();
    let report = run.reports.mark(moment(5_000, None));
    app.step().unwrap();
    let marked = run.recording();
    let files = || {
        let left = std::fs::read_dir(run.data.0.join("reports/logs")).unwrap();
        left.count()
    };
    assert_eq!(files(), 2, "one up to the mark and one since");

    run.reports.record(false);
    run.reports.finish();
    app.step().unwrap();
    let mut later = start();
    later.step().unwrap();
    let kept = run.recording();
    assert_eq!(files(), 1);
    assert!(marked.starts_with(&kept) && marked.len() > kept.len());
    assert_eq!(steps(&mut replay(kept, &guest("(call $random)"))).len(), 1);
    run.reports.delete(vec![report]);
    run.reports.forget_deleted();
    run.reports.finish();
    assert_eq!(files(), 0);
}
