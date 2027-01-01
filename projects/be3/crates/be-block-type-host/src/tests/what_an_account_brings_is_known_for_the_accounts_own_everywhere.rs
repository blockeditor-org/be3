use be_block_content::Signer;
use be_block_graph::Access;
use fleet::attaching::*;

use super::*;
use crate::attach::There;
use crate::replicas::log_items;

/// The account's other devices know the accounts whose files came to it: which workspaces came from
/// one and when, and that what it wrote is the account's own. Others see what it wrote, as by
/// someone no server knows. What is new says where it goes before it goes there.
#[test]
fn what_an_account_brings_is_known_for_the_accounts_own_everywhere() {
    let mut device = Attaching::new();
    let bob = device.another("Bob");
    device.elsewhere(async |online| {
        workspace(online, "Work").await;
        befriend(&bob, online).await;
    });
    let brought = device.run(async |accounts| {
        let local = &accounts.local;
        let work = workspace(local, "Work").await;
        let chat = text(local, "chat", BlockParent::Block(work)).await;
        list(local, work, &[chat]).await;
        say(local, chat, "hello").await;
        let garden = workspace(local, "Garden").await;
        let survey = accounts.survey().await;
        let there = |block| {
            let row = survey.rows.iter().find(|row| row.block == Some(block));
            row.expect("it is told").there.clone()
        };
        assert_eq!(there(work), Some(There::SameName));
        assert_eq!(there(garden), None);
        accounts.attach().await;

        let note = text(&accounts.local, "note", BlockParent::Block(chat)).await;
        let survey = accounts.survey().await;
        let told = survey.rows.iter().find(|row| row.block == Some(note));
        let inside = There::In(Some("Work".to_owned()));
        assert_eq!(told.expect("it is told").there, Some(inside));
        accounts.attach().await;
        (accounts.local.account(), work, garden, chat)
    });
    let (local, work, garden, chat) = brought.expect("the network carries all");
    device.elsewhere(async |online| {
        online.refresh_contacts().await.expect("they are read");
        let former = online.former_accounts();
        let [(account, former)] = &former[..] else {
            panic!("{former:?}");
        };
        assert_eq!((*account, former.name.as_str()), (local, "Laptop"));
        let mut came: Vec<Uuid> = former.workspaces.iter().map(|(block, _)| *block).collect();
        came.sort_unstable();
        assert_eq!(came, [work, garden]);

        files(online).await;
        let identity = bob.keys().identity().identity();
        let shared = online.share(chat, bob.account(), Access::View, &identity);
        shared.await.expect("it is shared");
        for (peer, author, signer) in [
            (online, online.account(), Signer::Verified),
            (&bob, local, Signer::Unverified),
        ] {
            let read = peer.read_log(chat, 0, u32::MAX).await.expect("it is read");
            let items = log_items(peer, chat, "test", read.entries).await;
            let [item] = &items[..] else {
                panic!("{items:?}");
            };
            assert_eq!((item.author, item.signer), (author, signer));
            assert!(item.payload.is_some() && item.imported.is_some());
        }
    });
}
