use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{BlockParent, CreationProgress};

use super::a_presentation_offers_its_slide_templates_first::slides;
use super::*;

/// A template the workspace keeps is of a type no update loses, and so is a kind behind "More kinds":
/// neither has the slides set apart, and Enter makes a title page.
#[test]
fn slide_templates_an_update_loses_keep_their_places_beside_kinds_that_are_kept() {
    let (mut fixture, _) = editor();
    let mut kinds = slides();
    kinds.templates.push(be_sdk_beui::TemplateDescriptor {
        editor: TEMPLATE_EDITOR,
        template: "text".to_owned(),
        block_type: SHOWN_TYPE,
        name: "Text".to_owned(),
        icon_codepoint: "\u{e0cc}".to_owned(),
        category: be_sdk_beui::TemplateCategory::Important,
        file: None,
    });
    let template = keep_a_template(&mut fixture);
    fixture.test.catalog(kinds);
    let mut asked = filter();
    asked.templates = true;
    let mut expanded = picking(&fixture, asked.clone(), BlockParent::Unfiled);
    let mut fixture = picking(&fixture, asked, BlockParent::Unfiled);
    fixture.settle();
    assert!(fixture.test.shown(&format!("picker.new.{template}")));
    assert!(!fixture.test.shown("picker.lost"));
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    fixture.settle();
    let making: Vec<_> = fixture
        .test
        .children()
        .iter()
        .filter_map(|placement| match &placement.content {
            be_sdk_beui::ChildContent::Creation { template, .. } => Some(template.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(making, ["title"]);
    report_creation(&mut fixture, CreationProgress::Created(Uuid::new_v4()));
    assert_eq!(fixture.test.take_picked().len(), 1);

    expanded.test.click("picker.new.every");
    expanded.settle();
    assert!(!expanded.test.shown("picker.lost"));
    expanded
        .test
        .snapshot("more_kinds_beside_slides_an_update_loses");
}
