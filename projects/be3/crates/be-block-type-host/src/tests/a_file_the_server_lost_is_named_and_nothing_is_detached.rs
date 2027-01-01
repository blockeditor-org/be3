use fleet::attaching::*;

use super::*;
use crate::attach::Why;
use crate::detach::Lacking;

/// The server lists a file whose bytes it no longer has: it is named, the local account gets
/// nothing, and the account on the server goes on.
#[test]
fn a_file_the_server_lost_is_named_and_nothing_is_detached() {
    let mut device = Attaching::new();
    let lost = device.elsewhere(async |online| {
        make_own(online).await;
        text(online, "kept", BlockParent::Block(unfiled(online))).await;
        text(online, "lost", BlockParent::Block(unfiled(online))).await
    });
    let head = device.elsewhere(async |online| {
        online
            .summary(lost)
            .await
            .expect("it is there")
            .head
            .expect("it was written")
    });
    device.lose(head.hash());
    let detached = device.run(async |accounts| {
        let detached = accounts.detach().await.expect("the server answers");
        assert!(accounts.local.held_summaries().is_empty());
        detached.err()
    });
    let lacking = Lacking {
        block: lost,
        name: Some("lost".to_owned()),
        why: Why::Unread,
    };
    assert_eq!(detached, Some(Some(vec![lacking])));
}
