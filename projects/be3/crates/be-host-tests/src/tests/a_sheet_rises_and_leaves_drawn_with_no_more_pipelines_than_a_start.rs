use super::*;

/// A sheet fades what it holds into its own surface, and one of glass is cut out of its scrim alone:
/// neither needs a layer. A layer is drawn in two more passes a frame, with pipelines the driver
/// compiles as the first sheet rises.
#[test]
fn a_sheet_rises_and_leaves_drawn_with_no_more_pipelines_than_a_start() {
    for glass in [false, true] {
        let mut host = HostTest::start(Options {
            gpu: true,
            ..Options::default()
        });
        if glass {
            turn_glass_on(&mut host);
            host.restart_on_a_phone("#display.glass");
            for page in ["#settings.display", "#file-tree.search"] {
                host.pause(600);
                host.click("#dock.back");
                host.wait(page);
            }
            host.pause(600);
            host.synced();
        }
        host.restart_on_a_phone("#file-tree.search");
        host.pause(500);
        let before = pipelines(&mut host);
        host.run(&["step", "on"]);
        host.run(&["--no-settle", "tap", "#dock.menu"]);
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
        assert_eq!(pipelines(&mut host), before, "of glass: {glass}");
        host.close();
    }
}

/// How many pipelines the driver has compiled, as the performance report says.
fn pipelines(host: &mut HostTest) -> u32 {
    let report = host.run(&["performance"]);
    let (before, _) = (report.split_once(" pipelines made")).expect("the report counts them");
    before.rsplit(' ').next().unwrap().parse().unwrap()
}
