use be_sdk_beui::FrameChrome;
use be_sdk_beui::be_block_content::EditorViewContent;
use be_sdk_beui::beui::{Rect, Vec2};
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use uuid::Uuid;

use crate::root::PanZoomRoot;

mod a_pan_is_shown_in_the_frame_it_is_made_in_and_asks_the_host_nothing;
mod a_view_that_was_moved_is_where_it_was_once_opened_again;
mod clicking_a_card_selects_it;
mod closing_the_cards_tab_hides_the_sidebar_until_the_bar_brings_it_back;
mod focusing_a_card_shows_it_in_the_middle;
mod nothing_beside_the_zoom_moves_as_it_changes;
mod on_a_phone_the_cards_are_gathered_beside_the_fitted_canvas;
mod the_editor_opens_with_its_cards_fitted_into_the_view;
mod the_frame_zooms_an_editor_with_no_zoom_code_of_its_own_from_the_palette;
mod the_sidebar_goes_away_when_the_host_takes_the_chrome;
mod zooming_stops_the_view_following_its_fit_until_fit_is_pressed;

fn editor() -> BeuiTest<PanZoomRoot> {
    let host = Host::default();
    host.set_editable(true);
    let mut test = BeuiTest::new(open(&host, Uuid::new_v4()));
    test.run();
    test
}

fn shown(test: &mut BeuiTest<PanZoomRoot>, test_id: &str) -> String {
    let node = test
        .document()
        .find_test_id(test_id)
        .unwrap_or_else(|| panic!("no node with test id {test_id:?}"));
    test.document()
        .node_detail(node)
        .expect("the node has no text")
}

/// What of the stage is clear of the bar over it.
fn clear(test: &BeuiTest<PanZoomRoot>) -> Rect {
    let mut clear = test.rect_of("pan_zoom.stage");
    clear.min.y = test.rect_of("editor.zoom_bar").bottom();
    clear
}
