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

mod a_transfer_the_account_may_not_make_is_refused_up_front;
mod a_transfer_that_moves_a_block_the_account_may_not_edit_is_refused;
mod another_unfiled_than_the_accounts_own_is_not_its_own_to_edit;
