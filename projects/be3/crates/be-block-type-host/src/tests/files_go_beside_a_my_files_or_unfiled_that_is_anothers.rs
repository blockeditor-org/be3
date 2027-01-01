use be_block_graph::Access;
use fleet::attaching::*;

use super::*;
use crate::attach::Arrives;

/// A server can give an account's My files or Unfiled that another made, who reads all in it: what
/// comes from a local account goes into neither of the two.
#[test]
fn files_go_beside_a_my_files_or_unfiled_that_is_anothers() {
    for kept in [my_files as fn(&_) -> _, unfiled] {
        let mut device = Attaching::new();
        let bob = device.another("Bob");
        let planted = device.elsewhere(async |online| kept(online));
        device.plant(&bob, planted);
        device.elsewhere(async |online| {
            befriend(&bob, online).await;
            let identity = online.keys().identity().identity();
            let shared = bob.share(planted, online.account(), Access::Edit, &identity);
            shared.await.expect("it is shared");
        });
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
        assert_eq!(
            told.expect("the network carries all"),
            [row(FILES_FROM, Arrives::MyFiles { own: false }, 2)]
        );
        device.beside(async {
            let of = be_block_protocol::Listing::Children(BlockParent::Block(planted));
            let listed = bob.listing(of).await.expect("it is listed").blocks;
            assert_eq!(listed, []);
        });
    }
}
