use fleet::attaching::*;

use super::*;

/// The folder for loose things, moved into another workspace, went to the trash with that: what
/// comes after goes into one made again, listed once in the workspace made for it.
#[test]
fn loose_files_go_into_no_folder_that_was_moved_away() {
    let mut device = Attaching::new();
    device.elsewhere(async |online| {
        make_own(online).await;
        let theirs = text(online, "theirs", BlockParent::Block(my_files(online))).await;
        list(online, my_files(online), &[theirs]).await;
    });
    let made = device.run(async |accounts| {
        let local = &accounts.local;
        make_own(local).await;
        text(local, "one", BlockParent::Block(unfiled(local))).await;
        let places = [
            be_block::my_files(Uuid::nil(), local.account()),
            be_block::unfiled(Uuid::nil(), local.account()),
        ];
        accounts.attach().await;
        places
    });
    let [workspace, folder] = made.expect("the network carries all");
    device.elsewhere(async |online| {
        online.refresh_keys(None).await.expect("its keys are read");
        let other = fleet::attaching::workspace(online, "Other").await;
        let moved = online.set_parent(folder, BlockParent::Block(other)).await;
        moved.expect("it is moved");
        list(online, other, &[folder]).await;
        list(online, workspace, &[]).await;
        let deleted = online.set_parent(other, BlockParent::Detached).await;
        deleted.expect("it is deleted");
    });
    for name in ["two", "three"] {
        device.run(async |accounts| {
            text(
                &accounts.local,
                name,
                BlockParent::Block(unfiled(&accounts.local)),
            )
            .await;
            accounts.attach().await;
        });
    }
    assert_eq!(
        device.elsewhere(files),
        [
            "Deleted/Other",
            "Deleted/Other/Unfiled",
            "Deleted/Other/Unfiled/one: one",
            "Files from Laptop",
            "Files from Laptop/Unfiled",
            "Files from Laptop/Unfiled/three: three",
            "Files from Laptop/Unfiled/two: two",
            "My files",
            "My files/theirs: theirs",
            "Unfiled",
        ]
    );
}
