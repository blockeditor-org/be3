use be_sdk_beui::PeerPresence;
use be_sdk_beui::be_block_content::block_url::block_url;
use be_sdk_beui::be_block_content::presence::{PresenceKind, UserActive};
use be_sdk_beui::be_block_content::{BlockContent, Thumbhash};
use be_sdk_beui::beui::Modifiers;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery, ChildContent, ChildMode, ChildPlacement};
use be_type_image::ImageContent;

use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_sdk_text::SharedCaret;
use beui::Key;
use beui_text_editor_core::{Pos, Position};
use uuid::Uuid;

use super::*;
use crate::presence::TextCursor;
use crate::root::TextRoot;
use crate::root::embeds::{image_embed_directive, parse_embeds};
use crate::root::state::LineNumbers;
use be_sdk_beui::ChildPreview;
use be_sdk_beui::be_block_content::be_block_model::Sequence;
use be_sdk_beui::be_block_content::{EditorView, EditorViewContent};
use be_type_text::{TextBlock, TextContent};
use beui::Sides;
use beui::Vec2;
use beui::styled::ScrollAnchor;
use std::ops::Range;
mod a_block_dragged_onto_a_text_is_linked_where_it_is_dropped;
mod a_block_in_a_text_goes_to_the_edges_of_the_page_or_of_the_column;
mod a_block_picked_from_the_format_bar_is_embedded_at_the_caret_and_typing_goes_on_behind_it;
mod a_block_that_cannot_be_shown_says_so_in_a_line;
mod a_block_with_no_picture_shows_its_icon_and_name;
mod a_bullet_a_peer_makes_a_task_draws_a_checkbox;
mod a_bullet_typed_into_a_task_draws_a_checkbox;
mod a_caret_beside_a_table_pipe_stands_by_the_cells_content;
mod a_code_block_in_a_list_in_a_quote_starts_where_its_items_text_does;
mod a_deleted_block_says_so_and_its_name_from_the_toolbar_and_the_menu;
mod a_fenced_block_is_highlighted_in_the_language_it_names;
mod a_finger_selects_a_word_drags_its_handles_and_lets_go_of_it;
mod a_hit_on_a_word_selects_it_whole_and_never_inside_another;
mod a_line_just_wide_enough_keeps_its_last_word_and_its_newline;
mod a_line_number_too_long_for_the_gutter_is_cut_to_its_last_digits;
mod a_link_naming_another_organization_shows_a_block_that_is_here;
mod a_link_to_a_block_you_cannot_see_reads_no_access_beside_one_you_can;
mod a_long_text_fades_at_the_edges_it_scrolls_past_beside_its_scrollbar;
mod a_long_word_wraps_at_the_edge_and_short_words_after_it_stay_inside;
mod a_paste_soon_after_typing_is_undone_on_its_own;
mod a_peers_caret_and_selection_are_drawn_in_their_color;
mod a_peers_edit_in_the_middle_of_a_word_leaves_it_one_undo_step;
mod a_phone_formats_from_a_bar_above_the_keyboard;
mod a_picture_at_an_https_address_stays_a_link;
mod a_picture_in_a_code_block_is_written_out;
mod a_picture_in_a_text_opens_at_a_double_click_or_enter_and_from_the_toolbar_for_a_finger;
mod a_picture_in_a_text_shows_alone_and_its_line_over_it_while_the_caret_is_in_it;
mod a_picture_not_measured_yet_takes_the_size_it_says;
mod a_preview_is_the_text_alone_and_says_nothing_of_who_sees_it;
mod a_quoted_code_lines_prefix_takes_the_gutter_before_its_background;
mod a_quotes_prefix_takes_the_bar_and_the_gap_beside_it;
mod a_read_only_text_in_hex_view_takes_no_typing_or_deleting;
mod a_reference_unlinked_while_the_text_is_open_is_rewritten_under_the_caret;
mod a_reopened_text_opens_scrolled_where_it_was_and_keeps_its_caret;
mod a_rule_hides_its_characters_and_gives_each_an_equal_share_of_the_line;
mod a_selected_rule_is_filled_across_the_whole_rule;
mod a_selection_across_a_table_pipe_fills_the_room_between_the_cells;
mod a_short_table_row_closes_after_its_own_last_cell;
mod a_table_rule_is_drawn_only_where_its_row_has_a_pipe;
mod a_tall_picture_in_a_list_and_a_tall_canvas_are_seen_whole_too;
mod a_tall_picture_in_a_preview_of_a_text_is_as_high_as_its_width_makes_it;
mod a_tall_picture_in_a_text_is_low_enough_to_see_all_of_it_at_once;
mod a_tall_picture_in_a_wide_window_is_as_high_as_it_shows;
mod a_tap_near_the_bottom_places_the_caret_above_the_format_bar;
mod a_task_is_a_checkbox_before_a_word_is_written_in_it;
mod a_text_given_the_keyboard_shows_a_picture_it_starts_with_and_not_its_line;
mod a_text_given_the_keyboard_takes_the_caret;
mod a_text_of_an_indentation_only_a_newer_version_knows_is_read_only;
mod a_text_only_scrolled_takes_its_caret_in_the_first_line_in_view;
mod a_text_opened_at_a_search_hit_selects_its_words;
mod a_text_that_may_only_be_read_offers_no_block_and_no_formats_and_takes_no_block_picked_before;
mod a_very_wide_picture_is_as_high_as_a_line_and_cut_at_its_sides;
mod a_wide_document_is_centered_and_a_wide_table_reaches_into_the_margin;
mod an_empty_text_says_to_start_writing;
mod checkboxes_and_block_chips_line_up_with_their_text;
mod classifies_markdown_image;
mod code_is_painted_on_its_background;
mod control_characters_take_the_room_of_their_names;
mod each_language_is_saved_by_the_name_it_was;
mod going_to_someone_under_a_folded_line_goes_to_that_line;
mod hex_view_keys_follow_apples_conventions_there_and_ctrls_elsewhere;
mod image_embed_directive_uses_markdown_image;
mod image_embed_directive_uses_plain_url;
mod inline_code_keeps_its_background_where_it_wraps;
mod leaving_the_text_for_its_bytes_closes_the_find_bar_and_asks_for_no_focus;
mod line_numbers_are_hidden_until_chosen_and_kept_in_the_view;
mod lists_and_quotes_are_painted_with_bullets_and_bars;
mod markdown_is_painted_with_its_styles;
mod moving_the_caret_by_keys_or_with_a_mouse_shifts_nothing;
mod moving_the_caret_with_a_finger_shifts_nothing;
mod nested_and_tight_quotes_take_a_column_per_level;
mod nothing_shifts_as_an_input_method_takes_a_word_up;
mod nothing_shifts_as_the_caret_moves_in_a_text_that_may_only_be_read;
mod nothing_shifts_as_the_caret_moves_with_a_line_folded;
mod nothing_shifts_as_the_caret_moves_with_the_find_bar_open;
mod peers_carets_follow_their_presence;
mod pressing_another_person_brings_their_caret_into_view;
mod pressing_the_format_bar_keeps_the_focus_and_the_selection_in_the_text;
mod quick_typing_undoes_a_word_at_a_time;
mod quoted_lists_rules_and_tables_lay_their_prefix_over_the_gutter;
mod selecting_a_grapheme_keeps_prepend_with_ascii;
mod selecting_text_does_not_move_it;
mod shrinking_the_view_keeps_the_caret_in_sight_and_tells_the_input_method_where_it_is;
mod someone_whose_caret_is_in_what_was_not_heard_yet_is_shown_once_it_is;
mod switching_to_hex_view_shows_the_bytes;
mod tapping_a_picture_partly_in_view_scrolls_nothing;
mod the_caret_is_shown_to_peers;
mod the_caret_stands_by_a_dash_until_its_space_is_typed;
mod the_copy_button_copies_a_code_block_without_its_fences;
mod the_format_bar_stays_when_the_text_loses_the_keyboard;
mod the_keyboard_reaches_the_format_bar_and_walks_it_with_the_arrows;
mod the_language_menu_shows_the_name_of_a_language_the_editor_does_not_know;
mod the_last_line_scrolls_up_to_the_top_of_the_view;
mod the_markdown_showcase_is_painted;
mod the_palette_and_the_shortcuts_run_the_format_actions;
mod the_text_settings_point_at_the_tab_whose_menu_opened_them;
mod the_text_settings_with_no_tab_showing_open_at_the_top_without_a_beak;
mod the_text_waits_for_its_content_and_typing_before_it_is_dropped;
mod typing_continues_at_the_caret_after_a_peer_edits_around_it;
mod typing_continues_where_a_peer_deleted_the_text_around_the_caret;
mod typing_follows_a_replacement_of_the_carets_byte;
mod typing_inserts_text_into_the_document;
mod typing_on_a_long_line_keeps_no_copies_of_it;
mod typing_says_nothing_new_of_the_editor;
mod up_and_down_step_through_the_rows_of_a_wrapped_paragraph;
mod up_and_down_step_through_the_rows_of_wrapped_code;
mod whitespace_markers_sit_over_real_spaces;

fn editor(text: &str) -> BeuiTest<TextRoot> {
    let block = Uuid::new_v4();
    let mut editor = BeuiTest::editing(block);
    editor.hold(None, TextBlock::of(text));
    editor.run();
    editor
}

fn text(editor: &BeuiTest<TextRoot>) -> String {
    TextBlock::text(&editor.content::<TextContent>(None))
}

/// The state of the text as it is drawn.
fn area(editor: &BeuiTest<TextRoot>) -> TextAreaState {
    let document = editor.document();
    let area = document
        .find_test_id("text.surface")
        .expect("the text is drawn");
    let surface = document
        .api::<beui::styled::TextAreaSurfaceApi>(area)
        .surface();
    document.api::<beui::styled::TextAreaApi>(surface).state()
}

/// Where a caret would be at each byte of the text, from its top.
fn carets(editor: &mut BeuiTest<TextRoot>) -> Vec<Option<beui::Rect>> {
    let state = area(editor);
    let layout = state.layout().get_untracked();
    let end = state.bytes().len();
    beui::native::with_reactive_scope(&mut editor.document_mut(), || {
        (0..=end).map(|byte| layout.caret_rect(byte)).collect()
    })
}

const PEER: u64 = 2;

fn peer_insert(editor: &mut BeuiTest<TextRoot>, at: usize, typed: &str) {
    let edit = TextBlock::insert(
        &editor.content::<TextContent>(None),
        PEER,
        at,
        typed.as_bytes(),
    )
    .expect("the peer has somewhere to type");
    editor.edit::<TextContent>(None, &edit);
}

fn peer_delete(editor: &mut BeuiTest<TextRoot>, range: std::ops::Range<usize>) {
    let edit = TextBlock::delete(&editor.content::<TextContent>(None), range)
        .expect("the peer has something to delete");
    editor.edit::<TextContent>(None, &edit);
}

const BLOCK_ID: Uuid = Uuid::from_u128(0xe2b8_7b59_9c69_4d75_83fd_801b_2727_1388);
const ORGANIZATION_ID: Uuid = Uuid::from_u128(0x7a20_a314_e4aa_4ca7_b7ae_d68c_3249_0d9d);

const LINKED: Uuid = Uuid::from_u128(0x0a);

/// A text that shows `linked` between two lines, and where the line of that starts and ends.
fn linking(linked: BlockInfo) -> (BeuiTest<TextRoot>, std::ops::Range<usize>) {
    let host = Host::default();
    host.set_editable(true);
    host.set_organization_id(ORGANIZATION_ID);
    let name = linked.name().unwrap_or_default();
    let url = block_url("https://example.com/", ORGANIZATION_ID, linked.id);
    host.set_blocks(BlockQuery::References(BLOCK_ID), vec![linked]);
    let mut editor = BeuiTest::<TextRoot>::new(open(&host, BLOCK_ID));
    let line = format!("![{name}]({url})");
    editor.hold(None, TextBlock::of(&format!("above\n{line}\nbelow\n")));
    (editor, 6..6 + line.len())
}

fn linked(block_type: Uuid, name: &str) -> BlockInfo {
    let mut info = BlockInfo::new(LINKED, block_type, BlockParent::Block(BLOCK_ID));
    info.set_name(name);
    info
}

/// A picture as large as `size` that was measured.
fn picture(size: [u32; 2]) -> BlockInfo {
    let pixels = (0..24 * 16)
        .flat_map(|at| {
            [
                90,
                120 + (at % 24) as u8 * 4,
                255 - (at / 24) as u8 * 8,
                255,
            ]
        })
        .collect();
    let mut info = linked(ImageContent::CONTENT_TYPE, "Blue.png");
    info.set_thumbhash(&Thumbhash {
        hash: beui::Image::from_rgba(24, 16, pixels).thumbhash().hash,
        width: size[0],
        height: size[1],
    });
    info
}

/// Where the block the text links to is shown.
fn shown_block(editor: &BeuiTest<TextRoot>) -> Option<ChildPlacement> {
    editor.placed(|content| matches!(content, ChildContent::Block { .. }))
}

fn caret_at(editor: &mut BeuiTest<TextRoot>, index: usize) {
    editor.click("text.surface");
    editor.key(Key::Home, Modifiers::NONE);
    for _ in 0..index {
        editor.key(Key::ArrowRight, Modifiers::NONE);
    }
}

/// Where the text a test opens on has `index`: all of it was typed by one client.
fn position(index: usize) -> Position {
    Position(Pos {
        client: 0,
        offset: index as u64,
    })
}

/// Shows the editor others who look at the text, each by their number, which their colour is by,
/// and where they have the anchor and the focus of their caret.
fn others(editor: &mut BeuiTest<TextRoot>, others: &[(u32, usize, usize)]) {
    let shown = others
        .iter()
        .flat_map(|(client, anchor, focus)| other(*client, position(*anchor), position(*focus)));
    editor.set_peers(None, shown.collect());
}

/// What someone shows who looks at the text with their caret from `anchor` to `focus`.
fn other(client: u32, anchor: Position, focus: Position) -> [PeerPresence; 2] {
    let cursor = TextCursor {
        caret: SharedCaret { anchor, focus },
    };
    let shows = |kind, value| PeerPresence {
        client: client.into(),
        seat: client,
        kind,
        value,
    };
    [
        shows(UserActive::ID, UserActive.encoded()),
        shows(TextCursor::ID, cursor.encoded()),
    ]
}

/// Whether the text shows `words` on the screen.
fn shows(editor: &BeuiTest<TextRoot>, words: &str) -> bool {
    let document = editor.document();
    let root = document.root();
    root.is_some_and(|root| find_text(&document, root, words, Match::Contains).is_some())
}

/// Whether the bar of who is here offers to go to `client`, none where it doesn't show them.
fn can_go_to(editor: &BeuiTest<TextRoot>, client: u32) -> Option<bool> {
    let document = editor.document();
    let button = document.find_test_id(&format!("editor.people.{client}"))?;
    let described = document.accessibility.get(&button)?;
    Some(!described.is_disabled())
}

fn shown_cursor(editor: &mut BeuiTest<TextRoot>) -> Option<Option<TextCursor>> {
    editor
        .take_shown_presence()
        .into_iter()
        .rev()
        .find(|shown| shown.kind == TextCursor::ID)
        .map(|shown| {
            shown
                .value
                .map(|value| TextCursor::decoded(&value).unwrap())
        })
}

/// Presses `key` and returns where the caret then is, as shown to peers.
fn caret_after(editor: &mut BeuiTest<TextRoot>, key: Key) -> u64 {
    editor.key(key, Modifiers::NONE);
    let cursor = shown_cursor(editor)
        .flatten()
        .expect("the editor shows its caret to its peers");
    cursor.caret.focus.0.offset
}

/// Walks the caret from `start` down to the line after the wrapped line that
/// begins at `wrapped`, then back up, checking it crosses the wrapped line a row at
/// a time and comes back to where it began.
fn step_through_wrapped_line(
    editor: &mut BeuiTest<TextRoot>,
    start: usize,
    wrapped: std::ops::Range<usize>,
) {
    editor.presence_visible(true);
    editor.click("text.surface");
    for _ in 0..wrapped.end {
        if caret_after(editor, Key::ArrowUp) == 0 {
            break;
        }
    }
    for _ in 0..start {
        editor.key(Key::ArrowRight, Modifiers::NONE);
    }
    editor.record();
    let mut downs = Vec::new();
    while downs.last().is_none_or(|at| *at < wrapped.end as u64) && downs.len() < 20 {
        downs.push(caret_after(editor, Key::ArrowDown));
        editor.record();
    }
    let inside = downs
        .iter()
        .filter(|at| wrapped.contains(&(**at as usize)))
        .count();
    assert!(
        inside >= 3,
        "Down stops on each row of the wrapped line: {downs:?}"
    );
    assert!(
        downs.windows(2).all(|pair| pair[0] < pair[1]),
        "every Down moves on: {downs:?}"
    );
    let mut ups = Vec::new();
    for _ in 0..downs.len() {
        ups.push(caret_after(editor, Key::ArrowUp));
        editor.record();
    }
    let mut back = downs.clone();
    back.pop();
    back.reverse();
    back.push(start as u64);
    assert_eq!(ups, back, "Up retraces the rows Down took");
}

fn opened(block: Uuid, view: Uuid, text: &str, saved: EditorViewContent) -> BeuiTest<TextRoot> {
    let host = Host::default();
    host.set_editable(true);
    host.set_view_block(Some(view));
    let mut editor = BeuiTest::new(open(&host, block)).with_top_bar();
    editor.hold(None, TextBlock::of(text));
    editor.hold(Some(view), saved);
    editor.run();
    editor
}
fn line_numbers(editor: &mut BeuiTest<TextRoot>, view: Uuid) -> Option<bool> {
    let block = editor.editor().block_id();
    editor
        .kept_view(Some(view))
        .root()
        .view_state::<LineNumbers>(Some(block))
        .and_then(Result::ok)
        .map(|kept| kept.0)
}

const LONG: &str = "a paragraph with a word as long as antidisestablishmentarianism in it, which wraps to a few rows, **bold** and `code`";
const TABLE: &str = "| one | two |\n| --- | :-: |\n| a | much wider than that |\n| b |\n";
/// A text with every kind of line, and of blocks that stand in place of one, each between others.
fn every_kind_of_line() -> (Host, String) {
    let host = Host::default();
    host.set_editable(true);
    host.set_organization_id(ORGANIZATION_ID);
    let ids = [0x0a, 0x0b, 0x0c, 0x0d, 0x0e].map(Uuid::from_u128);
    let [large, small, canvas, chip, gone] = ids;
    let link = |id: Uuid| block_url("https://example.com/", ORGANIZATION_ID, id);
    let shown = |name: &str, id: Uuid| format!("![{name}]({})", link(id));
    let of = |id: Uuid, mut info: BlockInfo| {
        info.id = id;
        info
    };
    let blocks = vec![
        of(large, picture([240, 120])),
        of(small, picture([12, 8])),
        of(canvas, linked(Uuid::from_u128(7), "Canvas")),
        of(chip, linked(Uuid::from_u128(7), "Chip")),
    ];
    host.set_blocks(BlockQuery::References(BLOCK_ID), blocks);
    host.set_blocks(BlockQuery::Block(gone), Vec::new());
    let lines = [
        "# A heading".to_owned(),
        shown("large.png", large),
        LONG.to_owned(),
        "## Another *one*".to_owned(),
        "- item".to_owned(),
        "  - within [a link](https://example.com/of_some_length) it".to_owned(),
        "- [ ] a task".to_owned(),
        "- [x] done".to_owned(),
        shown("small.png", small),
        "1. one".to_owned(),
        "2. two".to_owned(),
        "> quoted".to_owned(),
        "> - in a list".to_owned(),
        "> > twice".to_owned(),
        shown("Canvas", canvas),
        "```rust".to_owned(),
        "fn main() {".to_owned(),
        format!("    // {LONG}"),
        "}".to_owned(),
        "```".to_owned(),
        "".to_owned(),
        TABLE.to_owned(),
        "---".to_owned(),
        shown("Gone", gone),
        shown("large.png", large),
        format!("beside {} here", link(chip)),
        "tabs\there\u{1}  ".to_owned(),
        "- ".to_owned(),
        "-".to_owned(),
        "last".to_owned(),
    ];
    (host, lines.join("\n"))
}
/// Shows it all, on a phone or not.
fn every_line_shown(phone: bool) -> (BeuiTest<TextRoot>, String) {
    let (host, text) = every_kind_of_line();
    let editor = BeuiTest::<TextRoot>::new(open(&host, BLOCK_ID));
    let editor = match phone {
        true => editor.with_size(Vec2::new(411.0, 3000.0)).on_phone(),
        false => editor.with_size(Vec2::new(500.0, 3000.0)),
    };
    let mut editor = editor;
    editor.hold(None, TextBlock::of(&text));
    editor.run();
    (editor, text)
}
/// The lines of a text, without their newlines.
fn lines(text: &str) -> Vec<Range<usize>> {
    let mut start = 0;
    text.split('\n')
        .map(|line| {
            let range = start..start + line.len();
            start = range.end + 1;
            range
        })
        .collect()
}
/// Where everything of the text is, and what stands in it.
#[derive(Debug, PartialEq)]
struct Places {
    carets: Vec<Option<beui::Rect>>,
    blocks: Vec<beui::Rect>,
}
fn places(editor: &mut BeuiTest<TextRoot>) -> Places {
    let blocks = editor.every_child().into_iter().map(|child| child.rect);
    // Down the text, whichever is drawn last.
    let mut blocks: Vec<beui::Rect> = blocks.collect();
    blocks.sort_by(|one, other| one.min.y.total_cmp(&other.min.y));
    Places {
        carets: carets(editor),
        blocks,
    }
}
/// The lines that are elsewhere than they were, and what brought them there.
struct Shifts<'a> {
    text: &'a str,
    rest: Places,
    told: Vec<String>,
}
impl Shifts<'_> {
    fn look(&mut self, editor: &mut BeuiTest<TextRoot>, by: &str) {
        editor.run();
        let now = places(editor);
        if now == self.rest {
            return;
        }
        let moved = |line: &Range<usize>| {
            let own = |places: &Places| places.carets[line.start..=line.end].to_vec();
            own(&now) != own(&self.rest)
        };
        let first = lines(self.text).into_iter().find(moved);
        let line = first.map_or("a block", |line| &self.text[line]);
        self.told.push(format!("{by}: {line:?} moved"));
    }

    fn none(self) {
        assert!(self.told.is_empty(), "{:#?}", self.told);
    }
}
fn shifts<'a>(editor: &mut BeuiTest<TextRoot>, text: &'a str) -> Shifts<'a> {
    let rest = places(editor);
    assert_eq!(rest.carets.len(), text.len() + 1);
    assert_eq!(rest.blocks.len(), 4);
    Shifts {
        text,
        rest,
        told: Vec::new(),
    }
}
/// Puts the caret into every line that shows, and another's, the pointer over it and clicks on it.
fn by_mouse(editor: &mut BeuiTest<TextRoot>, shifts: &mut Shifts) {
    for line in lines(shifts.text) {
        let Some(at) = shifts.rest.carets[line.start] else {
            continue;
        };
        area(editor).select(line.start..line.start);
        shifts.look(editor, &format!("the caret put at {}", line.start));
        others(editor, &[(6, line.start, line.end)]);
        shifts.look(editor, &format!("another's at {line:?}"));
        let on = editor.rect_of("text.surface").min + at.center().to_vec2();
        editor.hover(on);
        shifts.look(editor, &format!("the pointer over {line:?}"));
        editor.click(on);
        shifts.look(editor, &format!("a click on {line:?}"));
        for _ in 0..2 {
            editor.click(on);
        }
        shifts.look(editor, &format!("three clicks on {line:?}"));
        editor.pause(std::time::Duration::from_secs(1));
    }
}

const TALL: Uuid = Uuid::from_u128(0x0a);
const LISTED: Uuid = Uuid::from_u128(0x0b);
const CANVAS: Uuid = Uuid::from_u128(0x0c);
/// What a phone's bars cover of a page, above and below, the format bar's room apart.
const BARS: Sides = Sides::new(0.0, 72.0, 0.0, 24.0);
const KEYBOARD: f32 = 320.0;
/// What a picture leaves of the page above and below it together.
const AROUND: f32 = 48.0;
/// A host with a text of a portrait photo, one in a list and a tall canvas.
fn tall_ones() -> (Host, String) {
    let host = Host::default();
    host.set_editable(true);
    host.set_organization_id(ORGANIZATION_ID);
    let of = |id: Uuid, mut info: BlockInfo| {
        info.id = id;
        info
    };
    let blocks = vec![
        of(TALL, picture([1500, 4000])),
        of(LISTED, picture([1500, 4000])),
        of(CANVAS, linked(Uuid::from_u128(7), "Canvas")),
    ];
    host.set_blocks(BlockQuery::References(BLOCK_ID), blocks);
    let shown = |name: &str, id: Uuid| {
        let url = block_url("https://example.com/", ORGANIZATION_ID, id);
        format!("![{name}]({url})")
    };
    let lines = [
        "A tall photo".to_owned(),
        shown("tall.png", TALL),
        "- and in a list".to_owned(),
        format!("  {}", shown("listed.png", LISTED)),
        String::new(),
        "and a canvas".to_owned(),
        shown("Canvas", CANVAS),
        "below".to_owned(),
    ];
    (host, lines.join("\n"))
}
fn tell_canvas(editor: &mut BeuiTest<TextRoot>) {
    for child in editor.every_child() {
        if matches!(child.content, ChildContent::Block { block_id, .. } if block_id == CANVAS) {
            editor.report_child(child.child, |status| {
                status.state.intrinsic = Some(Vec2::new(900.0, 3000.0));
                status.preview = ChildPreview::Label;
            });
        }
    }
    editor.run();
}
fn editor_in(size: Vec2, covers: Sides) -> BeuiTest<TextRoot> {
    let (host, text) = tall_ones();
    let editor = BeuiTest::<TextRoot>::new(open(&host, BLOCK_ID)).with_size(size);
    let mut editor = match covers == Sides::ZERO {
        true => editor,
        false => editor.on_phone().beneath(covers),
    };
    editor.hold(None, TextBlock::of(&text));
    editor.run();
    editor
}
fn place(editor: &BeuiTest<TextRoot>, widget: usize) -> beui::Rect {
    editor.rect_of(&format!("text.embed.{widget}"))
}
/// Scrolls the text so that as much shows above the first picture as below it.
fn see_first(editor: &mut BeuiTest<TextRoot>) {
    let (page, rect) = (editor.rect_of("text.surface"), place(editor, 0));
    let past = rect.center().y - page.center().y;
    editor.scroll("text.surface", Vec2::new(0.0, past));
}

/// How high what of the text shows clear of the bars is.
fn page(editor: &BeuiTest<TextRoot>) -> f32 {
    editor.rect_of("text.surface").height()
}
