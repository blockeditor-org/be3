use super::*;
use crate::merge::merge_lines;

mod a_commit_of_a_kind_only_a_newer_build_knows_is_read_and_written_as_it_was;
mod a_cut_and_paste_conflicts_instead_of_interleaving;
mod a_fast_clock_stamps_commits_the_server_takes;
mod a_slow_clock_believes_what_others_stamped_honestly;
mod identical_edits_on_both_sides_merge_cleanly;
mod three_way_merge_combines_edits_to_separate_regions;
mod three_way_merge_conflicts_when_both_sides_rewrite_a_region;

fn text(outcome: &MergeOutcome<Vec<u8>>) -> String {
    String::from_utf8(merge::join_lines(&outcome.merged)).unwrap()
}
