use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::icons::ICON_PRESENTATION;

#[test]
fn a_new_deck_says_it_has_no_slides_yet() {
    let (mut test, _editor) = editor(0);
    test.of_kind(
        PresentationContent::CONTENT_TYPE,
        ICON_PRESENTATION,
        [211, 126, 59],
    );
    test.settle();
    test.snapshot("a_new_deck_says_it_has_no_slides_yet");
    test.snapshot_light_and_on_e_paper("a_new_deck_says_it_has_no_slides_yet");
}
