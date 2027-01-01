use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockInfo, BlockParent, CreationProgress, PickedBlock};

use super::*;

/// The kinds a presentation is offered: a slide is a canvas, whose type an update loses, as every
/// other kind here.
fn slides() -> be_sdk_beui::Catalog {
    let mut slides = early_catalog();
    for (template, name, icon) in [
        ("title", "Title page", "\u{e384}"),
        ("regular", "Regular page", "\u{e185}"),
        ("blank", "Blank page", "\u{e167}"),
    ] {
        slides.templates.push(be_sdk_beui::TemplateDescriptor {
            editor: TEMPLATE_EDITOR,
            template: template.to_owned(),
            block_type: TEMPLATE_TYPE,
            name: name.to_owned(),
            icon_codepoint: icon.to_owned(),
            category: be_sdk_beui::TemplateCategory::Template,
            common: None,
            file: None,
        });
    }
    slides.editors.push(be_sdk_beui::EditorDescriptor {
        editor: TEMPLATE_EDITOR,
        edits: be_sdk_beui::Edits::Type(DECK_TYPE),
        name: "Slides".to_owned(),
        icon_codepoint: String::new(),
        extensions: Vec::new(),
        exporters: Vec::new(),
    });
    slides
}

const DECK_TYPE: Uuid = Uuid::from_u128(0xdec);

#[test]
fn a_presentation_offers_its_slide_templates_first() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(slides());
    let deck = Uuid::new_v4();
    let place = BlockParent::Block(deck);
    let store = fixture.test.store();
    store.add_block(BlockInfo::new(deck, DECK_TYPE, BlockParent::Unfiled));
    let mut fixture = picking(&fixture, filter(), place);
    fixture.settle();

    assert!(
        fixture
            .test
            .shown(&format!("picker.new.{TEMPLATE_EDITOR}/title")),
        "its templates come first"
    );
    assert!(
        !fixture
            .test
            .shown(&format!("picker.new.{TEMPLATE_EDITOR}/main")),
        "the common kinds wait behind More kinds"
    );
    fixture
        .test
        .snapshot("a_presentation_offers_its_slide_templates_first");

    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    fixture.settle();
    let created = Uuid::new_v4();
    report_creation(&mut fixture, CreationProgress::Created(created));
    assert_eq!(
        fixture.test.take_picked(),
        vec![Ok(Some(PickedBlock {
            block_id: created,
            block_type: TEMPLATE_TYPE,
            linked: false,
            name: None,
            placed: None,
            at: None,
        }))]
    );
}
