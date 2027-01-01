use be_block_graph::Access;
use fleet::attaching::*;

use super::*;
use crate::attach::Shared;

/// A workspace of the account's own that it shares, one made for the files of My files among them,
/// is read by others: what changes in it, moves into or out of it and is new in it is told as seen by
/// them. What only
/// the account reads is not.
#[test]
fn what_others_see_of_an_attach_is_told_though_the_account_owns_it() {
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
        let one = text(local, "one", BlockParent::Block(my_files(local))).await;
        list(local, my_files(local), &[one]).await;
        let [work, home] = ["Work", "Home"].map(|name| workspace(local, name));
        let (work, home) = (work.await, home.await);
        let plan = text(local, "plan", BlockParent::Block(work)).await;
        let into = text(local, "moved in", BlockParent::Block(home)).await;
        let out = text(local, "moved out", BlockParent::Block(work)).await;
        let survey = accounts.survey().await;
        assert!(survey.rows.iter().all(|row| row.shared.is_none()));
        let beside = be_block::my_files(Uuid::nil(), accounts.local.account());
        accounts.attach().await;
        (work, home, plan, beside, [(into, work), (out, home)])
    });
    let (work, home, plan, beside, moved) = made.expect("the network carries all");
    let owner = device.elsewhere(async |online| {
        online.refresh_keys(None).await.expect("its keys are read");
        befriend(&bob, online).await;
        let identity = bob.keys().identity().identity();
        for block in [work, beside] {
            let shared = online.share(block, bob.account(), Access::View, &identity);
            shared.await.expect("it is shared");
        }
        online.account()
    });
    let told = device.run(async |accounts| {
        let local = &accounts.local;
        write(local, plan, "another plan").await;
        for (block, into) in moved {
            let moved = local.set_parent(block, BlockParent::Block(into)).await;
            moved.expect("it moves");
        }
        text(local, "new at work", BlockParent::Block(work)).await;
        text(local, "new at home", BlockParent::Block(home)).await;
        text(local, "two", BlockParent::Block(my_files(local))).await;
        let survey = accounts.survey().await;
        let told = survey.rows.into_iter().map(|row| (row.name, row.shared));
        let mut told: Vec<_> = told.collect();
        told.sort_by_key(|(name, _)| name.clone());
        told
    });
    let seen = |block, name: &str| {
        Some(Shared {
            block,
            name: Some(name.to_owned()),
            owner: Some(owner),
        })
    };
    let told_of = |name: &str, shared| (Some(name.to_owned()), shared);
    assert_eq!(
        told.expect("the network carries all"),
        [
            told_of(FILES_FROM, seen(beside, FILES_FROM)),
            told_of("moved in", seen(work, "Work")),
            told_of("moved out", seen(work, "Work")),
            told_of("new at home", None),
            told_of("new at work", seen(work, "Work")),
            told_of("plan", seen(work, "Work")),
        ]
    );
}
