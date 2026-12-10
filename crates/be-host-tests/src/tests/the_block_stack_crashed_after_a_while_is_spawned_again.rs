use super::*;

const CRASHED: &str = "It was crashed from be-host's Running Apps panel.";

#[test]
fn the_block_stack_crashed_after_a_while_is_spawned_again() {
    // The root's Running Apps lists the block stack's instance: crashed there once it ran half
    // a minute, the root says it stopped and spawns another in its place, which opens the
    // workspace again, where a block is made.
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    host.pause(31_000);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.panel.Apps");
    host.wait("#debug.apps.crash.be3.stack");
    host.run(&["settle"]);
    host.click("#debug.apps.crash.be3.stack");
    host.wait(&format!("The block stack stopped: {CRASHED}"));
    host.gone("is not started again");
    // Its toast dismissed once it slid in, which a test fails on otherwise (`check_stopped`).
    host.pause(500);
    host.click("Button \"Dismiss\"");
    host.pause(500);
    host.gone("The block stack stopped");
    host.key("Escape");
    host.wait("Pane \"Files\"");
    host.run(&["settle"]);
    add_to_my_files(&mut host, "Text");
    host.close();
}
