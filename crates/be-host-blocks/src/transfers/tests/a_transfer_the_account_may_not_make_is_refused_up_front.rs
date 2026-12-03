use be_block_graph::Access;

use super::*;

/// A host the transfers must not reach: each is refused before it asks anything of a container.
struct Untouched;

impl TransferHost for Untouched {
    fn block_type_of(&self, _: Uuid) -> Option<Uuid> {
        None
    }

    fn remember_type(&mut self, _: Uuid, _: Uuid) {
        panic!("a refused transfer remembers no type")
    }

    fn ensure_container(&mut self, _: Uuid) -> bool {
        panic!("a refused transfer readies no container")
    }

    fn add_child(&mut self, _: Uuid, _: Uuid) -> Option<ChildChanged> {
        panic!("a refused transfer adds nothing")
    }

    fn delete_child(&mut self, _: Uuid, _: Uuid) -> Option<ChildChanged> {
        panic!("a refused transfer deletes nothing")
    }

    fn reorder_child(&mut self, _: Uuid, _: Uuid, _: Option<Uuid>) -> Option<ChildChanged> {
        panic!("a refused transfer reorders nothing")
    }

    fn takes_replace(&mut self, _: Uuid) -> Option<bool> {
        panic!("a refused transfer copies nothing")
    }

    fn copy_in_place(&mut self, _: Uuid, _: Uuid) -> Option<(Uuid, ChildChanged)> {
        panic!("a refused transfer copies nothing")
    }

    fn unfiled(&self) -> Option<Uuid> {
        None
    }

    fn set_block_parent(&mut self, _: Uuid, _: BlockParent) {
        panic!("a refused transfer moves nothing")
    }

    fn show_copy(&mut self, _: Uuid, _: Uuid, _: Uuid) {
        panic!("a refused transfer shows nothing")
    }
}

/// Makes a listed block named `name` under `parent`, which the account edits.
fn block(name: &str, parent: BlockParent) -> Uuid {
    let block = Uuid::new_v4();
    be_host_stack::create(
        block,
        Uuid::from_u128(0xa),
        parent,
        be_block_content::BlockMetadata::named(name),
        None,
        false,
    );
    be_host_stack::wait_until("the block is listed, editable", |_| {
        be_host_stack::access(block).can_edit().then_some(())
    });
    block
}

fn refused(text: &str) -> bool {
    be_host_base::notices::shown()
        .iter()
        .any(|notice| notice.refusal && notice.message.contains(text))
}

/// A move out of or into a container, a delete from it and a restore of a deleted block each
/// edit a block, so the account's access to it (`be_host_stack::access`, under any simulated)
/// is checked before anything is asked of its type: one it may only view is refused, saying so
/// as the type's refusal does, and nothing is queued.
#[test]
fn a_transfer_the_account_may_not_make_is_refused_up_front() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let folder = block("Read-only folder", BlockParent::Root);
    let elsewhere = block("Elsewhere", BlockParent::Root);
    let child = block("Kept note", BlockParent::Block(folder));
    let deleted = block("Deleted note", BlockParent::Root);
    let mut transfers = Transfers::default();
    let mut host = Untouched;

    be_host_stack::simulate_access(folder, Some(Access::View));
    transfers.queue_move(
        &mut host,
        child,
        Uuid::from_u128(0xa),
        SidebarDragSource::Block(folder),
        elsewhere,
        false,
    );
    assert!(refused("Read-only folder can't let go of Kept note"));
    transfers.queue_move(
        &mut host,
        elsewhere,
        Uuid::from_u128(0xa),
        SidebarDragSource::Root,
        folder,
        false,
    );
    assert!(refused("Read-only folder can't hold Elsewhere"));
    transfers.queue_delete(
        &mut host,
        child,
        Uuid::from_u128(0xa),
        SidebarDragSource::Block(folder),
    );
    assert!(transfers.is_empty(), "nothing queued");

    be_host_stack::simulate_access(deleted, Some(Access::View));
    // As Restore finds it the deleted block at the top of what it puts back.
    transfers.restore_root(&mut host, deleted);
    assert!(refused("Deleted note can't be restored"));
    assert!(transfers.is_empty());
    be_host_stack::forget_simulated_access();
}
