use be_block_graph::Access;

use super::*;

/// A history asked after the cursor a listing answered (`Query::History::since`) holds only the
/// entries added since; one asked after a cursor the server does not hold is answered whole.
/// Either way it is refused to a member who no longer may view the block.
#[tokio::test]
async fn a_history_asked_after_a_cursor_answers_what_changed_to_who_may_view_it() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    owner.personal().await;
    let author = Author::new(owner.id());
    let mut viewer = harness.member("viewer@example.com").await;
    let viewer_id = viewer.id();
    viewer.personal().await;
    let link = owner.link().await;
    let accepted = viewer.accept(link, &[]).await;
    assert!(accepted.is_ok(), "{accepted:?}");

    let block = owner.create_block(BlockParent::Root).await;
    let (first, first_chunks) = author.compose(b"a first draft\n", minutes_ago(3), None);
    let _ = owner
        .publish(&author, block, first, first_chunks, None, minutes_ago(3))
        .await;
    let granted = owner.grant(block, viewer_id, Access::View).await;
    assert!(granted.is_ok(), "{granted:?}");

    let listed = viewer.history_since(block, None).await;
    assert!(listed.whole);
    assert_eq!(listed.head, Some(first));
    let unchanged = viewer
        .history_since(block, Some(listed.cursor.clone()))
        .await;
    assert!(
        !unchanged.whole && unchanged.entries.is_empty() && unchanged.removed.is_empty(),
        "nothing changed, but the page holds {unchanged:?}"
    );
    assert_eq!(unchanged.cursor, listed.cursor);

    let (second, second_chunks) = author.compose(b"a second draft\n", minutes_ago(1), Some(first));
    let _ = owner
        .publish(
            &author,
            block,
            second,
            second_chunks,
            Some(first),
            minutes_ago(1),
        )
        .await;
    let changed = viewer
        .history_since(block, Some(listed.cursor.clone()))
        .await;
    assert!(!changed.whole);
    assert_eq!(
        changed
            .entries
            .iter()
            .map(|entry| (entry.commit, entry.head))
            .collect::<Vec<_>>(),
        [(second, true)],
        "only the commit published since is answered, as the head"
    );
    assert_eq!(changed.head, Some(second));
    assert_ne!(changed.cursor, listed.cursor);

    let mut never = changed.cursor.clone();
    *never.last_mut().unwrap() ^= 0x80;
    let unknown = viewer.history_since(block, Some(never)).await;
    assert!(
        unknown.whole,
        "a cursor the server never answered is answered whole"
    );
    assert_eq!(
        unknown
            .entries
            .iter()
            .map(|entry| entry.commit)
            .collect::<Vec<_>>(),
        [second, first]
    );

    let revoked = owner.grant(block, viewer_id, Access::None).await;
    assert!(revoked.is_ok(), "{revoked:?}");
    let response = viewer
        .call(|peer| {
            peer.read::<be_block_protocol::HistoryPage>(be_block_protocol::Query::History {
                block,
                since: Some(changed.cursor.clone()),
            })
        })
        .await;
    assert!(
        refused_as(&response, ErrorCode::PermissionDenied)
            || refused_as(&response, ErrorCode::BlockNotFound),
        "a member who lost access read what changed: {response:?}"
    );

    harness.stop().await;
}
