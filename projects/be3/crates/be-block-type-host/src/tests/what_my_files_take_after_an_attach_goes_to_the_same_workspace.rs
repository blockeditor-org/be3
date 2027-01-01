use fleet::attaching::*;

use super::*;

/// The workspace made for the files of My files is the one they go to the next time too, wherever
/// those that went first were moved since.
#[test]
fn what_my_files_take_after_an_attach_goes_to_the_same_workspace() {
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
        accounts.attach().await;
        one
    });
    let one = made.expect("the network carries all");
    device.elsewhere(async |online| {
        online.refresh_keys(None).await.expect("its keys are read");
        let into = BlockParent::Block(unfiled(online));
        online.set_parent(one, into).await.expect("it moves");
    });
    device.run(async |accounts| {
        let local = &accounts.local;
        let two = text(local, "two", BlockParent::Block(my_files(local))).await;
        list(local, my_files(local), &[one, two]).await;
        text(local, "looser", BlockParent::Block(unfiled(local))).await;
        accounts.attach().await;
    });
    assert_eq!(
        device.elsewhere(files),
        [
            "Files from Laptop",
            "Files from Laptop/Unfiled",
            "Files from Laptop/Unfiled/loose: loose",
            "Files from Laptop/Unfiled/looser: looser",
            "Files from Laptop/two: two",
            "My files",
            "My files/theirs: theirs",
            "Unfiled",
            "Unfiled/one: one",
        ]
    );
}
