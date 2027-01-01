use fleet::attaching::*;

use super::*;
use crate::attach::Why;
use crate::detach::Lacking;

/// The server lists what it no longer has the bytes of, a workspace with a file in it and an older
/// version of another: both are named, and the local account gets nothing. Gone on without that, it
/// has the file that lay in the workspace, in Unfiled, and the other as it reads now. What lay in one
/// in the trash stays there.
#[test]
fn a_file_the_server_lost_is_named_and_gone_on_without() {
    let mut device = Attaching::new();
    let ([gone, kept, trashed, inside, older], lost) = device.elsewhere(async |online| {
        make_own(online).await;
        let gone = workspace(online, "gone").await;
        let kept = text(online, "kept", BlockParent::Block(gone)).await;
        list(online, gone, &[kept]).await;
        let trashed = workspace(online, "trashed").await;
        let inside = text(online, "inside", BlockParent::Block(trashed)).await;
        list(online, trashed, &[inside]).await;
        let moved = online.set_parent(trashed, BlockParent::Detached).await;
        moved.expect("it is deleted");
        let older = text(online, "older", BlockParent::Block(unfiled(online))).await;
        let head = async |block| {
            let summary = online.summary(block).await.expect("it is there");
            summary.head.expect("it was written")
        };
        // A version with a name is kept for as long as the file is.
        let content = TextBlock::new("named".to_owned()).content();
        let over = Some(head(older).await);
        let named = online.bookmark(older, &content, over, "before").await;
        named.expect("it is saved");
        let first = head(older).await;
        write(online, older, "newer").await;
        let lost = [head(gone).await, head(trashed).await, first].map(|lost| lost.hash());
        ([gone, kept, trashed, inside, older], lost)
    });
    for object in lost {
        device.lose(object);
    }
    let detached = device.run(async |accounts| {
        let detached = accounts.detach().await.expect("the server answers");
        assert!(accounts.local.held_summaries().is_empty());
        detached.err()
    });
    let mut lacking = detached.flatten().expect("they are named");
    lacking.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    let named = |block, name: &str| Lacking {
        block,
        name: Some(name.to_owned()),
        why: Why::Lost,
    };
    assert_eq!(
        lacking,
        [
            named(gone, "gone"),
            named(older, "older"),
            named(trashed, "trashed")
        ]
    );

    let read = device.run(async |accounts| {
        let told = accounts.detach_without(&[gone, older]).await;
        let told = told.expect("the server answers").err();
        let told = told.expect("one was not told of");
        assert_eq!(told, [named(trashed, "trashed")]);
        let detached = accounts.detach_without(&[gone, older, trashed]).await;
        let found = detached.expect("the server answers");
        found.expect("it has all the rest");
        let local = &accounts.local;
        assert!(!local.held_summaries().iter().any(|held| held.id == gone));
        let lies = async |block| local.summary(block).await.expect("it is there").parent;
        assert_eq!(lies(kept).await, Some(BlockParent::Block(unfiled(local))));
        assert_eq!(lies(inside).await, Some(BlockParent::Detached));
        let content = local.open::<TextContent>(older).await.expect("it opens");
        TextBlock::text(&content.expect("it was written"))
    });
    assert_eq!(read.as_deref(), Some("newer"));
}
