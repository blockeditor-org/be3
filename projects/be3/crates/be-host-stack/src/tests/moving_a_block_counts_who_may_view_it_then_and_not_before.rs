use super::*;

use be_block_graph::BlockParent;
use be_type_workspace::{FolderContent, WorkspaceContent};

#[test]
fn moving_a_block_counts_who_may_view_it_then_and_not_before() {
    let mut harness = Harness::start();
    let personal = harness.connect_personal();
    let made = |name: &str, kind: Uuid, parent: BlockParent| {
        let block = Uuid::new_v4();
        let named = be_block_content::BlockMetadata::named(name);
        create(block, kind, parent, named, None, false);
        block
    };
    let [mine, team] =
        ["Mine", "Team"].map(|name| made(name, WorkspaceContent::CONTENT_TYPE, BlockParent::Root));
    let within = |name, parent| {
        made(
            name,
            FolderContent::CONTENT_TYPE,
            BlockParent::Block(parent),
        )
    };
    let (private, stalls, layout) = {
        let stalls = within("Stalls", team);
        (within("Private", mine), stalls, within("Layout", stalls))
    };
    flush_and_send();
    for name in ["Ada", "Teo"] {
        let member = Member::join(&harness, personal, &format!("{name}@example.com"), name);
        drop(set_access(
            team,
            member.account(),
            be_block_graph::Access::View,
        ));
        flush_and_send();
    }
    assert_eq!(status().error, None);
    let count = |blocks: &[Uuid], place| {
        runtime().block_on(crate::calls::count_gaining(blocks.to_vec(), place))
    };

    assert!(!gains_nobody(&[private], stalls));
    assert_eq!(count(&[private], stalls), Ok(2));
    assert_eq!(count(&[layout, private], team), Ok(2));
    assert_eq!(count(&[layout], mine), Ok(0));

    // Out of a folder into what holds it, no access is set on the way, which is known offline.
    harness.stop_server();
    assert!(gains_nobody(&[layout], team));
    assert!(!gains_nobody(&[layout, private], team));
    count(&[private], stalls).expect_err("offline it can't be told");
}
