use std::sync::Arc;

use super::*;

mod a_delete_to_the_lines_edge_takes_only_the_break_when_already_there;
mod a_file_replaced_whole_changes_between_characters;
mod a_file_replaced_whole_keeps_the_cursor_between_two_changes;
mod a_folded_line_moves_with_what_is_under_it;
mod a_long_fenced_block_stays_code_wherever_it_is_read;
mod a_moved_item_numbers_the_lists_it_left_and_joined;
mod a_moved_item_of_rich_text_keeps_its_formats_and_leaves_the_others_theirs;
mod a_selection_grows_by_syntax_after_edits_as_in_a_new_text;
mod an_item_lands_only_in_a_list_and_as_deep_as_its_neighbours_allow;
mod an_item_moved_deeper_takes_its_parents_indentation;
mod an_item_moves_where_the_text_ends_in_no_newline;
mod an_item_moves_with_everything_under_it_and_its_caret;
mod an_item_with_nothing_in_it_yet_goes_deeper_and_back_as_one_with_words;
mod an_item_with_nothing_in_it_yet_looks_as_one_with_words;
mod atomic_units_are_single_cursor_units;
mod changes_past_a_number_are_told_as_one_where_they_are_closest;
mod changes_since_a_revision_are_told_apart;
mod changes_tell_what_random_edits_left_as_it_was;
mod code_over_several_lines_is_coloured_by_what_it_goes_on_from;
mod collapse_and_uncollapse_affect_touched_lines;
mod collapsed_section_reveals_temporarily_around_the_cursor;
mod colours_after_edits_far_apart_match_those_of_a_new_text;
mod core;
mod ctrl_d;
mod document_moves_reach_the_ends_from_a_selection_and_extend_it;
mod double_click_selects_an_atomic_unit_whole;
mod double_click_selects_the_word_beside_the_caret_within_its_line;
mod down_and_up_arrows_step_through_a_fenced_code_block;
mod down_arrow_skips_past_a_collapsed_section;
mod dragging_back_after_selecting_past_the_edge_follows_the_pointer;
mod each_of_several_cursors_moves_its_own_lines_or_items;
mod enter_in_a_nested_item_indents_the_next_as_that_line_is;
mod every_item_moved_to_every_gap_reads_back_as_it_was_put;
mod find_matches_is_case_insensitive_by_default;
mod find_matches_matches_are_non_overlapping;
mod find_matches_respects_case_sensitive_flag;
mod find_matches_returns_empty_for_empty_query;
mod find_next_cycles_through_matches_and_wraps;
mod find_previous_cycles_through_matches_and_wraps;
mod find_status_reports_current_match_index;
mod has_stop;
mod home_and_end_at_a_line_edge_stay_on_the_line;
mod home_and_end_go_from_where_a_selection_moves_to_the_edge_of_its_line;
mod ime_a_composing_region_over_existing_text_is_recomposed;
mod ime_any_other_command_ends_the_composition;
mod ime_commit_replaces_the_composition_and_ends_it;
mod ime_composing_text_is_written_into_the_document_and_replaced_as_it_changes;
mod ime_composition_excludes_text_inserted_after_its_last_byte;
mod ime_delete_surrounding_removes_text_beside_the_selection;
mod ime_replace_text_swaps_a_typed_word_for_a_suggestion;
mod ime_state_reports_the_text_around_the_selection;
mod indentation_width_is_configured_through_operations;
mod lines_move_past_the_ones_beside_them_and_items_with_theirs;
mod looking_where_an_item_lands_in_a_long_text_reads_none_of_it;
mod markdown_a_last_line_reads_as_if_a_newline_ended_it;
mod markdown_a_list_code_lines_spaces_up_to_its_fence_are_its_marker;
mod markdown_a_rule_at_the_end_stays_a_rule_through_enter_and_backspace;
mod markdown_block_styles;
mod markdown_checkbox_toggle;
mod markdown_code_blocks_are_highlighted_by_their_language;
mod markdown_formatting;
mod markdown_formatting_toggles_off;
mod markdown_incremental_edit;
mod markdown_inline_code_escapes_backtick_runs;
mod markdown_inline_code_pads_backtick_edges;
mod markdown_inline_code_toggle_off;
mod markdown_inline_styles;
mod markdown_invalid_utf8;
mod markdown_lines_are_described_from_the_parse_tree;
mod markdown_list_newline;
mod markdown_plain_punctuation;
mod markdown_styles_hold_across_style_windows;
mod markdown_windows_follow_edits_inside_them;
mod ones_own_caret_in_what_the_text_no_longer_holds_is_where_typing_goes_in;
mod positions_follow_edits_and_come_back_with_undo;
mod positions_follow_their_byte_through_replacement_and_undo;
mod positions_in_a_large_buffer_resolve_back_to_their_index;
mod raw_bytes;
mod replace_all_matches_does_nothing_when_there_are_no_matches;
mod replace_all_matches_replaces_every_match;
mod replace_match_does_nothing_when_selection_is_not_on_a_match;
mod replace_match_replaces_current_and_advances_to_next_match;
mod rich_text_a_code_block_is_decorated_by_its_language;
mod rich_text_a_heading_covers_its_line_and_enter_at_its_end_starts_a_body_line;
mod rich_text_a_link_does_not_grow_as_text_is_typed_at_its_end;
mod rich_text_a_paste_between_two_rich_texts_keeps_bold_links_and_an_embed;
mod rich_text_a_pasted_fragment_never_splits_a_character_or_keeps_an_unsafe_link;
mod rich_text_a_style_toggled_at_the_caret_applies_to_what_is_typed_next;
mod rich_text_a_style_toggled_at_the_caret_carries_across_enter;
mod rich_text_a_transform_composes_generic_operations;
mod rich_text_a_void_is_one_step_for_the_caret_and_carries_its_props;
mod rich_text_an_item_and_what_is_under_it_go_one_level_or_none;
mod rich_text_backspace_at_a_block_start_lifts_its_props;
mod rich_text_backspace_inside_a_code_block_joins_its_lines;
mod rich_text_bold_toggles_over_a_selection;
mod rich_text_enter_at_the_start_of_a_checked_item_keeps_it_checked;
mod rich_text_enter_continues_a_list_and_lifts_out_of_an_empty_item;
mod rich_text_enter_on_a_second_blank_line_ends_a_code_block;
mod rich_text_enter_on_an_empty_nested_item_outdents_it;
mod rich_text_formats_kept_across_edits_match_formats_resolved_afresh;
mod rich_text_html_written_from_a_copy_reads_back_into_its_marks;
mod rich_text_joining_lines_keeps_the_first_lines_block;
mod rich_text_marks_converge_in_any_order;
mod rich_text_moving_past_a_styled_last_line_opens_a_plain_line;
mod rich_text_pasting_html_from_a_browser_gives_bold_and_links;
mod rich_text_tab_in_a_code_block_indents_its_text;
mod rich_text_tab_indents_a_list_item;
mod rich_text_typing_continues_the_format_before_the_caret;
mod rich_text_undo_and_redo_bring_formatting_back;
mod rich_text_undo_and_redo_restore_every_random_edit;
mod rich_text_undoing_a_join_brings_back_both_lines_blocks;
mod right_arrow_opens_a_collapsed_line;
mod rust_syn_hl;
mod select_up_after_moving_down_starts_from_the_current_column;
mod several_selected_items_move_whole_past_whole_neighbours;
mod shift_click_extends_a_keyboard_selection_from_its_anchor;
mod slices_are_stitched_together_from_chunks;
mod styles_read_before_an_edit_are_redone_around_it;
mod tab_on_items_and_other_lines_does_to_each_what_it_does_alone;
mod tab_takes_an_item_deeper_with_what_is_under_it;
mod tabs_are_used_for_automatic_indentation;
mod the_blank_lines_between_items_go_with_the_one_that_moves;
mod the_last_line_of_rich_text_moves_out_of_a_list_with_nothing_lost;
mod toggle_collapse_at_is_independent_of_the_cursor;
mod toggle_collapse_at_leaves_a_cursor_outside_the_section_untouched;
mod toggle_collapse_at_moves_the_cursor_out_of_a_newly_hidden_section;
mod toml_syn_hl;
mod triple_click_at_the_end_selects_the_last_line;
mod up_arrow_skips_past_a_collapsed_section;
mod virtual_end_anchors_follow_edits_without_adding_a_byte;
mod visual_rows_a_caret_in_an_unbuilt_row_moves_by_source_line;
mod visual_rows_a_row_ending_in_a_wrap_settles_before_it;
mod visual_rows_a_row_inside_a_collapsed_section_falls_back_to_source_lines;
mod visual_rows_duplicate_adds_a_caret_on_the_next_row;
mod visual_rows_select_extends_every_cursor_by_a_row;
mod visual_rows_up_and_down_follow_wrapped_rows;
mod zig_syn_hl;

fn rendered_highlight(tester: &mut EditorTester, offset: usize) -> String {
    let highlight = tester.editor.highlight();
    let read = tester.editor.document().read().unwrap();
    let document = DocumentView::new(&*read);
    let mut result = String::new();
    let mut previous = SynHlColorScope::Invalid;
    for index in offset..document.len() {
        let scope = highlight.advance_and_read(index);
        let byte = document.bytes()[index];
        if !byte.is_ascii_whitespace() && scope != previous {
            result.push('<');
            result.push_str(scope.as_str());
            result.push('>');
        }
        previous = scope;
        result.push(char::from(byte));
    }
    result
}

fn formatted(tester: &EditorTester) -> String {
    let read = tester.editor.document().read().unwrap();
    let formats = read.formats().expect("a rich text document has formats");
    let bytes = DocumentView::new(&*read).bytes().to_vec();
    let mut result = String::new();
    let mut previous = MarkSet::default();
    for (index, byte) in bytes.iter().enumerate() {
        let block = formats.block_at(index).unwrap();
        if index == block.start && !block.props.is_empty() {
            result.push_str(&format!("[{}]", tag(&block.props)));
        }
        let marks = formats.marks_at(index).unwrap();
        if *marks != previous {
            result.push_str(&format!("{{{}}}", tag(marks)));
            previous = marks.clone();
        }
        result.push(char::from(*byte));
    }
    result
}

fn tag(marks: &MarkSet) -> String {
    marks
        .iter()
        .map(|(key, value)| match value {
            Value::Bool(true) => key.to_string(),
            Value::Bool(false) => format!("!{key}"),
            Value::Int(value) => format!("{key}={value}"),
            Value::Text(value) => format!("{key}={value}"),
            Value::Other(_) => format!("{key}=?"),
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn select(tester: &mut EditorTester, range: std::ops::Range<usize>) {
    tester.execute(EditorCommand::SetSelection {
        anchor: tester.pos(range.start),
        focus: tester.pos(range.end),
    });
}

fn tool(tester: &mut EditorTester, name: &str) {
    let schema = tester.editor.schema();
    let tool = schema
        .tools()
        .iter()
        .find(|tool| tool.name == name)
        .copied()
        .expect("the schema has the tool");
    let selected = tester.editor.selected().unwrap();
    tester.execute((tool.command)(&selected));
}

fn active(tester: &EditorTester, name: &str) -> bool {
    let schema = tester.editor.schema();
    let tool = schema
        .tools()
        .iter()
        .find(|tool| tool.name == name)
        .unwrap();
    (tool.active)(&tester.editor.selected().unwrap())
}

pub(crate) struct Random(pub u64);

impl Random {
    pub fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % bound.max(1)
    }
}

struct EditorTester {
    editor: Core,
}

impl EditorTester {
    fn new(initial: impl AsRef<[u8]>) -> Self {
        Self::with_language(initial, TextLanguage::Zig)
    }

    fn with_language(initial: impl AsRef<[u8]>, language: TextLanguage) -> Self {
        let mut editor = Core::new(Arc::new(TextBuffer::new(initial)));
        editor.set_language(language);
        Self { editor }
    }

    fn rich(initial: impl AsRef<[u8]>) -> Self {
        let mut editor = Core::new(Arc::new(TextBuffer::new(initial)));
        editor.set_language(TextLanguage::RichText);
        editor.set_schema(Arc::new(schema::basic::Basic));
        let start = editor.position(0);
        editor.select(Selection::at(start));
        Self { editor }
    }

    /// The lines whose fold hides what is under them.
    fn folded(&self) -> Vec<usize> {
        let folds = self.editor.folds().into_iter();
        folds
            .filter(|fold| !fold.revealed)
            .map(|fold| fold.line)
            .collect()
    }

    fn bytes(&self) -> Vec<u8> {
        let read = self.editor.document().read().unwrap();
        DocumentView::new(&*read).bytes().to_vec()
    }

    fn pos(&self, byte: usize) -> Position {
        self.editor.position(byte)
    }

    fn execute(&mut self, command: EditorCommand<'_>) {
        self.editor.execute_command(command);
    }

    fn set_cursor(&mut self, position: Position) {
        self.execute(EditorCommand::SetSelection {
            anchor: position,
            focus: position,
        });
    }

    fn expect_content(&self, expected: impl AsRef<[u8]>) {
        let read = self.editor.document().read().unwrap();
        let document = DocumentView::new(&*read);
        let mut markers = Vec::new();
        for cursor in self.editor.cursor_positions() {
            let anchor = cursor.pos.anchor.resolve(&document);
            let focus = cursor.pos.focus.resolve(&document);
            if anchor == focus {
                markers.push((focus, b'|'));
            } else if anchor < focus {
                markers.push((anchor, b'['));
                markers.push((focus, b'|'));
            } else {
                markers.push((focus, b'|'));
                markers.push((anchor, b']'));
            }
        }
        markers.sort_by_key(|(index, _)| *index);
        let mut actual = Vec::new();
        for index in 0..=document.len() {
            actual.extend(
                markers
                    .iter()
                    .filter(|(marker_index, _)| *marker_index == index)
                    .map(|(_, marker)| *marker),
            );
            if let Some(byte) = document.bytes().get(index) {
                actual.push(*byte);
            }
        }
        assert_eq!(
            actual,
            expected.as_ref(),
            "cursors: {:?}",
            self.editor.cursor_positions()
        );
    }
}

fn backspace() -> EditorCommand<'static> {
    EditorCommand::Delete {
        direction: LRDirection::Left,
        stop: CursorLeftRightStop::UnicodeGraphemeCluster,
    }
}

/// A view that shows the text in the rows it is given, one column per byte.
/// Rows outside `built` are not laid out.
struct Grid {
    rows: Vec<std::ops::Range<usize>>,
    built: std::ops::Range<usize>,
}

impl Grid {
    fn new(rows: Vec<std::ops::Range<usize>>) -> Self {
        let built = 0..rows.len();
        Self { rows, built }
    }

    fn row_of(&self, index: usize) -> usize {
        self.rows
            .partition_point(|row| row.start <= index)
            .saturating_sub(1)
    }
}

impl VisualRows for Grid {
    fn caret_x(&self, index: usize) -> Option<f32> {
        let row = self.row_of(index);
        self.built
            .contains(&row)
            .then(|| (index - self.rows[row].start) as f32)
    }

    fn step(&self, index: usize, direction: UDDirection, x: f32) -> RowStep {
        let row = self.row_of(index);
        let target = match direction {
            UDDirection::Up => row.checked_sub(1),
            UDDirection::Down => Some(row + 1).filter(|target| *target < self.rows.len()),
        };
        let Some(target) = target else {
            return RowStep::Edge;
        };
        if !self.built.contains(&row) || !self.built.contains(&target) {
            return RowStep::Unknown;
        }
        let bytes = self.rows[target].clone();
        RowStep::Row {
            nearest: (bytes.start + x.round() as usize).min(bytes.end),
            wrapped_end: self
                .rows
                .get(target + 1)
                .is_some_and(|next| next.start == bytes.end),
            bytes,
        }
    }
}

fn by_row(
    rows: &dyn VisualRows,
    direction: UDDirection,
    mode: VerticalMoveMode,
) -> EditorCommand<'_> {
    EditorCommand::MoveCursorUpDown {
        direction,
        mode,
        metric: CursorHorizontalPositionMetric::Screen(rows),
        stop: CursorLeftRightStop::UnicodeGraphemeCluster,
    }
}

/// Moves the item on the line `item` begins to above the one `to` begins, or to the text's end.
fn move_item(tester: &mut EditorTester, item: &str, to: &str, depth: usize) {
    let text = String::from_utf8(tester.bytes()).unwrap();
    let line = |line: &str| {
        let mut starts = text.match_indices(line).map(|(at, _)| at);
        let start = starts.find(|at| *at == 0 || text.as_bytes()[at - 1] == b'\n');
        start.unwrap_or_else(|| panic!("no line {line:?} in {text:?}"))
    };
    let from = tester.pos(line(item));
    let to = tester.pos(match to {
        "" => text.len(),
        to => line(to),
    });
    tester.execute(EditorCommand::MoveItem {
        item: from,
        to,
        depth,
    });
}
