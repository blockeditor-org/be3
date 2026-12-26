use super::*;
use be_block_graph::THUMBNAIL_TYPE;

/// Any editor of a block may write its thumbnail, so one commit of it holds at most
/// `max_thumbnail_bytes` (`MAX_THUMBNAIL_BYTES`), as a search index's is capped.
#[tokio::test]
async fn a_thumbnail_is_capped_by_the_bytes_its_commit_holds() {
    const CAP: u64 = 16 * 1024;
    let harness = Harness::configured(ServerConfig {
        max_thumbnail_bytes: CAP,
        ..ServerConfig::OPEN
    })
    .await;
    let mut client = harness.member("pictures@example.com").await;
    let account = client.id();
    client.organization("pictures").await;
    let author = Author::new(account);
    let root = client.create_block(BlockParent::Root).await;
    let note = client.create_block(BlockParent::Block(root)).await;
    let thumbnail = Uuid::new_v4();
    let key = Uuid::new_v4();
    client
        .create_typed(
            thumbnail,
            THUMBNAIL_TYPE,
            BlockParent::Block(note),
            key,
            KeySet {
                keys: vec![row(key, thumbnail, KeyKind::Data)],
                wrapped: Vec::new(),
            },
        )
        .await;
    let now = be_block_commit::now_milliseconds();

    let (small, small_chunks) = author.compose(b"a small picture\n", now, None);
    let published = client
        .publish(&author, thumbnail, small, small_chunks, None, now)
        .await;
    assert!(published.is_ok(), "{published:?}");

    // Bytes that do not compress, past the cap.
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let large: Vec<u8> = (0..CAP + 16 * 1024)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 24) as u8
        })
        .collect();
    let (grown, grown_chunks) = author.compose(&large, now, Some(small));
    let refused = client
        .publish(&author, thumbnail, grown, grown_chunks, Some(small), now)
        .await;
    assert!(refused_as(&refused, ErrorCode::OverQuota), "{refused:?}");
    harness.stop().await;
}
