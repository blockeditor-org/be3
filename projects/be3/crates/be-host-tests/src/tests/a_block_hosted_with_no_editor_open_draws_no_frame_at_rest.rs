use super::*;

/// The frames the window draws in ten seconds of nothing, those `pause` draws as it moves the
/// clock among them.
fn at_rest(host: &mut HostTest) -> u64 {
    host.run(&["settle"]);
    host.pause(5_000);
    host.run(&["frames"]);
    host.pause(10_000);
    counted(&host.run(&["frames"]), "window")
}

/// The root paces the app of a hosted block's host component with its own frames, and draws none
/// for it once it has nothing to do.
#[test]
fn a_block_hosted_with_no_editor_open_draws_no_frame_at_rest() {
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    host.click("#file-tree.host-menu");
    host.key("Escape");
    let alone = at_rest(&mut host);
    add_to_my_files(&mut host, "Counter");
    hosts(&mut host, true);
    host.click(MORE);
    host.click(KEEP_HOSTING);
    host.click("Button \"Close tab\"");
    host.gone("#counter.value");
    // It hosts on, with no editor open.
    host.click("#file-tree.host-menu");
    host.wait("MenuItem \"Stop hosting Counter\" description=\"Hosting here now\"");
    host.key("Escape");
    assert_eq!(at_rest(&mut host), alone);
    host.close();
}
