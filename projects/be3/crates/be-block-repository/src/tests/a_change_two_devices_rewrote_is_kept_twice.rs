use super::*;
use crate::{Checkout, CheckoutContent, MAIN_BRANCH};
use be_block_commit::{CommitId, MergeResult};

/// Two devices that both rewrote a branch's working change in one checkout, apart: the server's
/// stays at the branch and the other is kept beside it.
#[test]
fn a_change_two_devices_rewrote_is_kept_twice() {
    let holding = |changes: &[(&str, &str)]| {
        let mut checkout = Checkout {
            branch: MAIN_BRANCH.to_owned(),
            ..Checkout::default()
        };
        for (branch, change) in changes {
            let commit = CommitId::from_hash(be_lib_parts::Hash::of(change.as_bytes()));
            checkout.set_change(branch, Some(commit));
        }
        checkout
    };
    let merged = CheckoutContent::merge3(
        &CheckoutContent::new(&holding(&[(MAIN_BRANCH, "base"), ("a", "base")])),
        &CheckoutContent::new(&holding(&[(MAIN_BRANCH, "ours"), ("a", "ours")])),
        &CheckoutContent::new(&holding(&[(MAIN_BRANCH, "theirs"), ("a", "base")])),
    );
    let MergeResult::Clean(merged) = merged else {
        panic!("a change both rewrote conflicted");
    };
    let expected = holding(&[(MAIN_BRANCH, "theirs"), ("main-2", "ours"), ("a", "ours")]);
    assert_eq!(merged.root().changes, expected.changes);
}
