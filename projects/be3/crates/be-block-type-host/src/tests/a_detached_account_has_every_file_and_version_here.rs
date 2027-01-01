use be_block_graph::Access;
use fleet::Carries;
use fleet::attaching::*;

use super::*;
use crate::detach::Other;

/// The local account it goes on as has all the account on the server had, where it lay, in the
/// trash too, with every version the server kept and the chat's lines, on a device that fetched
/// none of it before: read with no network. What another shared with it is named and stays.
#[test]
fn a_detached_account_has_every_file_and_version_here() {
    let mut device = Attaching::new();
    let friend = device.another("Friend");
    let (mut made, mut theirs) = (Vec::new(), None);
    let (mut repository, mut version) = (None, None);
    device.elsewhere(async |online| {
        make_own(online).await;
        let files = text(online, "in my files", BlockParent::Block(my_files(online))).await;
        list(online, my_files(online), &[files]).await;
        text(online, "loose", BlockParent::Block(unfiled(online))).await;
        let team = workspace(online, "Team").await;
        let note = text(online, "note", BlockParent::Block(team)).await;
        // So many that the server lets go of some between.
        for time in 0..10 {
            write(online, note, &format!("note {time}")).await;
        }
        let chat = text(online, "chat", BlockParent::Block(team)).await;
        say(online, chat, "one").await;
        say(online, chat, "two").await;
        let trashed = text(online, "trashed", BlockParent::Block(team)).await;
        list(online, team, &[note, chat]).await;
        made.extend([files, note, chat, trashed]);
        let held = text(online, "repository", BlockParent::Block(team)).await;
        version = Some(hold_version(online, held).await);
        repository = Some(held);
        let gone = workspace(online, "Gone").await;
        text(online, "in gone", BlockParent::Block(gone)).await;
        let moved = online.set_parent(gone, BlockParent::Detached).await;
        moved.expect("it is deleted");
    });
    let (before, histories) = device.elsewhere(async |online| {
        let mut histories = Vec::new();
        for block in &made {
            histories.push(versions(online, *block).await);
        }
        // A server lists what a workspace has in its trash beside what was deleted whole.
        let mut before = files(online).await;
        before.retain(|file| file != "Deleted/trashed: trashed");
        (before, histories)
    });
    device.elsewhere(async |online| {
        befriend(online, &friend).await;
        let shared = workspace(&friend, "Friend's").await;
        text(&friend, "theirs", BlockParent::Block(shared)).await;
        let identity = online.keys().identity().identity();
        let granted = friend
            .share(shared, online.account(), Access::Edit, &identity)
            .await;
        granted.expect("it is shared");
        theirs = Some(shared);
    });

    let detached = device.run(async |accounts| {
        let (found, told) = accounts.gather().await.expect("the server answers");
        let found = found.expect("it has all of it");
        let last = told.last().expect("it is told");
        assert_eq!((last.files, last.of), (found.files.len() as u64, last.of));
        assert!(last.bytes > 0);
        accounts.detach().await.expect("the server answers")
    });
    let found = detached
        .expect("the network carries it")
        .expect("it has all of it");
    let named = Other {
        block: theirs.expect("it was made"),
        name: Some("Friend's".to_owned()),
        owner: Some(friend.account()),
    };
    assert_eq!(found.others, [named]);

    let read = device.run(async |accounts| {
        let local = &accounts.local;
        assert_eq!(files(local).await, before);
        for (block, versions_there) in made.iter().zip(&histories) {
            assert_eq!(&versions(local, *block).await, versions_there);
        }
        assert_eq!(said(local, made[2]).await, ["one", "two"]);
        let chat = local.summary(made[2]).await.expect("it is there");
        assert_eq!(chat.access, Access::View, "it is only read");
        assert_eq!(local.is_now(accounts.online.account()), local.account());
        let version = version.expect("it was held");
        assert!(
            local
                .commits()
                .vault()
                .store()
                .has(version)
                .expect("it reads")
        );
        // What it is sealed under from now on, the server never had.
        for block in &made {
            let (new, old) = (
                local.sealing_key(*block).await,
                accounts.online.sealing_key(*block).await,
            );
            assert_ne!(new.expect("it has one"), old.expect("it has one"));
        }
        write(local, made[1], "after").await;
        text_of(local, made[1]).await
    });
    assert_eq!(read.as_deref(), Some("after"));
    device.carries(Carries::Everything, Carries::Everything);
    device.elsewhere(async |online| assert_eq!(text_of(online, made[1]).await, "note 9"));
}

async fn versions(peer: &Peer<MemoryStore>, block: Uuid) -> Vec<be_block_commit::CommitId> {
    let history = peer.history(block).await.expect("it is listed");
    let mut versions: Vec<_> = history.into_iter().map(|entry| entry.commit).collect();
    versions.sort_unstable();
    versions
}

async fn text_of(peer: &Peer<MemoryStore>, block: Uuid) -> String {
    let content = peer.open::<TextContent>(block).await.expect("it opens");
    TextBlock::text(&content.expect("it was written"))
}
