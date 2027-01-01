use be_block_commit::MergeResult;
use be_block_content::{BlockContent, LiveEdit, Merge};

use crate::{TextBlock, TextContent, TextLanguage};

mod a_file_in_a_language_no_build_knows_keeps_its_extension;
mod a_language_and_a_width_out_of_bounds_read_as_ones_within_and_keep_their_bytes;
mod a_language_changed_on_both_sides_counts_a_conflict;
mod a_link_references_its_block_whichever_organization_it_names;
mod a_long_text_answers_a_document_per_part;
mod a_long_text_is_named_by_its_start;
mod a_replaced_child_repoints_every_block_url_naming_it;
mod a_text_file_becomes_a_text_block_and_back;
mod a_text_is_named_as_its_first_line_with_something_to_read_reads;
mod a_text_stored_without_a_language_is_markdown;
mod inserts_at_one_place_from_two_peers_keep_each_peers_text_whole;
mod text_edited_in_different_paragraphs_merges_cleanly;
mod text_in_any_language_answers_its_whole_text_as_one_document;
mod text_merges_line_by_line_and_marks_real_conflicts;
mod text_typed_inside_a_range_someone_deletes_at_once_survives;
mod the_same_range_deleted_by_two_peers_at_once_is_deleted_once;

fn edited<C: LiveEdit + Clone>(start: &C, edits: impl IntoIterator<Item = C::Op>) -> C {
    let mut content = start.clone();
    for edit in edits {
        content.apply(&edit);
    }
    content
}

fn merged<C: Merge>(base: &C, ours: &C, theirs: &C) -> (C, usize) {
    match C::merge3(base, ours, theirs) {
        MergeResult::Clean(value) => (value, 0),
        MergeResult::Conflicted { value, conflicts } => (value, conflicts),
    }
}
