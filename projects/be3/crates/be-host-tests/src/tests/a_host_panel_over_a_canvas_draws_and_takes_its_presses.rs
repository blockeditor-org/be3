use super::*;

/// A host panel floats over the workspace's tabs: opened over a canvas, whose dock joined to the
/// workspace's draws its bodies in views of the canvas's own, it is drawn over them and a press
/// on its button is its own, as one on its bar is the workspace's.
#[test]
fn a_host_panel_over_a_canvas_draws_and_takes_its_presses() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.crash.be3.file-tree");
    host.run(&["settle"]);
    // Without the lines under each app, which number the instances and surfaces.
    host.crop("152,92,556,108");
    host.snapshot("a_host_panel_over_a_canvas_draws_and_takes_its_presses");
    host.click("#debug.apps.crash.be3.file-tree");
    host.wait("It was crashed from be-host's Running Apps panel.");
    // Its close button is the workspace's, over the canvas's body.
    host.click("#dock.panel.Apps.close");
    host.gone("#dock.panel.Apps.close");
    host.close();
}
