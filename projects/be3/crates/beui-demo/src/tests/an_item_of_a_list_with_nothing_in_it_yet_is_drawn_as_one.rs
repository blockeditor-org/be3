use super::*;
use beui::{Key, Modifiers};
use beui_host::native::testing::Target;

/// As Enter and Tab leave it, before the person types: the item above keeps its size.
#[test]
fn an_item_of_a_list_with_nothing_in_it_yet_is_drawn_as_one() {
    let mut test = alone(vec2(900.0, 700.0), Page::Editor);
    settle(&mut test);
    let line = {
        let document = test.document();
        let editor = document.find_test_id("demo.markdown-editor");
        let mut shown = document
            .texts_within(editor.expect("the editor is shown"))
            .into_iter();
        let line = shown.find(|id| document.text(*id).contains("drag a box"));
        let line = document.node_rect(line.expect("the item is shown"));
        line.expect("it is laid out")
    };
    test.click(Target::point(line.center()));
    for key in [Key::End, Key::Enter, Key::Tab] {
        test.key(key, Modifiers::NONE);
    }
    settle(&mut test);
    test.snapshot("list_item_with_nothing_in_it");
}
