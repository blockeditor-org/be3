use be_block_graph::Access;
use fleet::attaching::*;

use super::*;
use crate::attach::{Arrives, Shared};

/// Someone who knows the ids of a local account can make its workspace, or the one its files would
/// come into, and let the account edit both: what is new goes into the first only told as going to
/// them, and never into the second.
#[test]
fn what_goes_into_a_block_of_another_account_is_told() {
    let mut device = Attaching::new();
    let bob = device.another("Bob");
    let work = Uuid::now_v7();
    let made = device.run(async |accounts| {
        let local = &accounts.local;
        make_own(local).await;
        let one = text(local, "one", BlockParent::Block(my_files(local))).await;
        list(local, my_files(local), &[one]).await;
        workspace_as(local, work, "Work").await;
        text(local, "plan", BlockParent::Block(work)).await;
        be_block::my_files(Uuid::nil(), local.account())
    });
    let beside = made.expect("a local account waits for no network");
    device.elsewhere(async |online| {
        make_own(online).await;
        let theirs = text(online, "theirs", BlockParent::Block(my_files(online))).await;
        list(online, my_files(online), &[theirs]).await;
        befriend(&bob, online).await;
        for (block, name) in [(work, "Work"), (beside, FILES_FROM)] {
            workspace_as(&bob, block, name).await;
            let identity = online.keys().identity().identity();
            let shared = bob.share(block, online.account(), Access::Edit, &identity);
            shared.await.expect("it is shared");
        }
    });
    let told = device.run(async |accounts| {
        let told = accounts.survey().await.rows;
        accounts.attach().await;
        told
    });
    let told = told.expect("the network carries all");
    let arrives = Arrives::Added { inside: work };
    let plan = told.iter().find(|row| row.arrives == arrives);
    assert_eq!(
        plan.expect("it is told").shared,
        Some(Shared {
            block: work,
            name: Some("Work".to_owned()),
            owner: Some(bob.account()),
        })
    );
    device.beside(async {
        let of = be_block_protocol::Listing::Children(BlockParent::Block(beside));
        let listed = bob.listing(of).await.expect("it is listed").blocks;
        assert_eq!(listed, []);
    });
    let files = device.elsewhere(files);
    assert!(
        files.contains(&format!("{FILES_FROM}/one: one")),
        "{files:?}"
    );
}
