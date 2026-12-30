use be_sdk_beui::Editor;
use be_sdk_beui::FrameChrome;
use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::Key;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_presentation::PresentationContent;
use uuid::Uuid;

use crate::root::PresentationRoot;

mod a_card_shows_only_the_stage;
mod a_carried_slide_parts_the_filmstrip_and_settles_where_it_is_dropped;
mod a_finger_drags_a_slide_across_the_filmstrip_and_scrolls_along_it;
mod a_new_deck_says_it_has_no_slides_yet;
mod a_slide_dragged_along_a_wide_filmstrip_passes_the_slide_beside_it;
mod a_slide_template_makes_a_canvas_with_its_placeholders;
mod a_slide_with_no_picture_of_its_own_shows_its_name_in_the_filmstrip;
mod adding_notes_makes_a_text_block_and_gives_it_the_keyboard;
mod changing_slides_never_says_that_a_slide_is_missing;
mod detaching_a_slide_takes_it_off_the_deck;
mod dragging_a_slide_onto_another_reorders_the_deck;
mod duplicating_a_slide_puts_a_copy_of_its_block_after_it;
mod editing_gives_the_slide_the_whole_stage;
mod on_a_phone_the_filmstrip_is_gathered_beside_the_slide;
mod on_a_phone_the_notes_are_gathered_below_the_slide;
mod presenting_hides_the_filmstrip_and_the_toolbar;
mod presenting_hides_the_notes;
mod the_filmstrip_keeps_its_focus_outline_off_the_tiles;
mod the_filmstrip_places_a_child_editor_for_every_slide;
mod the_filmstrip_pops_out_into_a_window_once_its_area_is_unlocked;
mod the_stage_shows_the_slide_the_filmstrip_selected;
mod the_text_type_is_the_one_be_type_text_defines;

type Harness = BeuiTest<PresentationRoot>;

fn editor(count: usize) -> (Harness, Editor) {
    let block = Uuid::new_v4();
    let mut content = PresentationContent::default();
    for index in 0..count {
        let edit = content
            .root()
            .insert(ObjectId::new(), index, Uuid::new_v4());
        content.apply(&edit);
    }
    let host = Host::default();
    host.set_editable(true);
    let owner = open(&host, block);
    let editor = *owner;
    let mut test = BeuiTest::new(owner);
    test.hold(None, content);
    (test, editor)
}

fn detail(test: &Harness, test_id: &str) -> String {
    let node = test
        .document()
        .find_test_id(test_id)
        .unwrap_or_else(|| panic!("no node with test id {test_id:?}"));
    let detail = test
        .document()
        .node_detail(node)
        .expect("the node has no text");
    detail.trim_matches('"').to_owned()
}

fn slide_ids(test: &Harness) -> Vec<Uuid> {
    test.content::<PresentationContent>(None)
        .root()
        .slides
        .iter()
        .map(|slide| slide.id.as_uuid())
        .collect()
}
