use crate::BlockRef;
use crate::Series;
use crate::marks::{Expand, Name, Scope, Seed, Value as MarkValue};
use crate::stored::DEEPEST_OBJECTS;
use crate::{
    Anchor, Bounds, Change, Count, Document, Edit, Grid, Latest, LatestMap, List, Locked, Map,
    Misread, Model, ObjectId, Paint, Placed, RichText, SeqOp, Stamp, Text, Touched,
};
use be_wasm_schema::Schema;
use be_wasm_schema::Wire;
use uuid::Uuid;

mod a_block_ref_appended_to_a_series_is_found_and_dropped_with_it;
mod a_burst_of_sets_to_one_field_undoes_as_one_step;
mod a_burst_of_typing_undoes_as_one_step;
mod a_card_cannot_be_moved_after_itself_or_into_something_that_is_not_a_list;
mod a_card_cannot_be_moved_into_a_list_of_columns_nor_a_column_among_cards;
mod a_card_edited_after_a_move_is_edited_where_it_went;
mod a_card_inserted_after_one_someone_removed_at_once_lands_where_that_one_was;
mod a_card_moved_to_different_columns_on_each_side_conflicts_and_goes_where_ours_put_it;
mod a_card_moved_to_the_same_place_on_both_sides_merges_cleanly;
mod a_card_removed_on_both_sides_merges_without_a_conflict;
mod a_card_saved_among_columns_by_an_older_build_reads_as_a_column;
mod a_card_whose_waiting_move_a_peer_undid_goes_with_what_holds_it;
mod a_card_whose_waiting_move_a_peer_undid_keeps_what_was_in_it;
mod a_change_to_an_object_gone_from_content_loaded_afresh_does_not_carry_over;
mod a_choice_only_a_newer_build_knows_is_kept_and_told_from_damage;
mod a_column_removed_on_one_side_stays_removed_when_the_other_edits_a_card_in_it;
mod a_column_removed_on_one_side_stays_removed_when_the_other_moves_a_card_into_it;
mod a_damaged_entry_is_written_over_or_removed;
mod a_damaged_field_is_kept_until_it_is_written_over;
mod a_damaged_field_of_any_kind_is_written_over_by_an_edit_of_it;
mod a_damaged_field_or_entry_that_names_a_block_lets_it_go;
mod a_document_follows_another_over_an_entry_it_cannot_read;
mod a_document_reads_back_what_it_was_built_from;
mod a_document_round_trips_every_kind_of_field_through_bytes;
mod a_document_split_into_parts_loads_back_whole;
mod a_field_added_to_a_type_after_a_document_was_saved_can_be_set;
mod a_field_changed_on_one_side_merges_to_that_change_from_either_side;
mod a_field_one_side_wrote_and_the_other_a_newer_build_did_conflicts;
mod a_form_only_a_newer_build_knows_is_told_from_damage_in_a_document_in_parts;
mod a_frozen_models_blank_stays_what_it_was_recorded_as;
mod a_gestures_steps_fold_into_one_that_stays_as_small_as_its_last_values;
mod a_grid_grown_the_same_way_on_both_sides_keeps_both_paints;
mod a_grid_is_never_reshaped_past_what_a_document_may_hold;
mod a_grid_is_not_merged_into_bounds_its_cells_do_not_fit;
mod a_grid_larger_than_a_tile_holds_each_cell_where_it_was_set;
mod a_grid_reshaped_differently_on_each_side_conflicts_and_keeps_ours;
mod a_grid_whose_cells_are_of_another_size_counts_as_blank;
mod a_hand_edit_merged_into_a_document_typed_in_since_reads_as_merged;
mod a_key_removed_on_one_side_and_changed_on_the_other_stays_removed;
mod a_later_stamp_wins_whichever_order_the_writes_arrive_in;
mod a_line_inserted_with_text_starts_from_fresh_positions;
mod a_line_reworded_in_many_places_keeps_a_word_another_changed_in_it;
mod a_list_that_merges_appends_keeps_the_published_side_and_puts_ours_after_it;
mod a_mark_no_document_can_save_is_refused_from_an_edit_and_a_session;
mod a_mark_put_back_on_text_that_was_renumbered_reaches_a_replica_that_joins;
mod a_merge_brings_back_the_holder_of_an_object_that_has_no_place_left_elsewhere;
mod a_merge_leaves_an_object_carried_onto_what_the_other_side_removed_where_it_was;
mod a_merge_takes_an_objects_place_from_the_side_whose_list_it_is_in;
mod a_message_of_no_fields_is_read_as_nothing;
mod a_model_built_too_deep_makes_a_document_that_loads;
mod a_model_encodes_as_its_document_is_saved;
mod a_model_with_two_lists_has_an_example_that_reads_back_as_it_is;
mod a_move_and_the_place_it_gives_land_together_or_not_at_all;
mod a_move_that_changes_nothing_has_no_step;
mod a_move_to_another_list_that_gives_no_place_there_is_refused;
mod a_node_cannot_move_inside_itself;
mod a_number_a_later_build_made_wider_is_told_from_damage;
mod a_paint_the_other_side_cropped_away_counts_as_a_conflict;
mod a_peer_edit_under_local_edits_touches_only_what_either_changed;
mod a_pending_edit_of_any_kind_carries_over_onto_content_loaded_afresh;
mod a_place_is_set_for_a_list_and_nothing_else_is;
mod a_place_set_for_a_list_the_object_left_changes_nothing;
mod a_placed_field_is_saved_as_its_value_is;
mod a_property_only_a_newer_build_knows_survives_an_older_build_saving;
mod a_range_someone_split_meanwhile_does_not_move;
mod a_reloaded_document_that_adopts_removals_places_an_insert_after_a_removed_card;
mod a_removal_of_what_is_as_expected_is_refused_once_something_deep_in_it_is_not;
mod a_reshape_keeps_every_cell_at_its_coordinates;
mod a_saved_document_is_its_fields_by_id_and_a_lists_items_beside_theirs;
mod a_series_appended_on_both_sides_merges_to_both;
mod a_series_grows_by_sending_only_what_was_appended;
mod a_series_saves_as_an_array_and_reads_a_list_saved_as_a_register;
mod a_session_schema_tells_the_order_of_every_kinds_fields;
mod a_short_value_is_held_as_the_writer_writes_it;
mod a_stored_field_given_twice_is_refused;
mod a_stored_grid_whose_size_overflows_reads_as_blank;
mod a_stored_value_that_does_not_hold_what_it_claims_is_refused;
mod a_stream_that_repeats_its_parts_without_end_is_refused;
mod a_text_field_keeps_bytes_that_are_not_utf8;
mod a_text_field_saves_its_bytes_and_reloads_with_fresh_positions;
mod a_tile_has_one_stored_form;
mod a_tile_in_the_wrong_list_or_in_both_is_not_read;
mod a_tile_of_few_colors_is_saved_as_its_rows;
mod a_tile_of_just_few_enough_colors_is_saved_as_its_rows;
mod a_value_nested_too_deep_or_of_no_known_form_is_told_as_its_document_is_read;
mod a_value_no_document_can_save_is_refused_wherever_an_edit_holds_it;
mod a_value_of_another_type_is_held_as_loading_holds_it;
mod a_write_that_changes_nothing_copies_nothing;
mod adopting_session_state_carries_marks_to_a_reloaded_document;
mod adopting_session_state_carries_series_positions_to_a_reloaded_document;
mod adopting_session_state_carries_text_positions_to_a_reloaded_document;
mod adopting_session_state_for_different_text_is_refused;
mod an_edit_made_by_changes_to_undoes_as_one_step_and_leaves_others_edits;
mod an_edit_made_on_one_merge_lands_on_no_item_another_merge_inserted;
mod an_edit_made_on_our_rich_text_before_a_clean_merge_lands_on_the_merge;
mod an_edit_made_on_our_series_before_a_clean_merge_lands_on_the_merge;
mod an_edit_made_on_our_text_before_a_clean_merge_lands_on_the_merge;
mod an_edit_naming_text_a_document_never_held_is_not_held_by_it;
mod an_edit_of_a_grid_saves_only_the_tiles_it_is_in;
mod an_edit_that_changes_nothing_has_no_step;
mod an_edit_touches_its_field_and_what_holds_it;
mod an_entry_or_a_form_only_a_newer_build_knows_is_told_from_damage;
mod an_entry_this_build_cannot_read_is_kept_and_takes_no_change;
mod an_id_listed_twice_is_held_once_and_edits_land_beside_it;
mod an_insert_into_a_removed_column_changes_nothing;
mod an_insert_reusing_an_id_already_in_the_document_is_refused;
mod an_insert_whose_subtree_lists_an_object_twice_or_itself_is_refused;
mod an_item_of_only_defaults_in_a_series_read_back_is_kept_when_it_is_updated;
mod an_optional_value_reads_back_wherever_it_is_held;
mod an_unknown_critical_property_locks_only_its_object_and_only_when_set;
mod block_refs_are_found_wherever_they_are_kept;
mod block_refs_kept_through_edits_match_a_fresh_walk;
mod both_sides_setting_a_field_to_the_same_value_merge_without_a_conflict;
mod cards_inserted_at_the_same_place_on_both_sides_merge_to_both_in_that_place;
mod cards_inserted_at_the_start_and_the_end_at_once_keep_their_ends;
mod changes_to_carries_a_count_across_its_whole_range;
mod changes_to_carries_objects_and_their_places_into_other_lists;
mod changes_to_leaves_the_text_between_two_changes_untouched;
mod changes_to_marks_and_unmarks_a_rich_text;
mod changes_to_marks_text_that_moved_where_it_now_is;
mod changes_to_moves_only_the_items_out_of_order;
mod changes_to_splices_a_text_between_its_characters;
mod changes_to_turns_any_grid_into_another;
mod changes_to_turns_any_list_into_another;
mod changes_to_turns_any_map_into_another;
mod changes_to_turns_any_rich_text_and_its_marks_into_another;
mod changes_to_turns_any_text_into_another;
mod clearing_a_grid_looks_at_each_cell_a_few_times;
mod copies_of_a_document_share_what_neither_changed;
mod count_changes_made_at_once_add_up_in_either_order;
mod counts_merge_by_adding_both_sides;
mod counts_saturate_instead_of_wrapping;
mod each_part_lists_the_blocks_its_own_objects_reference;
mod editing_inserting_or_removing_one_object_in_a_large_list_changes_one_part;
mod formatting_and_typing_at_once_converge_in_either_order;
mod grids_merge_cell_by_cell_and_keep_coordinates_across_a_resize;
mod holders_carried_into_each_other_on_each_side_merge_with_places_that_fit;
mod inserting_touches_the_list_and_everything_inserted;
mod latest_map_keys_merge_to_their_later_write_and_a_later_removal_wins;
mod latest_values_merge_to_the_later_write_without_a_conflict;
mod list_ids_survive_saving_and_a_repeated_id_gets_a_fresh_one;
mod many_waiting_inserts_moves_and_removals_rebase_as_they_replay;
mod map_entries_merge_key_by_key;
mod merged_toward_ends_a_line_another_was_put_after;
mod merged_toward_keeps_a_line_inserted_beside_a_line_changed;
mod merged_toward_keeps_lines_each_side_changed_in_a_rich_text;
mod merged_toward_keeps_the_hand_edits_order_for_items_both_moved;
mod merged_toward_keeps_what_both_inserted_at_one_place_and_refuses_a_long_line_both_changed;
mod merged_toward_takes_a_latest_value_changed_under_the_stamp_it_read;
mod merging_a_document_with_itself_changes_nothing;
mod merging_a_move_on_one_side_with_an_edit_on_the_other_keeps_both;
mod merging_documents_loaded_apart_leaves_what_neither_changed;
mod merging_restores_a_column_one_side_removed_while_the_other_filled_it;
mod moving_one_object_in_a_large_list_changes_two_parts;
mod nodes_moved_into_each_other_on_each_side_merge_without_a_cycle;
mod objects_nest_only_as_deep_as_a_document_loads;
mod one_field_set_on_both_sides_conflicts_and_keeps_ours;
mod one_step_undoes_every_change_an_edit_made;
mod painting_outside_a_grid_or_with_the_wrong_cell_size_changes_nothing;
mod properties_kept_for_a_newer_build_merge_key_by_key;
mod puts_to_different_keys_at_once_both_land;
mod random_edits_from_several_clients_converge_on_one_tree;
mod reading_one_object_alone_leaves_out_what_it_holds_of_its_kind;
mod redo_leaves_a_field_someone_else_changed_after_the_undo;
mod removals_are_kept_in_memory_and_never_saved;
mod removing_a_column_while_the_other_side_moves_a_card_out_of_it_keeps_only_that_card;
mod removing_a_holder_someone_put_something_in_meanwhile_is_refused;
mod removing_a_holder_that_things_are_to_leave_first_is_refused_if_one_did_not;
mod removing_touches_the_list_and_everything_that_was_inside;
mod reorders_of_different_cards_on_each_side_merge_to_both;
mod repeated_parts_count_the_memory_they_take;
mod replicas_loading_the_same_bytes_share_positions_and_exchange_edits;
mod rereading_a_series_matches_a_fresh_read_after_any_edit;
mod rich_text_changed_on_the_same_line_on_each_side_conflicts_with_markers;
mod rich_text_formatted_and_typed_on_different_lines_merges_cleanly;
mod rich_text_saves_its_formatting_as_byte_ranges_and_reloads_it;
mod saving_the_same_document_twice_gives_the_same_parts;
mod sealing_a_keystroke_into_a_long_text_chunks_and_hashes_about_one_part;
mod setting_a_field_of_a_removed_card_changes_nothing;
mod stored_parts_are_found_by_place_and_checked;
mod strokes_into_different_grids_undo_separately;
mod text_changed_on_different_lines_on_each_side_merges_cleanly;
mod text_changed_on_the_same_line_on_each_side_conflicts_with_markers;
mod the_objects_that_name_a_block_are_found_at_any_depth;
mod the_same_value_put_under_a_key_on_both_sides_merges_without_a_conflict;
mod three_cards_move_in_one_change_and_undo_puts_them_back;
mod two_inserts_after_the_same_card_at_once_both_land_after_it;
mod typing_in_a_large_text_changes_one_part;
mod undo_leaves_a_field_someone_else_changed_since;
mod undo_of_map_entries_restores_only_what_nobody_changed_since;
mod undo_puts_a_removed_column_back_with_its_cards;
mod undoing_a_format_takes_back_only_that_format;
mod undoing_a_move_gives_back_the_place_it_took;
mod undoing_a_move_puts_the_card_back_even_after_someone_moved_it_since;
mod undoing_a_move_puts_the_card_back_where_it_was;
mod undoing_a_put_of_a_new_key_removes_it_unless_someone_changed_it_since;
mod undoing_a_removal_leaves_what_was_moved_out_before_it_where_it_went;
mod undoing_a_removal_puts_the_card_back_after_its_neighbour_was_removed_since;
mod undoing_an_add_takes_back_only_that_add;
mod undoing_an_edit_to_a_card_removed_since_changes_nothing;
mod undoing_an_insert_removes_the_card_and_redo_puts_it_back;
mod undoing_paint_and_a_crop_restores_only_what_nobody_changed_since;
mod undoing_the_insert_of_a_holder_leaves_it_once_someone_put_something_in_it;
mod undoing_the_removal_of_several_cards_restores_their_order;
mod what_two_sides_nest_too_deep_together_merges_to_what_loads;
mod writing_a_field_leaves_its_siblings_and_an_earlier_copy_as_they_were;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Board {
    title: String,
    votes: Count,
    columns: List<Column>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Column {
    name: String,
    cards: List<Card>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Card {
    text: String,
    done: bool,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Crate {
    shows: Option<BlockRef>,
    notes: List<Tag>,
    shelves: List<Crate>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Tag {
    about: Option<BlockRef>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Node {
    name: String,
    children: List<Node>,
}

/// A thing on a plane, `at` a place on what holds it.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Thing {
    name: String,
    at: Placed<i32>,
    inside: List<Thing>,
}

/// A plane with a tray at 100, a box at 200 and a cup at 5, and the ids of the three.
fn plane() -> (Document<Thing>, [ObjectId; 3]) {
    let mut plane = Document::default();
    let mut put = |name: &str, at| {
        let thing = Thing {
            name: name.to_owned(),
            at: Placed(at),
            inside: List::default(),
        };
        let (id, change) = Thing::INSIDE.insert(ObjectId::ROOT, Anchor::End, &thing);
        plane.apply(&change.into());
        id
    };
    let ids = [put("tray", 100), put("box", 200), put("cup", 5)];
    (plane, ids)
}

/// `edits` made one after another.
fn after<R: Model>(document: &Document<R>, edits: impl IntoIterator<Item = Change>) -> Document<R> {
    let mut document = document.clone();
    for edit in edits {
        document.apply(&edit.into());
    }
    document
}

fn carried(thing: ObjectId, into: ObjectId, at: i32) -> Change {
    Thing::INSIDE
        .move_into(into, Anchor::End, thing)
        .placing(Thing::AT, &at)
}

fn slid(thing: ObjectId, on: ObjectId, to: i32) -> Change {
    Thing::AT.set_in_list(Thing::INSIDE.of(on), thing, &to)
}

/// Everything on a plane as `name@at`, what a thing holds in brackets behind it.
fn shown(plane: &Document<Thing>) -> String {
    fn show(things: &List<Thing>) -> String {
        let show = |thing: &crate::Item<Thing>| {
            let held = show(&thing.inside);
            let inside = match held.is_empty() {
                true => held,
                false => format!("[{held}]"),
            };
            format!("{}@{}{inside}", thing.name, thing.at.0)
        };
        things.iter().map(show).collect::<Vec<_>>().join(" ")
    }
    assert_eq!(
        Document::from_bytes(&plane.to_bytes()).expect("the plane decodes"),
        *plane
    );
    show(&plane.root().inside)
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Sheet {
    cells: Map<u32, String>,
}

fn cell(document: &Document<Sheet>, key: u32) -> Option<String> {
    document.root().cells.get(&key).cloned()
}

fn card(text: &str) -> Card {
    Card {
        text: text.to_owned(),
        done: false,
    }
}

fn column(name: &str, cards: &[&str]) -> Column {
    Column {
        name: name.to_owned(),
        cards: cards.iter().map(|text| card(text)).collect(),
    }
}

fn board() -> Document<Board> {
    Document::new(&Board {
        title: "Plan".to_owned(),
        votes: Count(0),
        columns: [column("Todo", &["write", "review"]), column("Done", &[])]
            .into_iter()
            .collect(),
    })
}

fn edited(
    document: &Document<Board>,
    changes: impl IntoIterator<Item = Change>,
) -> Document<Board> {
    let mut document = document.clone();
    document.apply(&changes.into_iter().collect());
    document
}

fn columns(document: &Document<Board>) -> Vec<(String, Vec<String>)> {
    document
        .root()
        .columns
        .iter()
        .map(|column| {
            (
                column.name.clone(),
                column.cards.iter().map(|card| card.text.clone()).collect(),
            )
        })
        .collect()
}

fn ids(document: &Document<Board>) -> (ObjectId, ObjectId, ObjectId) {
    let root = document.root();
    let todo = &root.columns[0];
    (todo.id, root.columns[1].id, todo.cards[0].id)
}

fn undone(document: &mut Document<Board>, edit: &Edit) -> crate::Step {
    let step = document.step(edit).expect("the edit changes something");
    document.apply(edit);
    step
}

fn owned(names: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    names
        .iter()
        .map(|(name, cards)| {
            (
                (*name).to_owned(),
                cards.iter().map(|card| (*card).to_owned()).collect(),
            )
        })
        .collect()
}

fn card_id(document: &Document<Board>, text: &str) -> ObjectId {
    document
        .root()
        .columns
        .iter()
        .flat_map(|column| {
            column
                .cards
                .iter()
                .map(|card| (card.id, card.text.clone()))
                .collect::<Vec<_>>()
        })
        .find(|(_, held)| held == text)
        .map(|(id, _)| id)
        .expect("the card is on the board")
}

fn sheet(cells: &[(u32, &str)]) -> Document<Sheet> {
    Document::new(&Sheet {
        cells: cells
            .iter()
            .map(|(key, value)| (*key, (*value).to_owned()))
            .collect(),
    })
}

fn put(document: &Document<Sheet>, cells: &[(u32, Option<&str>)]) -> Document<Sheet> {
    let mut document = document.clone();
    for (key, value) in cells {
        document.apply(
            &Sheet::CELLS
                .put(ObjectId::ROOT, key, value.map(str::to_owned).as_ref())
                .into(),
        );
    }
    document
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Picture {
    pixels: Grid<[u8; 1]>,
}

fn picture(bounds: Bounds) -> Document<Picture> {
    Document::new(&Picture {
        pixels: Grid::new(bounds),
    })
}

fn painted(document: &Document<Picture>, cells: &[(i32, i32, u8)]) -> Document<Picture> {
    let mut changed = document.clone();
    changed.apply(
        &Picture::PIXELS
            .paint(
                ObjectId::ROOT,
                cells.iter().map(|(x, y, value)| (*x, *y, [*value])),
            )
            .into(),
    );
    changed
}

fn pixel(document: &Document<Picture>, x: i32, y: i32) -> Option<u8> {
    document.root().pixels.get(x, y).map(|[value]| value)
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct View {
    scroll: Latest<u32>,
    state: LatestMap<String, u32>,
}

fn stamp(time: u64, origin: u128) -> Stamp {
    Stamp {
        time,
        origin: uuid::Uuid::from_u128(origin),
    }
}

const ALICE: u64 = 1;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Note {
    body: Text,
    lines: List<Line>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Line {
    words: Text,
}

fn note(body: &str) -> Document<Note> {
    Document::new(&Note {
        body: Text::from(body),
        lines: [Line {
            words: Text::from("first"),
        }]
        .into_iter()
        .collect(),
    })
}

fn body(document: &Document<Note>) -> String {
    document.root().body.to_str_lossy().into_owned()
}

fn body_edit(
    document: &Document<Note>,
    build: impl FnOnce(&crate::Sequence<u8>) -> Option<SeqOp<u8>>,
) -> Edit {
    let sequence = document
        .text(ObjectId::ROOT, Note::BODY)
        .expect("the note has a body");
    Note::BODY
        .edit(
            ObjectId::ROOT,
            build(sequence).expect("the edit changes something"),
        )
        .into()
}

fn typed_into(document: &mut Document<Note>, index: usize, typed: &str) -> Edit {
    let edit = body_edit(document, |body| {
        body.insert(ALICE, index, typed.as_bytes().to_vec())
    });
    document.apply(&edit);
    edit
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Caption {
    words: RichText,
}

fn caption(text: &str, seeds: Vec<Seed>) -> Document<Caption> {
    Document::new(&Caption {
        words: RichText::new(text, seeds),
    })
}

fn bold(range: std::ops::Range<usize>) -> Seed {
    Seed {
        range,
        scope: Scope::Inline,
        expand: Expand::After,
        key: Name::new("bold"),
        value: MarkValue::Bool(true),
    }
}

fn heading(range: std::ops::Range<usize>) -> Seed {
    Seed {
        range,
        scope: Scope::Block,
        expand: Expand::After,
        key: Name::new("heading"),
        value: MarkValue::Int(1),
    }
}

fn words(document: &Document<Caption>) -> String {
    document.root().words.to_str_lossy().into_owned()
}

fn seeds(document: &Document<Caption>) -> Vec<Seed> {
    document.root().words.seeds().to_vec()
}

fn format(
    document: &Document<Caption>,
    client: u64,
    range: std::ops::Range<usize>,
    key: &str,
    value: Option<MarkValue>,
) -> Edit {
    let rich = document
        .rich(ObjectId::ROOT, Caption::WORDS)
        .expect("the caption has words");
    let mark = rich
        .format(
            client,
            range,
            Scope::Inline,
            Expand::After,
            &Name::new(key),
            value,
        )
        .expect("the range is in the text");
    Caption::WORDS.mark(ObjectId::ROOT, mark).into()
}

fn type_into(document: &Document<Caption>, client: u64, index: usize, typed: &str) -> Edit {
    let rich = document
        .rich(ObjectId::ROOT, Caption::WORDS)
        .expect("the caption has words");
    let op = rich
        .text
        .insert(client, index, typed.as_bytes().to_vec())
        .expect("the index is in the text");
    Caption::WORDS.edit(ObjectId::ROOT, op).into()
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Trace {
    points: Series<f32>,
}
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct OldTrace {
    points: Vec<f32>,
}
fn trace(points: &[f32]) -> Document<Trace> {
    Document::new(&Trace {
        points: points.to_vec().into(),
    })
}
fn grown(document: &Document<Trace>, points: &[f32]) -> Change {
    let held = document
        .series(ObjectId::ROOT, Trace::POINTS)
        .expect("the trace holds its points");
    Trace::POINTS
        .update(ObjectId::ROOT, held, points)
        .expect("the points changed")
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Deck {
    cards: List<Card>,
}

fn prose(seed: u64, count: usize) -> String {
    const WORDS: [&str; 16] = [
        "alpha", "brick", "cloud", "delta", "ember", "frost", "grove", "harbor", "ink", "jolt",
        "kiln", "lumen", "moss", "north", "orbit", "pine",
    ];
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        out.push(WORDS[(state % 16) as usize]);
    }
    out.join(" ")
}

fn numbered(index: u64) -> ObjectId {
    ObjectId::from_uuid(uuid::Uuid::from_u128(u128::from(index) + 1))
}

fn deck(count: u64) -> Document<Deck> {
    Document::new(&Deck {
        cards: List::with_ids((0..count).map(|index| {
            (
                numbered(index),
                Card {
                    text: prose(index, 12),
                    done: false,
                },
            )
        })),
    })
}

/// How many parts `after` has that `before` doesn't, besides its root, which
/// changes with anything.
fn changed_parts(before: &crate::DocumentPart, after: &crate::DocumentPart) -> usize {
    let old: std::collections::BTreeSet<_> = before.all().iter().map(|part| part.hash()).collect();
    after
        .all()
        .iter()
        .skip(1)
        .map(|part| part.hash())
        .filter(|hash| !old.contains(hash))
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

fn from_parts<R: Model>(root: &crate::DocumentPart) -> Document<R> {
    let mut bytes = Vec::new();
    root.write(&mut bytes);
    Document::from_bytes(&bytes).expect("the parts load")
}

fn todo_column(cards: &[&str]) -> (Document<Board>, ObjectId) {
    let document = Document::new(&Board {
        columns: [column("Todo", cards)].into_iter().collect(),
        ..Board::default()
    });
    let todo = document.root().columns[0].id;
    (document, todo)
}

fn card_ids(document: &Document<Board>, texts: &[&str]) -> Vec<ObjectId> {
    texts.iter().map(|text| card_id(document, text)).collect()
}

/// A document of every kind of field, for `changes_to`'s property tests.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Everything {
    name: String,
    count: Count,
    items: List<Branch>,
    table: Map<u32, String>,
    pixels: Grid<[u8; 2]>,
    log: Series<u32>,
    body: Text,
    note: RichText,
    seen: LatestMap<u32, String>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Branch {
    label: String,
    weight: Count,
    under: List<Branch>,
}

/// The indexes of the fields `one` and `other` each hold a value of their own for.
fn apart(one: &crate::Fields, other: &crate::Fields) -> Vec<usize> {
    assert_eq!(one.len(), other.len());
    (0..one.len())
        .filter(|index| !std::ptr::eq(&one[*index], &other[*index]))
        .collect()
}

/// A deterministic generator for property tests: the same seed, the same cases.
struct Cases(u64);

impl Cases {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound.max(1)
    }

    fn chance(&mut self, out_of: u64) -> bool {
        self.below(out_of) == 0
    }

    fn word(&mut self) -> String {
        (0..self.below(6))
            .map(|_| char::from(b'a' + self.below(5) as u8))
            .collect()
    }

    fn id(&mut self) -> ObjectId {
        ObjectId::from_uuid(uuid::Uuid::from_u64_pair(self.next(), self.next()))
    }
}

/// `document` made into `wanted` with `changes_to`: what it reads as then, and what `wanted`
/// reads as, for the caller to compare.
fn changed_to(
    document: &Document<Everything>,
    wanted: &Document<Everything>,
) -> Document<Everything> {
    let mut changed = document.clone();
    changed.apply(&Edit(document.changes_to(wanted)));
    changed
}

/// A part as it is stored: a value of wire type `wire`, of `contents`, encoded alone.
fn part(wire: Wire, contents: &[u8]) -> Vec<u8> {
    let mut w = be_wasm_schema::Writer::new();
    w.raw_field(be_wasm_schema::Key::new(1), wire, contents);
    w.into_bytes()
}

/// What a `Wire::Parts` value standing for one of `wire` holds: the hashes of `parts`.
fn names(wire: Wire, parts: &[&[u8]]) -> Vec<u8> {
    let mut names = vec![wire as u8];
    for part in parts {
        names.extend_from_slice(be_lib_parts::Hash::of(part).as_bytes());
    }
    names
}

/// A document's root part whose one field is in the parts `names` name.
fn root_of(names: Vec<u8>) -> Vec<u8> {
    let mut root = be_wasm_schema::Writer::new();
    root.raw_field(be_wasm_schema::Key::new(1), Wire::Parts, &names);
    part(Wire::Message, &root.into_bytes())
}

/// A chain of `depth` nodes below the root, outermost first, the innermost named `name`.
fn chain(depth: usize, name: &str) -> (Document<Node>, Vec<ObjectId>) {
    let mut document = Document::<Node>::default();
    let mut ids = Vec::new();
    let mut parent = ObjectId::ROOT;
    for level in 1..=depth {
        let node = Node {
            name: if level == depth { name } else { "" }.to_owned(),
            children: List::default(),
        };
        let (id, insert) = Node::CHILDREN.insert(parent, Anchor::End, &node);
        document.apply(&insert.into());
        ids.push(id);
        parent = id;
    }
    (document, ids)
}
fn count(node: &Node) -> usize {
    node.children.iter().map(|child| 1 + count(child)).sum()
}
fn loads(document: &Document<Node>) {
    let loaded = Document::<Node>::from_bytes(&document.to_bytes()).expect("it loads");
    assert_eq!(loaded, *document);
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum Cell {
    Number(u32),
    Word(String),
}
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerCell {
    Number(u32),
    /// Not a word.
    Word(u32),
    Linked(BlockRef),
}
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Cells {
    rows: List<CellRow>,
}
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct CellRow {
    cells: Map<u32, Cell>,
    name: String,
    #[schema(unknown)]
    misread: Option<Misread>,
}
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerCells {
    rows: List<NewerCellRow>,
}
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerCellRow {
    cells: Map<u32, NewerCell>,
    name: String,
}
fn held(cells: impl IntoIterator<Item = (u32, NewerCell)>) -> Document<Cells> {
    let row = NewerCellRow {
        cells: cells.into_iter().collect(),
        name: String::new(),
    };
    let rows = List::with_ids([(ObjectId::from_uuid(Uuid::from_u128(1)), row)]);
    let newer = Document::new(&NewerCells { rows });
    Document::from_bytes(&newer.to_bytes()).expect("the bytes decode")
}
