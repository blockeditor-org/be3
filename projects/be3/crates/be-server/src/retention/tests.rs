use be_block_commit::{CommitId, DAY};

use super::*;

fn commit(seed: u8) -> CommitId {
    CommitId::from_hash(be_lib_parts::Hash::of(&[seed]))
}

fn summary(id: CommitId, time: i64) -> CommitSummary {
    CommitSummary {
        id,
        time,
        pinned: false,
    }
}

mod commits_stamped_in_the_same_millisecond_keep_the_one_that_arrived_last;
mod every_type_keeps_everything_inside_the_organizations_history;
mod retention_keeps_bookmarks_and_recent_states;
mod retention_keeps_what_it_kept_as_time_passes;
mod retention_prefers_states_that_were_left_alone;
