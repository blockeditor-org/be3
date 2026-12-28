use be_wasm_stack_api::NotOpened;

use super::*;

/// A device with no copy of its own to open says that its server runs another build, which it goes
/// on asking for.
#[test]
fn a_server_of_another_build_is_said_to_be_one() {
    let harness = Harness::relayed();
    let build = be_lib_build_id::current().expect("a test has a build");
    harness.relay().serve_as_another_build(build);
    harness.connect();
    wait_until("said why nothing opens", |shared| {
        (shared.failed.as_ref())
            .is_some_and(|failed| failed.why == NotOpened::OtherBuild && failed.tries.is_some())
    });
}
