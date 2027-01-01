use fleet::attaching::*;

use super::*;

/// What went into the workspace made for the files of My files stays in the trash with it once it
/// is deleted there, and so does the folder for loose things: what comes after goes into one made
/// again, and what comes after that into the same one.
#[test]
fn a_workspace_deleted_after_an_attach_is_made_anew() {
    let mut device = Attaching::new();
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
        text(local, "loose", BlockParent::Block(unfiled(local))).await;
        let workspace = be_block::my_files(Uuid::nil(), local.account());
        accounts.attach().await;
        (workspace, one)
    });
    let (workspace, one) = made.expect("the network carries all");
    device.elsewhere(async |online| {
        online.refresh_keys(None).await.expect("its keys are read");
        let deleted = online.set_parent(workspace, BlockParent::Detached).await;
        deleted.expect("it is deleted");
    });
    let mut held = vec![one];
    for name in ["two", "three"] {
        device.run(async |accounts| {
            let local = &accounts.local;
            held.push(text(local, name, BlockParent::Block(my_files(local))).await);
            list(local, my_files(local), &held).await;
            let loose = format!("loose {name}");
            text(local, &loose, BlockParent::Block(unfiled(local))).await;
            accounts.attach().await;
        });
    }
    assert_eq!(
        device.elsewhere(files),
        [
            "Deleted/Files from Laptop",
            "Deleted/Files from Laptop/Unfiled",
            "Deleted/Files from Laptop/Unfiled/loose: loose",
            "Deleted/Files from Laptop/one: one",
            "Files from Laptop",
            "Files from Laptop/Unfiled",
            "Files from Laptop/Unfiled/loose three: loose three",
            "Files from Laptop/Unfiled/loose two: loose two",
            "Files from Laptop/three: three",
            "Files from Laptop/two: two",
            "My files",
            "My files/theirs: theirs",
            "Unfiled",
        ]
    );
}
