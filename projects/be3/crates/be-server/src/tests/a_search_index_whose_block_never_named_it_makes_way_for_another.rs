use super::*;
use be_block_graph::SEARCH_INDEX_TYPE;

/// The device that made the first stopped before the block it indexes named it.
#[tokio::test]
async fn a_search_index_whose_block_never_named_it_makes_way_for_another() {
    let harness = Harness::start().await;
    let mut client = harness.member("index@example.com").await;
    client.organization("index").await;
    let root = client.create_block(BlockParent::Root).await;
    for index in [Uuid::new_v4(), Uuid::new_v4()] {
        let key = Uuid::new_v4();
        let keys = KeySet {
            keys: vec![row(key, index, KeyKind::Data)],
            wrapped: Vec::new(),
        };
        client
            .create_typed(
                index,
                SEARCH_INDEX_TYPE,
                BlockParent::Block(root),
                key,
                keys,
            )
            .await;
    }
    harness.stop().await;
}
