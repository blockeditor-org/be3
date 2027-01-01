use be_sdk_beui::beui::PointerButton;

use super::*;

#[test]
fn a_deleted_block_says_so_and_its_name_from_the_toolbar_and_the_menu() {
    let mut deleted = picture([360, 240]);
    deleted.deleted = true;
    let (editor, _) = linking(deleted);
    let mut editor = editor.with_size(Vec2::new(360.0, 760.0)).on_phone();
    editor.run();
    let says = |editor: &BeuiTest<TextRoot>| {
        let document = editor.document();
        let root = document.root().expect("the text shows");
        ["Blue.png", "In Recently Deleted"]
            .map(|words| find_text(&document, root, words, Match::Exact).is_some())
    };
    assert_eq!(says(&editor), [false; 2]);
    editor.tap("text.embed.0");
    editor.run();
    assert_eq!(says(&editor), [true; 2]);
    editor.snapshot("a_deleted_block_tapped_in_a_text");

    let mut deleted = picture([360, 240]);
    deleted.deleted = true;
    let (mut editor, line) = linking(deleted);
    editor.run();
    editor.click_with("text.embed.0", PointerButton::Secondary);
    editor.run();
    assert_eq!(area(&editor).selection_ranges(), [line]);
    assert_eq!(says(&editor), [true; 2]);
    editor.snapshot("the_menu_of_a_deleted_block_in_a_text");
}
