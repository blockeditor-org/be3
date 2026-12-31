use fleet::attaching::*;

use super::*;
use crate::attach::Arrives;

/// The account's own My files and Unfiled, which its first device has yet to make, are made as it
/// would make them.
#[test]
fn an_account_with_nothing_yet_gets_my_files_as_they_lie() {
    let mut device = Attaching::new();
    let told = device.run(async |accounts| {
        let local = &accounts.local;
        make_own(local).await;
        let filed = text(local, "filed", BlockParent::Block(my_files(local))).await;
        list(local, my_files(local), &[filed]).await;
        text(local, "loose", BlockParent::Block(unfiled(local))).await;
        let told = rows(&accounts.survey().await);
        accounts.attach().await;
        told
    });
    assert_eq!(told, Some(vec![(None, Arrives::MyFiles { own: true }, 2)]));
    assert_eq!(
        device.elsewhere(files),
        [
            "My files",
            "My files/filed: filed",
            "Unfiled",
            "Unfiled/loose: loose"
        ]
    );
}
