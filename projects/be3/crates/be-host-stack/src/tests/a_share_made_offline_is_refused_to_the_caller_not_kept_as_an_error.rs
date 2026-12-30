use super::*;

/// Sharing needs the server's say, so offline it is not kept for later: the caller hears the
/// refusal, to show where the person shared, and the host keeps no error of it.
#[test]
fn a_share_made_offline_is_refused_to_the_caller_not_kept_as_an_error() {
    let mut harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    written(block, "a note");
    flush_and_send();
    harness.stop_server();
    wait_until("noticed the server was gone", |shared| !shared.connected);

    let runtime = runtime();
    let shared = set_access(block, Uuid::new_v4(), be_block_graph::Access::View);
    assert_eq!(
        runtime.block_on(shared),
        Err(
            "You're offline. Sharing changes need a connection; try again once you're back online."
                .to_owned()
        )
    );
    assert_eq!(
        runtime.block_on(leave(block)),
        Err(
            "You're offline. Leaving needs a connection; try again once you're back online."
                .to_owned()
        )
    );
    assert_eq!(
        runtime.block_on(approve_pairing(1, be_block_keys::pairing_code())),
        Err(
            "You're offline. Adding a device needs a connection; try again once you're back \
             online."
                .to_owned()
        )
    );
    assert_eq!(
        runtime.block_on(list_share_links(block)),
        Err(
            "This needs a connection to the server. Try again once be-host is back online."
                .to_owned()
        )
    );
    // What the host does say offline is that it lost its connection, not either refusal.
    assert!(
        status()
            .error
            .is_none_or(|error| !error.contains("You're offline")),
        "a refusal is not the host's error: {:?}",
        status().error
    );
}
