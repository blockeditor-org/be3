use super::*;

/// A sheet fades what it holds into its own surface, which needs no layer: a layer is drawn in two
/// more passes a frame, with pipelines the driver compiles as the first sheet rises.
#[test]
fn a_sheet_rises_and_leaves_drawn_with_no_more_pipelines_than_a_start() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    host.restart_on_a_phone("Pane \"Files\"");
    host.wait("#file-tree.host-menu");
    host.pause(500);
    let before = pipelines(&mut host);
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "tap", "#file-tree.host-menu"]);
    for _ in 0..30 {
        host.pause(8);
    }
    assert!(host.shown("#sheet.handle"));
    host.run(&["--no-settle", "key", "Escape"]);
    for _ in 0..30 {
        host.pause(8);
    }
    host.run(&["step", "off"]);
    host.gone("#sheet.handle");
    assert_eq!(pipelines(&mut host), before);
    host.close();
}

/// How many pipelines the driver has compiled, as the performance report says.
fn pipelines(host: &mut HostTest) -> u32 {
    let report = host.run(&["performance"]);
    let (before, _) = (report.split_once(" pipelines made")).expect("the report counts them");
    before.rsplit(' ').next().unwrap().parse().unwrap()
}
