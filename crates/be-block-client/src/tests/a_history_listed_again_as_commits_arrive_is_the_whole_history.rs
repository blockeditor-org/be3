use super::*;

use be_type_text::{TextBlock, TextContent};

fn local(
    account: Uuid,
    organization: Uuid,
    refs: &refs::RefsDb,
    store: &MemoryStore,
) -> Peer<MemoryStore> {
    Peer::local(
        PeerConfig::new("", identity("local@example.com"), Credentials::Header)
            .chunker(ChunkerConfig::SMALL)
            .refs(refs.clone()),
        account,
        organization,
        store.clone(),
    )
    .unwrap()
}

/// The history a device holds is listed again after each commit (a version history open
/// while a text is typed into), each walk taking up the last: what it lists is still the whole
/// history, oldest first, with the head marked, as a fresh walk from a peer just started lists it.
#[tokio::test]
async fn a_history_listed_again_as_commits_arrive_is_the_whole_history() {
    let (account, organization) = (Uuid::now_v7(), Uuid::now_v7());
    let refs = refs::RefsDb::memory();
    let store = MemoryStore::new();
    let peer = local(account, organization, &refs, &store);
    let team = workspace(&peer, "Team").await;
    let note = peer
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    let listed = |history: Vec<be_block_protocol::HistoryEntry>| {
        history
            .iter()
            .map(|entry| (entry.commit, entry.head))
            .collect::<Vec<_>>()
    };
    let mut commits = Vec::new();
    let mut head = None;
    for word in ["one", "two", "three", "four"] {
        let Ok(Saved::Published(commit)) = peer.save(note, &TextBlock::of(word), head).await
        else {
            panic!("a local commit was not final");
        };
        head = Some(commit);
        commits.push(commit);
        let history = listed(peer.history(note).await.unwrap());
        let expected: Vec<_> = commits
            .iter()
            .map(|commit| (*commit, Some(*commit) == head))
            .collect();
        assert_eq!(history, expected, "after {word}");
    }
    let walked = listed(peer.history(note).await.unwrap());
    drop(peer);
    let again = local(account, organization, &refs, &store);
    assert_eq!(
        listed(again.history(note).await.unwrap()),
        walked,
        "a fresh walk, on a peer just started, lists the same"
    );
}
