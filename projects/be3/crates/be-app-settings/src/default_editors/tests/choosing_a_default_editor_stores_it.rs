use be_sdk_beui::{BlockTypeDescriptor, Catalog, ChildOperations, EditorDescriptor};
use be_type_settings::EditorSettingsContent;

use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use uuid::Uuid;

use crate::default_editors::DefaultEditorsRoot;

#[test]
fn choosing_a_default_editor_stores_it() {
    let block_type = Uuid::from_u128(1);
    let (built_in, debug) = (Uuid::from_u128(2), Uuid::from_u128(3));
    let mut editor = BeuiTest::<DefaultEditorsRoot>::editing(Uuid::from_u128(4));
    editor.hold(None, EditorSettingsContent::default());
    editor.catalog(Catalog {
        types: vec![BlockTypeDescriptor {
            block_type: block_type.into_bytes(),
            display_name: "Note".to_owned(),
            color: None,
            icon_codepoint: String::new(),
            children: ChildOperations::default(),
            press: be_sdk_beui::Press::Open,
            plain_file: false,
            frozen: true,
        }],
        templates: Vec::new(),
        editors: vec![
            EditorDescriptor {
                editor: built_in.into_bytes(),
                edits: be_sdk_beui::Edits::Type(block_type.into_bytes()),
                name: "Note".to_owned(),
                icon_codepoint: String::new(),
                extensions: Vec::new(),
                exporters: Vec::new(),
            },
            EditorDescriptor {
                editor: debug.into_bytes(),
                edits: be_sdk_beui::Edits::Any,
                name: "Debug view".to_owned(),
                icon_codepoint: String::new(),
                extensions: Vec::new(),
                exporters: Vec::new(),
            },
        ],
    });
    editor.run();
    let picker = format!("default-editors.{block_type}");
    let choose = |editor: &mut BeuiTest<DefaultEditorsRoot>, index: usize| {
        editor.click(&picker);
        editor.key(Key::Home, Modifiers::NONE);
        for _ in 0..index {
            editor.key(Key::ArrowDown, Modifiers::NONE);
        }
        editor.key(Key::Enter, Modifiers::NONE);
    };
    let stored = |editor: &BeuiTest<DefaultEditorsRoot>| {
        editor
            .content::<EditorSettingsContent>(None)
            .root()
            .default_editor(block_type)
    };

    choose(&mut editor, 2);
    assert_eq!(stored(&editor), Some(debug));
    editor.snapshot("choosing_a_default_editor_stores_it");

    choose(&mut editor, 0);
    assert_eq!(stored(&editor), None);
}
