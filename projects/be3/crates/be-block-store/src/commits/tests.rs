use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use be_block_commit::*;
use be_lib_parts::ChunkerConfig;

use super::*;
use crate::{ContentKey, Keyring, MemoryStore};

thread_local! {
    static HELD: Cell<isize> = const { Cell::new(0) };
}

/// Counts the bytes each thread holds, so a test can bound what a cache keeps.
struct Counting;

// unsafe(memory)
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = HELD.try_with(|held| held.set(held.get() + layout.size() as isize));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let _ = HELD.try_with(|held| held.set(held.get() - layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

fn held_bytes() -> isize {
    HELD.get()
}

mod a_change_keeps_its_id_across_rewrites_and_an_older_commit_is_its_own_change;
mod a_commit_chain_walks_to_its_root;
mod a_commit_of_a_kind_only_a_newer_build_knows_is_counted_by_all_it_holds;
mod a_common_ancestor_is_found_across_a_fork;
mod a_descent_is_told_though_nothing_behind_the_ancestor_opens;
mod a_descent_is_told_whichever_way_the_commits_lie;
mod a_head_merged_into_what_another_goes_on_from_is_told;
mod a_history_says_what_it_holds_of_the_order_though_its_seals_were_thinned;
mod a_merge_base_walk_stops_at_its_depth;
mod a_merge_starts_from_the_most_of_the_order_both_sides_hold;
mod a_merge_taken_further_on_one_side_is_where_both_meet;
mod a_run_goes_on_from_the_merge_that_starts_it;
mod a_seal_of_an_order_started_over_holds_none_of_the_one_before;
mod a_seal_that_keeps_a_stash_is_held_only_as_far_as_its_order_is;
mod a_snapshot_that_resolved_a_merge_is_held_by_no_other_merge_of_the_same;
mod commits_kept_decoded_hold_no_more_than_they_may;
mod edits_never_answered_are_shared_by_a_side_that_counts_past_them;
mod no_commit_need_hold_all_that_two_sides_of_a_merge_do;
mod pruned_history_leaves_the_remaining_chain_walkable;
mod seals_of_one_number_on_different_commits_hold_different_content;
mod the_edits_an_order_took_are_found_each_where_it_was_sealed;
mod two_devices_that_merged_one_head_meet_at_the_merge;
mod walks_tell_a_thinned_gap_from_a_root;

const CONTENT: Uuid = Uuid::from_u128(0x7465_7874_2d63_6f6e_7465_6e74_2d30_3031);
const AUTHOR: Uuid = Uuid::from_u128(0xa170);
const KEY: Uuid = Uuid::from_u128(0x6b65);

fn store() -> CommitStore<MemoryStore> {
    CommitStore::new(
        Vault::new(MemoryStore::new(), {
            let keys = Keyring::new();
            keys.insert(KEY, ContentKey::from_bytes([9; 32]), uuid::Uuid::nil());
            keys
        })
        .with_chunker(ChunkerConfig::SMALL),
    )
}

fn commit(
    store: &CommitStore<MemoryStore>,
    text: &str,
    time: i64,
    parent: Option<CommitId>,
) -> CommitId {
    store
        .write(
            KEY,
            CONTENT,
            text.as_bytes(),
            AUTHOR,
            time,
            parent,
            Vec::new(),
        )
        .unwrap()
}

/// The run a block's order starts in on the server of these tests.
const FIRST: Run = Run {
    order: 0,
    number: 0,
};

/// A commit on `parents` holding the server's order through `sequence`, keeping any parent past
/// the first as a session's seal does a stash.
fn sealed(store: &CommitStore<MemoryStore>, sequence: u64, parents: &[CommitId]) -> CommitId {
    sealed_by(store, sequence, None, parents)
}

/// A session's merge of `parents`, the head it goes over first.
fn merged(store: &CommitStore<MemoryStore>, parents: &[CommitId]) -> CommitId {
    let manifest = store.get(parents[1]).unwrap().manifest;
    let mut merge = Commit::new(manifest, AUTHOR, 4_000).with_kind(CommitKind::Merge);
    merge.parents = parents.to_vec();
    store.put(KEY, &merge).unwrap()
}

/// `sealed`, in the order the device of `offline` numbered, if any.
fn sealed_by(
    store: &CommitStore<MemoryStore>,
    sequence: u64,
    offline: Option<u64>,
    parents: &[CommitId],
) -> CommitId {
    let run = Run {
        order: offline.unwrap_or(FIRST.order),
        number: 0,
    };
    let through = SealedThrough {
        run,
        sequence,
        offline: offline.is_some(),
    };
    sealed_through(store, through, parents)
}

/// `sealed`, in the run `run`.
fn sealed_in(
    store: &CommitStore<MemoryStore>,
    run: Run,
    sequence: u64,
    parents: &[CommitId],
) -> CommitId {
    let through = SealedThrough {
        run,
        sequence,
        offline: false,
    };
    sealed_through(store, through, parents)
}

fn sealed_through(
    store: &CommitStore<MemoryStore>,
    through: SealedThrough,
    parents: &[CommitId],
) -> CommitId {
    let text = format!("the order {through:?}");
    let manifest = store
        .vault()
        .write(KEY, CONTENT, be_lib_parts::Part::from(text.as_bytes()))
        .unwrap();
    let mut commit = Commit::new(manifest, AUTHOR, 1_000).with_sealed_through(Some(through));
    if parents.len() > 1 {
        commit = commit.with_kind(CommitKind::Merge);
    }
    commit.parents = parents.to_vec();
    store.put(KEY, &commit).unwrap()
}
