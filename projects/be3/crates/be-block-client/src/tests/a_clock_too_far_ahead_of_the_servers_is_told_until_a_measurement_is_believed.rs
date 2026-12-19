use be_block_commit::DAY;

use super::*;

/// A device whose clock reads too far past the server's to believe the server's
/// (`be_block_commit::trusts_measurement`) says by how much as its session opens
/// (`Peer::clock_ahead_of_server`), which a host shows; once its clock is set right, the next
/// session's measurement is believed and it says nothing.
#[tokio::test]
async fn a_clock_too_far_ahead_of_the_servers_is_told_until_a_measurement_is_believed() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    assert_eq!(owner.clock_ahead_of_server(), None);

    owner.set_clock_ahead(240 * DAY);
    harness.reconnect(&owner, owner.token()).await;
    let ahead = owner
        .clock_ahead_of_server()
        .expect("a clock eight months ahead is told");
    assert!(
        (239 * DAY..=241 * DAY).contains(&ahead),
        "it says by about how much: {ahead}"
    );

    owner.set_clock_ahead(0);
    harness.reconnect(&owner, owner.token()).await;
    assert_eq!(
        owner.clock_ahead_of_server(),
        None,
        "set right, it is believed again and says nothing"
    );
    harness.stop().await;
}
