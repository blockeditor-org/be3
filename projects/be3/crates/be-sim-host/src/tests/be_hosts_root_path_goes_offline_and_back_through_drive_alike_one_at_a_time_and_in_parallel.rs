use super::*;

/// What `synced` waits on in the root's files pane: the dev workspace open on the test's server.
const FILES: &str = "Pane \"Files\"";

/// The tree once be-root's stack, signed in to the test's server, came in step, went offline as
/// the server went away, and came in step again once it came back.
fn reconnected(run: Run) -> String {
    let mut running = in_host_signed_in(be_host::BE_ROOT, run, true);
    let host = &mut running.host;
    host.drive(&["wait", FILES]);
    host.drive(&["synced"]);
    let first = running.seams.connections();
    assert!(first > 0, "the stack connected to the server");
    running.seams.server().offline(true);
    let host = &mut running.host;
    host.drive(&["offline"]);
    running.seams.server().offline(false);
    let host = &mut running.host;
    host.drive(&["network"]);
    host.drive(&["synced"]);
    assert!(
        running.seams.connections() > first,
        "the stack connected again once the server came back"
    );
    running.host.drive(&["tree"])
}

/// be-host's root path in process reaches the test's server in memory: be-root's stack, signed in
/// to an account there, comes in step (`synced`, which an account on a server reaches only while
/// connected); once the server goes away (`Server::offline`, which cuts its connections), drive's
/// `offline` waits until the stack knows, and once it is back `network` and `synced` bring it in
/// step again; the same whether the rounds run their steps one at a time or all at once.
#[test]
fn be_hosts_root_path_goes_offline_and_back_through_drive_alike_one_at_a_time_and_in_parallel() {
    let expected = reconnected(Run::OneAtATime);
    assert_eq!(
        reconnected(Run::Parallel),
        expected,
        "in parallel, the same tree"
    );
}
