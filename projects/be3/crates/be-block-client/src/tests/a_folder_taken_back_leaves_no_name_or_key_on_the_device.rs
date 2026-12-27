use super::*;

use be_block_graph::Access;
use be_type_text::{TextBlock, TextContent};

#[tokio::test]
async fn a_folder_taken_back_leaves_no_name_or_key_on_the_device() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let member = harness.member(&owner, "member@example.com").await;
    let team = workspace(&owner, "Team").await;
    let note = owner
        .create::<TextContent>(BlockParent::Block(team))
        .await
        .unwrap();
    owner
        .save(note, &TextBlock::of("shared"), None)
        .await
        .unwrap();
    let public = owner.verified_identity(member.account()).unwrap();
    owner
        .share(team, member.account(), Access::Edit, &public)
        .await
        .unwrap();

    let path = harness.server.directory.join("device").join("refs.sqlite3");
    let kept = || {
        let refs = refs::RefsDb::open(&path)
            .unwrap()
            .scope(refs::Scope {
                server: harness.url.clone(),
                account: member.account(),
                organization: member.organization(),
            })
            .unwrap();
        let of = |block| refs.keys().keys.iter().any(|key| key.block == block);
        [team, note].map(|block| (refs.summary(block).is_some(), of(block)))
    };
    let laptop = harness
        .device(
            &member,
            &refs::RefsDb::open(&path).unwrap(),
            &MemoryStore::new(),
        )
        .await;
    assert_eq!(text(&laptop, note).await, "shared");
    laptop.summary(team).await.unwrap();
    laptop.write_waiting().unwrap();
    assert!(kept().iter().all(|(summary, _)| *summary));
    assert!(kept().iter().any(|(_, key)| *key));

    owner
        .grant(team, member.account(), Access::None)
        .await
        .unwrap();
    laptop.follow_out(&[team, note]).await.unwrap();
    laptop.write_waiting().unwrap();
    assert_eq!(kept(), [(false, false); 2]);
}
