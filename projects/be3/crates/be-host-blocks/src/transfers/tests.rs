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

    fn show_copy(&mut self, _: Uuid, _: Uuid, _: Uuid) {
        panic!("a refused transfer shows nothing")
    }
}

/// A host that knows each block's type as a command names it, else as the graph lists it.
#[derive(Default)]
struct Typed(std::collections::HashMap<Uuid, Uuid>);

impl TransferHost for Typed {
    fn block_type_of(&self, block: Uuid) -> Option<Uuid> {
        self.0
            .get(&block)
            .copied()
            .or_else(|| be_host_stack::node(block).map(|node| node.content_type))
    }

    fn remember_type(&mut self, block: Uuid, block_type: Uuid) {
        self.0.insert(block, block_type);
    }

    fn show_copy(&mut self, _: Uuid, _: Uuid, _: Uuid) {
        panic!("a placement shows no copy")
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

mod a_block_placed_before_the_graph_lists_it_is_checked_once_it_does;
mod a_placement_that_waits_too_long_for_its_block_is_dropped;
mod a_queued_move_is_checked_again_when_it_runs;
mod a_reorder_waits_for_the_block_it_goes_after_to_arrive;
mod a_transfer_that_moves_a_block_the_account_may_not_edit_is_refused;
mod a_transfer_the_account_may_not_make_is_refused_up_front;
mod another_unfiled_than_the_accounts_own_is_not_its_own_to_edit;
mod no_more_than_so_many_transfers_wait_for_their_blocks;
mod restore_does_not_put_a_block_back_into_a_container_the_account_may_only_view;
mod restore_puts_a_block_back_only_where_the_account_may_edit;
mod what_cannot_ask_a_containers_type_gives_up_after_a_while;
mod what_is_under_way_is_forgotten_for_another_account;
