use super::*;

/// A dialog closes as the person ends the app drawing it, here a canvas's Export with the canvas
/// itself closed, and asked for again it shows: a dialog has no place to say it stays closed.
#[test]
fn a_dialog_whose_app_was_ended_opens_again_as_it_is_asked_for() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.click("Button \"Close tab\"");
    host.gone("#infinite-canvas.canvas");
    files_does(&mut host, "host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.kill.be3.infinite-canvas");
    // Off the files, whose menu it would cover.
    host.run(&["drag", "#dock.window.grip.panel.Apps", "500,150"]);
    export(&mut host);
    // As a screen reader presses it: a pointer pressed outside the dialog closes it first.
    host.run(&["a11y", "#debug.apps.kill.be3.infinite-canvas", "click"]);
    host.gone("#export.workspace");
    host.gone("#debug.apps.kill.be3.infinite-canvas");
    export(&mut host);
    host.key("Escape");
    host.gone("#export.workspace");
    host.close();
}

fn export(host: &mut HostTest) {
    host.run(&["settle"]);
    host.run(&["click", "#file-tree.files > TreeItem \"Canvas\"", "right"]);
    host.click("#file-tree.more");
    host.click("#file-tree.export");
    host.click("#file-tree.export.png");
    host.wait("#export.workspace");
}
