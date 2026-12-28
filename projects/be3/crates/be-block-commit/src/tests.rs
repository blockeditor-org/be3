use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use be_block_store::{ChunkerConfig, ContentKey, Keyring, MemoryStore, Vault};
use uuid::Uuid;

use super::*;
use crate::{commit::Commit, merge::merge_lines, retention::*};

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
mod a_common_ancestor_is_found_across_a_fork;
mod a_cut_and_paste_conflicts_instead_of_interleaving;
mod a_descent_is_told_though_nothing_behind_the_ancestor_opens;
mod a_descent_is_told_whichever_way_the_commits_lie;
mod a_fast_clock_stamps_commits_the_server_takes;
mod a_history_says_what_it_holds_of_the_order_though_its_seals_were_thinned;
mod a_merge_base_walk_stops_at_its_depth;
mod a_merge_starts_from_the_most_of_the_order_both_sides_hold;
mod a_run_goes_on_from_the_merge_that_starts_it;
mod a_seal_of_an_order_started_over_holds_none_of_the_one_before;
mod a_seal_that_keeps_a_stash_is_held_only_as_far_as_its_order_is;
mod a_slow_clock_believes_what_others_stamped_honestly;
mod a_snapshot_that_resolved_a_merge_is_held_by_no_other_merge_of_the_same;
mod commits_kept_decoded_hold_no_more_than_they_may;
mod commits_stamped_in_the_same_millisecond_keep_the_one_that_arrived_last;
mod identical_edits_on_both_sides_merge_cleanly;
mod no_commit_need_hold_all_that_two_sides_of_a_merge_do;
mod pruned_history_leaves_the_remaining_chain_walkable;
mod retention_keeps_bookmarks_and_recent_states;
mod retention_keeps_what_it_kept_as_time_passes;
mod retention_prefers_states_that_were_left_alone;
mod seals_of_one_number_on_different_commits_hold_different_content;
mod three_way_merge_combines_edits_to_separate_regions;
mod three_way_merge_conflicts_when_both_sides_rewrite_a_region;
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

fn text(outcome: &MergeOutcome<Vec<u8>>) -> String {
    String::from_utf8(merge::join_lines(&outcome.merged)).unwrap()
}

fn summary(id: CommitId, time: i64) -> CommitSummary {
    CommitSummary {
        id,
        time,
        pinned: false,
    }
}
