use super::*;

mod commits_stamped_in_the_same_millisecond_keep_the_one_that_arrived_last;
mod retention_keeps_bookmarks_and_recent_states;
mod retention_keeps_what_it_kept_as_time_passes;
mod retention_prefers_states_that_were_left_alone;

fn summary(id: CommitId, time: i64) -> CommitSummary {
    CommitSummary {
        id,
        time,
        pinned: false,
    }
}
