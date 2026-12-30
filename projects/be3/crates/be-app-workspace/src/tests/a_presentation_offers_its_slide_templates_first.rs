use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, CreationProgress, PickedBlock};

use super::*;

/// The kinds a presentation is offered: a slide is a canvas, whose type an update loses, as every
/// other kind here.
pub(super) fn slides() -> be_sdk_beui::Catalog {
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
            file: None,
        });
    }
    slides
}

#[test]
fn a_presentation_offers_its_slide_templates_first() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(slides());
    let mut asked = filter();
    asked.name = "Slide".to_owned();
    asked.templates = true;
    let deck = Uuid::new_v4();
    let mut fixture = picking(&fixture, asked, BlockParent::Block(deck));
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

    assert!(
        !fixture.test.shown("picker.lost"),
        "with nothing to set them apart from, they keep their places"
    );
    let title = fixture
        .test
        .label(&format!("picker.new.{TEMPLATE_EDITOR}/title"));
    assert!(title.ends_with("Title page Lost when the app updates"));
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
