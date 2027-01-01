use be_block_graph::Access;
use fleet::attaching::*;

use super::*;
use crate::attach::{Arrives, Shared};

/// The workspace made for the files of My files was shared before anything loose came: the folder
/// made in it for what does is read by those who read the workspace, and told so.
#[test]
fn loose_files_that_go_into_a_shared_workspace_are_told_as_seen_by_others() {
    let mut device = Attaching::new();
    let bob = device.another("Bob");
    device.elsewhere(async |online| {
        make_own(online).await;
        let theirs = text(online, "theirs", BlockParent::Block(my_files(online))).await;
        list(online, my_files(online), &[theirs]).await;
    });
    let made = device.run(async |accounts| {
        let local = &accounts.local;
        make_own(local).await;
        let filed = text(local, "filed", BlockParent::Block(my_files(local))).await;
        list(local, my_files(local), &[filed]).await;
        accounts.attach().await;
        be_block::my_files(Uuid::nil(), accounts.local.account())
    });
    let beside = made.expect("the network carries all");
    let owner = device.elsewhere(async |online| {
        online.refresh_keys(None).await.expect("its keys are read");
        befriend(&bob, online).await;
        let identity = bob.keys().identity().identity();
        let shared = online.share(beside, bob.account(), Access::View, &identity);
        shared.await.expect("it is shared");
        online.account()
    });
    let told = device.run(async |accounts| {
        let local = &accounts.local;
        text(local, "loose", BlockParent::Block(unfiled(local))).await;
        accounts.survey().await.rows
    });
    let told = told.expect("the network carries all");
    let told: Vec<_> = (told.into_iter())
        .map(|row| (row.arrives, row.shared))
        .collect();
    let shared = Shared {
        block: beside,
        name: Some(FILES_FROM.to_owned()),
        owner: Some(owner),
    };
    assert_eq!(told, [(Arrives::MyFiles { own: false }, Some(shared))]);
}
