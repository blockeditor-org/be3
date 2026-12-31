use crate::{Checkout, CheckoutContent, MAIN_BRANCH, Written, apart, is_apart};
use be_block_commit::{CommitId, MergeResult};
use be_block_content::*;
use uuid::Uuid;

mod a_branch_both_sides_moved_keeps_both_commits;
mod a_change_two_devices_rewrote_is_kept_twice;
mod a_checkout_copy_answers_to_its_local_id_only_in_its_own_scope;
mod a_repository_keeps_its_latest_operations_and_knows_what_was_undone;
mod a_repository_moves_and_drops_branches;
mod blocks_that_read_otherwise_than_shown_are_to_be_written_again;

fn change(name: &str) -> CommitId {
    CommitId::from_hash(be_lib_parts::Hash::of(name.as_bytes()))
}
fn holding(branch: &str, changes: &[(&str, &str)]) -> Checkout {
    let mut checkout = Checkout {
        branch: branch.to_owned(),
        written: Written {
            turn: Uuid::from_u128(branch.len() as u128),
            ..Written::default()
        },
        ..Checkout::default()
    };
    for (branch, of) in changes {
        checkout.set_change(branch, Some(change(of)));
    }
    checkout
}
fn merged(sides: [&Checkout; 3]) -> Checkout {
    let [base, ours, theirs] = sides.map(CheckoutContent::new);
    let MergeResult::Clean(merged) = CheckoutContent::merge3(&base, &ours, &theirs) else {
        panic!("what two devices did in a checkout conflicted");
    };
    merged.root()
}
