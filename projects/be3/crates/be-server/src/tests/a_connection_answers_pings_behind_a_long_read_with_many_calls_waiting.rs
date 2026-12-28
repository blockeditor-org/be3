use super::*;

/// A client takes a server that answers no ping for gone, and would ask all of it again on the
/// next connection.
#[tokio::test]
async fn a_connection_answers_pings_behind_a_long_read_with_many_calls_waiting() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    let organization = owner.organization("slow").await;
    let block = owner.create_block(BlockParent::Root).await;

    let (started, release) = crate::store::held::hold(organization);
    let reading = read_block(&owner.peer, block);
    started.await.expect("the read reached the store");
    let waiting: Vec<_> = (0..200).map(|_| read_block(&owner.peer, block)).collect();
    owner.round_trip().await;
    release.send(()).unwrap();
    for read in std::iter::once(reading).chain(waiting) {
        let read = read.await.expect("the connection stayed open");
        assert_eq!(read.map(|summary| summary.id), Ok(block));
    }

    harness.stop().await;
}
