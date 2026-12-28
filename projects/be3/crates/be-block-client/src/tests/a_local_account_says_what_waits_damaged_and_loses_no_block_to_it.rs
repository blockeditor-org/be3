use be_block_content::Misread;
use be_type_text::{TextBlock, TextContent};

use super::*;

/// What a local account keeps waiting only across a crash may be damaged too. A block's making is
/// final as it was kept, so nothing is lost with that; any other change is told and discarded, and
/// the block goes on as it was before.
#[tokio::test]
async fn a_local_account_says_what_waits_damaged_and_loses_no_block_to_it() {
    let (account, organization) = (Uuid::now_v7(), Uuid::now_v7());
    let file = RefsFile::new();
    let store = MemoryStore::new();
    let open = || {
        Peer::local(
            PeerConfig::new("", identity("local@example.com"), Credentials::Header)
                .chunker(ChunkerConfig::SMALL)
                .refs(file.open()),
            account,
            organization,
            store.clone(),
        )
        .unwrap()
    };
    let (made, changed) = {
        let peer = open();
        let team = workspace(&peer, "Team").await;
        let mut notes = Vec::new();
        for _ in 0..2 {
            let note = peer
                .create::<TextContent>(BlockParent::Block(team))
                .await
                .unwrap();
            peer.save(note, &TextBlock::of("kept"), None).await.unwrap();
            notes.push(note);
        }
        // Kept as the device stopped, before they were settled.
        peer.kept_refs()
            .push(refs::Op::Create(refs::Creation {
                block: notes[0],
                content_type: TextContent::CONTENT_TYPE,
                parent: BlockParent::Block(team),
                metadata: Vec::new(),
                references: Vec::new(),
                key: Uuid::nil(),
                keys: Default::default(),
                owner_only: false,
                root: Vec::new(),
                placement: Vec::new(),
                unchecked: false,
            }))
            .unwrap();
        peer.kept_refs()
            .push(refs::Op::Define(refs::Defining {
                block: notes[1],
                metadata: Vec::new(),
                references: Vec::new(),
            }))
            .unwrap();
        peer.write_waiting().unwrap();
        (notes[0], notes[1])
    };
    file.damage_waiting(made, 0);
    file.damage_waiting(changed, 0);

    let peer = open();
    assert_eq!(peer.pending().operations, 1);
    assert_eq!(text(&peer, made).await, "kept");
    let drained = peer.drain(|_| false).await.unwrap();
    let why = Misread::Damaged;
    let block = changed;
    assert_eq!(drained, [Drained::Unread { block, why }]);
    let listed = peer.unsent();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].block, changed);
    assert!(!listed[0].unmade);

    assert_eq!(peer.discard_unsent(changed).unwrap(), [changed]);
    peer.may_edit_again(changed).unwrap();
    assert_eq!(peer.pending().operations, 0);
    let head = peer.local_head(changed);
    let saved = peer.save(changed, &TextBlock::of("on"), head).await;
    assert!(matches!(saved, Ok(Saved::Published(_))), "{saved:?}");
    assert_eq!(text(&peer, changed).await, "on");
}
