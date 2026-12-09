use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_reaches_the_block_stack_through_its_instance() {
    // Where its host offers it, be-root spawns the block stack's instance, which opens the dev
    // workspace in its own directory: the session's editor and the files pane it places run
    // through it, and show as they do through be-host's own stack.
    let mut host = HostTest::start(Options {
        stack_instance: true,
        ..Options::default()
    });
    host.run(&["settle"]);
    host.snapshot("be_root_signed_in");
    host.close();
}
