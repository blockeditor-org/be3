use super::*;

/// Its bytes hold its targets sorted, and its references give them as it was made with them: as a
/// document's list one added to it last until it is loaded again.
struct Pinned(Vec<Uuid>);

impl BlockContent for Pinned {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x11_12);

    fn encode(&self) -> Vec<u8> {
        let mut sorted = self.0.clone();
        sorted.sort_unstable();
        sorted
            .iter()
            .flat_map(|target| target.into_bytes())
            .collect()
    }

    fn decode(_: &[u8]) -> Result<Self, ContentError> {
        Ok(Self(Vec::new()))
    }

    fn references(&self) -> Vec<Uuid> {
        self.0.clone()
    }
}

#[tokio::test]
async fn a_save_whose_references_only_come_in_another_order_makes_no_head() {
    let harness = Harness::start().await;
    let peer = harness.owner("author@example.com").await;
    let block = peer.create::<Pinned>(BlockParent::Root).await.unwrap();
    let (one, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let first = Pinned(vec![one, other]);
    peer.save(block, &first, None).await.unwrap();
    let head = peer.local_head(block);

    let again = Pinned(vec![other, one]);
    let saved = peer.save(block, &again, head).await.unwrap();
    assert_eq!(saved, Saved::Unchanged(head.unwrap()));

    harness.stop().await;
}
