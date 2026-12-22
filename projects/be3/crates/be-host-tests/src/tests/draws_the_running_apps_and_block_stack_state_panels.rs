use super::*;

#[test]
fn draws_the_running_apps_and_block_stack_state_panels() {
    // Under the root, the host's menu opens Running Apps and Block Stack State as tabs the
    // workspace places, which the root draws itself: the apps it runs with each screen they
    // show, and what the stack's instance says of itself.
    let mut host = HostTest::start(Options::default());
    let button = host.place("#file-tree.host-menu");
    let button = format!(
        "{:.0},{:.0}",
        button.0 + button.2 / 2.0,
        button.1 + button.3 / 2.0
    );
    host.run(&["settle"]);
    host.run(&["click", &button]);
    host.run(&["settle"]);
    host.click("#host.menu.panel.Apps");
    host.wait("Tab \"Running Apps\" selected");
    host.run(&["settle"]);
    host.snapshot("be_root_draws_the_running_apps_panel");

    host.run(&["click", &button]);
    host.run(&["settle"]);
    host.click("#host.menu.panel.BlockStack");
    host.wait("Tab \"Block Stack State\" selected");
    host.wait("Peer: Running");
    host.run(&["settle"]);
    // The dev workspace's local account, and so its organization, is made by the stack's
    // instance with `Uuid::now_v7`, whose random bits a staged app draws from the system
    // (be-wasm-host's `random_get`; only pure guests' randomness is seeded), so its ids differ
    // from run to run: only the lines under them, a list of their own, are painted.
    host.crop("#stack.state");
    host.snapshot("be_root_draws_the_block_stack_state_panel");
    host.close();
}
