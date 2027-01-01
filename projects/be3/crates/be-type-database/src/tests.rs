use be_block_commit::MergeResult;
use be_block_content::{
    BlockContent, BlockMetadata, ChildChange, LiveEdit, Merge, Root, derived_metadata, metadata,
};
use be_block_model::ObjectId;
use uuid::Uuid;

use crate::database::{CellValue, Database, DatabaseContent, DatabaseValue, Made};
use crate::database_schema::{
    DatabaseFieldType, DatabaseNumberOptions, DatabaseNumberScale, EnumOption, HoldsFields,
    SchemaField, defaults,
};
use crate::database_view::{ColumnRef, DatabaseView, DatabaseViewContent};
use crate::formula::{CellPlace, Formula, FormulaCell, FormulaPiece};

mod a_block_only_damaged_cells_link_leaves_the_database;
mod a_cell_set_while_someone_clears_the_last_one_in_its_row_is_kept;
mod a_cells_style_wins_over_its_fields_until_the_field_is_styled;
mod a_column_set_twice_goes_by_what_is_set_under_the_id_it_has;
mod a_copied_table_and_its_views_name_the_copy;
mod a_database_and_its_views_reference_what_they_link_to;
mod a_database_follows_the_pages_and_databases_its_rows_link_to;
mod a_database_grows_rows_to_fill_a_cell_and_drops_trailing_empty_ones;
mod a_database_is_described_by_its_prefix;
mod a_field_worked_out_from_a_formula_has_nothing_else_in_it;
mod a_filled_row_says_who_made_it_once_it_is_edited;
mod a_formula_names_the_copy_of_a_table;
mod a_later_field_of_a_row_a_link_or_a_view_is_kept;
mod a_link_of_a_newer_version_locks_its_cell;
mod a_link_set_twice_at_once_shows_the_first_and_drops_the_other_as_it_goes;
mod a_new_row_has_what_its_fields_default_to;
mod a_row_a_formula_names_stays_as_it_is_cleared;
mod a_row_goes_on_being_named_by_its_title_as_fields_change_places;
mod a_row_is_found_by_its_short_id_with_or_without_its_prefix;
mod a_row_made_after_one_is_gone_never_takes_its_id;
mod a_row_remembers_who_made_it_and_when;
mod a_schema_field_removed_on_one_side_and_renamed_on_the_other_stays_removed;
mod a_schema_normalizes_number_options_and_keeps_option_ids;
mod a_short_id_is_made_as_it_always_was;
mod a_style_of_a_later_build_locks_nothing_and_is_kept;
mod a_styled_row_cleared_at_the_end_goes_as_any_other;
mod a_value_left_in_a_relation_is_shown_until_it_links_to_a_row;
mod a_view_hides_closed_choices_and_matches_any_of_several_values;
mod a_view_shows_only_the_rows_every_filter_matches;
mod a_view_sorts_by_what_was_chosen_last;
mod an_edit_to_a_deleted_row_changes_nothing;
mod an_inverse_column_goes_by_the_id_it_always_did;
mod cells_set_on_both_sides_of_one_row_merge_to_both;
mod cells_set_together_make_the_rows_they_need_and_clear_the_blank_ones_at_the_end;
mod columns_changed_on_both_sides_have_both_changes;
mod deleting_a_row_clears_every_link_to_it_and_no_other;
mod deleting_or_replacing_a_linked_block_rewrites_the_cells_that_link_it;
mod each_row_answers_its_text_cells_as_a_document_named_by_its_short_id;
mod enum_options_added_on_both_sides_merge_to_both;
mod links_added_on_both_sides_are_both_kept_and_show_on_the_rows_they_point_at;
mod settings_of_one_field_set_on_both_sides_are_both_kept;
mod two_people_who_style_one_cell_at_once_both_have_what_they_set;
mod values_a_filter_takes_on_both_sides_are_all_asked_for;
mod what_a_later_build_adds_to_a_field_locks_it_only_if_it_must;
mod what_a_newer_version_sorts_by_or_filters_for_is_kept_as_others_are_chosen;

/// A formula that is a cell of its own table.
fn formula_of(column: Uuid, row: Uuid) -> Formula {
    let at = CellPlace {
        column: column.into(),
        row,
        column_fixed: false,
        row_fixed: false,
    };
    Formula {
        pieces: vec![FormulaPiece::Cell(FormulaCell {
            table: None,
            at,
            named: false,
        })],
        ..Formula::default()
    }
}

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
