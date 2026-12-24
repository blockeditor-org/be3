use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockLocation, ChildContent};

use super::*;

#[test]
fn arrows_from_the_type_search_choose_a_block_type() {
    let (mut fixture, _) = editor();
    let mut types = catalog();
    let note = types.templates[0].clone();
    types.templates.extend(
        ["Sheet", "Sketch"].map(|name| be_sdk_beui::TemplateDescriptor {
            template: name.to_lowercase(),
            name: name.to_owned(),
            category: be_sdk_beui::TemplateCategory::Regular,
            ..note.clone()
        }),
    );
    fixture.test.catalog(types);
    let mut fixture = picking(&fixture, filter(), BlockLocation::Root);
    fixture.test.click("picker.more");
    fixture.settle();
    assert!(fixture.says("All blocks"));

    fixture.test.type_text("s");
    fixture.settle();
    assert!(
        !fixture.says("All blocks"),
        "what is typed orders the types by how well they answer it, under no headings"
    );
    fixture.test.key(Key::ArrowDown, Modifiers::NONE);
    fixture.settle();
    fixture.test.type_text("k");
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    fixture.settle();

    assert!(
        fixture.test.children().iter().any(|placement| {
            placement.content
                == ChildContent::Creation {
                    editor: TEMPLATE_EDITOR.into_bytes(),
                    template: "sketch".to_owned(),
                }
        }),
        "the arrows leave the keyboard in the field, and Enter makes the highlighted type"
    );
}
