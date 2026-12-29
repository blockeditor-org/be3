use super::*;

use be_block_content::NAME;
use be_type_text::{TextBlock, TextContent};

/// What is written of a block whose head does not read could not be kept, as the head stays as it
/// is: it is refused before anything of it waits, rather than told as saved and gone by the next
/// start.
#[tokio::test]
async fn nothing_is_written_of_a_block_whose_kept_head_does_not_read() {
    let (account, organization) = (Uuid::now_v7(), Uuid::now_v7());
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let note = {
        let peer = local_peer_with(account, organization, &file.open(), &store);
        let folder = BlockParent::Block(workspace(&peer, "One").await);
        let note = peer.create::<TextContent>(folder).await.unwrap();
        (peer.save(note, &TextBlock::of("here"), None).await).unwrap();
        peer.write_waiting().unwrap();
        note
    };
    let damaged = rusqlite::Connection::open(&file.0)
        .unwrap()
        .execute(
            "UPDATE refs SET value = X'' WHERE kind = ?1 AND key = ?2",
            rusqlite::params![
                refs::Table::Head.code(),
                be_wasm_schema::encode(&note).unwrap()
            ],
        )
        .unwrap();
    assert_eq!(damaged, 1);

    let peer = local_peer_with(account, organization, &file.open(), &store);
    let waiting = peer.pending().operations;
    let saved = peer.save(note, &TextBlock::of("lost"), None).await;
    let error = saved.expect_err("it is not told as kept");
    assert_eq!(error.misread(), Some(Misread::Damaged));
    let named = peer.define(note, |metadata| metadata.insert(&NAME, &"lost".to_owned()));
    let error = named.await.expect_err("nor is its name");
    assert_eq!(error.misread(), Some(Misread::Damaged));
    assert_eq!(peer.pending().operations, waiting);
    assert_eq!(peer.local_head(note), None);
}
