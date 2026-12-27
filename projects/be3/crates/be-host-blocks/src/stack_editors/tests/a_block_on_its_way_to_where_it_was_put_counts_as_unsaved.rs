use be_block_graph::BlockParent;
use be_host_stack::instance::{Editors as _, saving_now};

use super::*;

/// A block put in a folder goes there once the stack lists it: closing the host before then would
/// lose where it was put, though nothing waits in the stack itself.
#[test]
fn a_block_on_its_way_to_where_it_was_put_counts_as_unsaved() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let (folder, made, folder_type) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::from_u128(0xa));
    be_host_stack::create(
        folder,
        folder_type,
        BlockParent::Root,
        be_block_content::BlockMetadata::named("Folder"),
        None,
        false,
    );
    be_host_stack::wait_until("the folder is listed, editable", |_| {
        be_host_stack::access(folder).can_edit().then_some(())
    });

    let mut editors = StackEditors::default();
    editors.hold_transfers();
    let mut transfers = std::mem::take(&mut editors.transfers);
    let mut acting = Acting {
        editors: &mut editors,
        showing: None,
    };
    transfers.queue_placement(
        &mut acting,
        crate::transfers::Change::own(),
        made,
        folder_type,
        folder,
        false,
    );
    editors.transfers = transfers;

    be_host_stack::wait_until("the stack itself has all saved", |_| {
        (!saving_now(0).unsaved).then_some(())
    });
    assert!(saving_now(editors.transfers()).unsaved);
}
