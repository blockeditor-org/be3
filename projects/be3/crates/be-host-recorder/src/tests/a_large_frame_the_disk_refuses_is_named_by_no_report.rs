use super::*;
use crate::{
    large,
    tests::reports_are_read_back_as_they_were_kept::moment,
};

#[test]
fn a_large_frame_the_disk_refuses_is_named_by_no_report() {
    let run = Run::new("a_large_frame_the_disk_refuses_is_named_by_no_report");
    let module = guest("(call $send)");
    let mut app = recorded(&module, &run);
    app.start().unwrap();
    run.reports.finish();
    let logs = run.data.0.join("reports/logs");
    let of = logs::found(&logs)[0].name.run;
    let frame = noise(0, 100_000);
    // Nothing is written where a directory is.
    let path = logs.join(large::file(of, large::key(&frame)));
    std::fs::create_dir(&path).expect("a directory");
    app.deliver(vec![frame]);
    app.step().unwrap();
    run.reports.finish();
    let marked = named(&run, run.reports.mark(moment(5_000, None)));
    assert_eq!(marked[0].left_out.as_deref(), Some("the disk refused it"));
    let larges = |file: &&String| file.contains("large");
    assert_eq!(marked[0].files.iter().find(larges), None);
}
