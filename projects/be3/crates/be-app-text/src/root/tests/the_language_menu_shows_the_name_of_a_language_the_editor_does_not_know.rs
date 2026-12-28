use be_sdk_test::prelude::*;
use be_type_text::TextLanguage;

use super::{TextBlock, editor};

#[test]
fn the_language_menu_shows_the_name_of_a_language_the_editor_does_not_know() {
    let mut editor = editor("x = 1").with_top_bar(false).in_tab(None);
    editor.hold(
        None,
        TextBlock::new("x = 1")
            .with_language(TextLanguage::of("py"))
            .content(),
    );
    editor.run();
    editor.pick_menu("text.settings");
    editor.run();
    editor.snapshot("the_language_menu_shows_the_name_of_a_language_the_editor_does_not_know");
}
