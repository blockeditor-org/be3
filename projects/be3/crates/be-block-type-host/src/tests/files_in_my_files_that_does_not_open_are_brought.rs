use be_block_protocol::{KeyKind, KeyRow, KeySet};
use fleet::attaching::*;

use super::*;
use crate::attach::{Arrives, Why};

/// My files whose own content doesn't read is told, and what lies in it goes all the same, none of
/// it as if it were in the trash.
#[test]
fn files_in_my_files_that_does_not_open_are_brought() {
    let mut device = Attaching::new();
    device.elsewhere(make_own);
    let told = device.run(async |accounts| {
        let local = &accounts.local;
        make_own(local).await;
        let one = text(local, "one", BlockParent::Block(my_files(local))).await;
        list(local, my_files(local), &[one]).await;
        // A key of it this device doesn't hold.
        local.keys().record(&KeySet {
            keys: vec![KeyRow {
                id: Uuid::new_v4(),
                block: my_files(local),
                kind: KeyKind::Data,
                epoch: 2,
            }],
            wrapped: Vec::new(),
        });
        let first = rows(&accounts.survey().await);
        accounts.attach().await;
        [first, rows(&accounts.survey().await)]
    });
    let [first, then] = told.expect("the network carries all");
    let stays = row("My files", Arrives::Stays(Why::Unread), 1);
    let one = (None, Arrives::MyFiles { own: true }, 1);
    assert_eq!(first, [one, stays.clone()]);
    assert_eq!(then, [stays]);
    let files = device.elsewhere(files);
    assert_eq!(files, ["My files", "My files/one: one", "Unfiled"]);
}
