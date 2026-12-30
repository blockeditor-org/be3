use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, ChildContent, NamedBlock, Search, SearchResults};

use super::*;

/// Adding to an editor mostly makes something, so a kind so called comes before what is found.
#[test]
fn a_kind_of_block_typed_in_the_picker_is_made_by_enter() {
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
    let mut fixture = picking(&fixture, filter(), BlockParent::Root);
    fixture.settle();
    fixture.host.set_search(
        Search {
            text: "s".to_owned(),
            within: None,
            types: Vec::new(),
        },
        SearchResults {
            names: vec![NamedBlock {
                block_id: Uuid::new_v4(),
                block_type: SHOWN_TYPE,
                name: "Sonata".to_owned(),
                parent: Some(BlockParent::Root),
                folders: Vec::new(),
            }],
            ..SearchResults::default()
        },
    );
    fixture.test.type_text("s");
    fixture.settle();
    assert!(
        fixture.says("New in Unfiled") && fixture.says("New in Unfiled, named \u{201c}s\u{201d}"),
        "the kinds so called and what is made with the name each say which they are"
    );
    // The kinds are beside each other: once the arrows walk, Right goes across.
    for key in [Key::ArrowDown, Key::ArrowUp, Key::ArrowRight] {
        fixture.test.key(key, Modifiers::NONE);
        fixture.settle();
    }
    fixture
        .test
        .snapshot("the_one_highlight_among_the_kinds_to_make");
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    fixture.settle();

    assert!(
        fixture.test.children().iter().any(|placement| {
            placement.content
                == ChildContent::Creation {
                    editor: TEMPLATE_EDITOR,
                    template: "sketch".to_owned(),
                }
        }),
        "the arrows leave the keyboard in the field, and Enter makes the highlighted kind, which \
         is before a file found, with more still searched for"
    );
}
