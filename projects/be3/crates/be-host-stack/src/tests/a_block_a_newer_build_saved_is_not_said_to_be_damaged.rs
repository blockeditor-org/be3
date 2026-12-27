use super::*;

struct Newer;

impl BlockContent for Newer {
    const CONTENT_TYPE: Uuid = CounterContent::CONTENT_TYPE;

    /// A form of document this build does not know.
    fn encode(&self) -> Vec<u8> {
        vec![0xff; 3]
    }

    fn decode(_: &[u8]) -> Result<Self, be_block_content::ContentError> {
        Ok(Self)
    }
}

/// An update reads it, so the person is told that, and nothing offers to delete it.
#[test]
fn a_block_a_newer_build_saved_is_not_said_to_be_damaged() {
    let harness = Harness::start();
    let block = Uuid::new_v4();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts");
    runtime.block_on(async {
        let outside = harness.outside_peer().await;
        let parent = be_block_graph::BlockParent::Root;
        let made = outside.ensure::<Newer>(block, parent).await;
        made.expect("the block is created");
        let saved = outside.save(block, &Newer, None).await;
        saved.expect("a newer build's content is saved");
    });

    harness.connect();
    wait_until("loaded the graph", |shared| {
        shared.graph.ready(crate::Query::Roots)
    });
    open(block, CounterContent::CONTENT_TYPE);
    let told = crate::wait_until("found the block does not open", |shared| {
        shared
            .unreadable
            .get(&block)
            .map(|unopened| unopened.told.clone())
    });
    assert_eq!(
        told,
        "A newer version of be-host changed this. Update this device to open it."
    );
    let info = crate::app_graph::answer(be_sdk_api::BlockQuery::Block(block.into_bytes()));
    assert!(info.first().is_some_and(|info| info.unreadable.is_none()));
}
