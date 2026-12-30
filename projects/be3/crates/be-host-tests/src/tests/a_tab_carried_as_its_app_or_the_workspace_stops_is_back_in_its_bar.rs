use super::*;

/// A tab in the hand while its app or the workspace stops goes back to its bar, as its dock went
/// with either: letting go drops nothing, and once that has started again it is dragged as before.
#[test]
fn a_tab_carried_as_its_app_or_the_workspace_stops_is_back_in_its_bar() {
    let mut host = HostTest::start(Options::default());
    host.expect_stops();
    add_to_my_files(&mut host, "Text");
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    // Running Apps goes beside the canvas: a finger stops the apps there while the mouse holds
    // the tab.
    files_does(&mut host, "host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.crash.be3.infinite-canvas");
    host.run(&["drag", "#dock.window.grip.panel.Apps", "164,260"]);
    host.run(&["settle"]);
    let tab = "Tab \"Canvas\"";
    let carry = |host: &mut HostTest| {
        host.run(&["down", tab]);
        host.run(&["move", "930,300"]);
        host.run(&["move", "930,690"]);
        host.pause(1000);
        host.wait("#dock.drop");
    };

    let before = host.place(tab);
    let rests = |host: &mut HostTest| {
        host.run(&["settle"]);
        host.pause(1000);
        assert_eq!(host.count("#dock.drop"), 0, "nothing is left in the hand");
        assert_eq!(host.place(tab), before, "it is in its bar");
    };
    carry(&mut host);
    host.run(&["tap", "#debug.apps.crash.be3.infinite-canvas"]);
    host.run(&["up"]);
    host.wait("#infinite-canvas.canvas");
    rests(&mut host);

    carry(&mut host);
    host.run(&["tap", "#debug.apps.crash.be3.workspace-ui"]);
    host.wait("#sessions.keep");
    host.run(&["up"]);
    host.click("#sessions.keep");
    host.wait(tab);
    rests(&mut host);

    carry(&mut host);
    host.run(&["up"]);
    host.run(&["settle"]);
    host.pause(1000);
    let below = host.place(tab);
    assert!(
        below.1 > before.1 + 100.0,
        "it is dragged as before: {below:?}"
    );
    host.close();
}
