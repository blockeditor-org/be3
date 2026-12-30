use be_wasm_stack_api::SyncState;

use super::*;

/// A device with its blocks at hand goes on without a server of another build, and says that it is
/// one and how many changes wait, not that it is offline. The server is not asked again soon, only
/// once the app is back at the front, and by then runs this build again.
#[test]
fn a_server_of_another_build_is_said_until_it_is_this_one_again() {
    let harness = Harness::relayed();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    let mut editor = Editor::<CounterContent>::attach(block);
    editor.wait("was sent the counter", |_| true);

    let build = be_lib_build_id::current().expect("a test has a build");
    harness.relay().serve_as_another_build(build);
    harness.relay().cut();
    wait_until("found a server of another build", |shared| {
        shared.other_build && !shared.connected
    });
    editor.operate(Counter::add(3));
    flush();
    wait_until("kept the edit", |shared| shared.waiting > 0);
    let sync = status().sync_state();
    assert!(
        matches!(sync, SyncState::OtherBuild(waiting) if waiting > 0),
        "{sync:?}"
    );

    harness.relay().serve_as_newer(None);
    lifecycle(be_wasm_host_types::Lifecycle::Foreground);
    wait_until("connected to a server of this build", |shared| {
        shared.connected && !shared.other_build && shared.waiting == 0
    });
    wait_for_count(block, 3);
}
