use super::*;

const CRASH: &str = "#debug.apps.crash.be3.infinite-canvas";
const CLOSED: &str = "Canvas stopped 3 times showing this: It was crashed";

/// Crashes the canvas's app, once it shows the canvas.
fn crash(host: &mut HostTest) {
    host.wait("#infinite-canvas.canvas");
    host.wait(CRASH);
    host.run(&["settle"]);
    host.click(CRASH);
}

/// A block is opened again after its app stopped, but for one that stops it each time: its tab
/// then says so, with a button to try it again, and nothing of it runs meanwhile.
#[test]
fn a_block_whose_app_keeps_stopping_stays_closed_until_it_is_tried_again() {
    let mut host = HostTest::start(Options::default());
    host.expect_stops();
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.Apps");
    for _ in 0..3 {
        crash(&mut host);
    }
    host.wait(CLOSED);
    host.gone(CRASH);
    assert!(!host.tree().contains("Alert "), "and no toast says it too");
    host.click("#dock.panel.Apps.close");
    host.run(&["settle"]);
    host.crop("#workspace.block");
    host.snapshot("a_block_whose_app_keeps_stopping_stays_closed_until_it_is_tried_again");
    host.click("#editor.child.reopen");
    host.wait("#infinite-canvas.canvas");
    host.gone(CLOSED);
    host.close();
}
