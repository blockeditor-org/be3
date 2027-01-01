use be_block_client::{KeptChange, KeptEdit, OpenEdits};
use be_block_content::ChildChange;
use fleet::attaching::*;

use super::*;
use crate::attach::Why;
use crate::detach::Lacking;

/// An edit of My files is kept on the device and no commit holds it, nor does the server know of
/// it: My files is named, and the local account gets nothing.
#[test]
fn an_edit_of_my_files_that_only_this_device_has_keeps_it_attached() {
    let mut device = Attaching::new();
    device.elsewhere(make_own);
    let (block, lacking) = device
        .run(async |accounts| {
            let block = my_files(&accounts.online);
            accounts
                .gather()
                .await
                .expect("the server answers")
                .0
                .expect("it has all of it");
            let edit = KeptEdit::Change(KeptChange::Child(ChildChange::Delete(Uuid::new_v4())));
            let kept = OpenEdits {
                origin: 1,
                ..OpenEdits::default()
            };
            let kept =
                accounts
                    .online
                    .keep_open_edits(block, kept, vec![(1, edit)], vec![], true, vec![]);
            kept.await.expect("it is kept");
            let detached = accounts.detach().await.expect("the server answers");
            assert!(accounts.local.held_summaries().is_empty());
            (block, detached.err().expect("nothing is detached"))
        })
        .expect("it ends");
    let [
        Lacking {
            block: named,
            why: Why::Unsaved,
            ..
        },
    ] = lacking[..]
    else {
        panic!("{lacking:?}");
    };
    assert_eq!(named, block);
}
