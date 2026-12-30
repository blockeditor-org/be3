use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{
    BlockParent, ChildContent, Search, SearchResults, TemplateCategory, TemplateDescriptor,
};

use super::*;

/// The games have a group of their own under "More kinds", and typing finds each by its name.
#[test]
fn every_game_is_a_kind_of_its_own_beneath_the_others() {
    let mut types = catalog();
    let note = types.templates[0].clone();
    let kind = |template: &str, name: &str, category| TemplateDescriptor {
        template: template.to_owned(),
        name: name.to_owned(),
        category,
        ..note.clone()
    };
    types.templates.extend([
        kind("chess", "Chess", TemplateCategory::Game),
        kind("connect_four", "Connect Four", TemplateCategory::Game),
        kind("sheet", "Sheet", TemplateCategory::Regular),
    ]);
    let (mut fixture, _) = editor();
    fixture.test.catalog(types);
    let mut fixture = picking(&fixture, filter(), BlockParent::Root);
    fixture.settle();
    assert!(!fixture.says("Games") && !fixture.says("Chess"));

    fixture.click_text("More kinds");
    fixture.settle();
    assert!(fixture.says("Games") && fixture.says("Chess") && fixture.says("Connect Four"));
    fixture.test.snapshot("the_games_beneath_the_other_kinds");

    let text = "chess".to_owned();
    let search = Search {
        text: text.clone(),
        within: None,
        types: Vec::new(),
    };
    fixture.host.set_search(search, SearchResults::default());
    fixture.test.type_text(&text);
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    fixture.settle();
    assert!(fixture.test.children().iter().any(|placement| {
        placement.content
            == ChildContent::Creation {
                editor: TEMPLATE_EDITOR,
                template: "chess".to_owned(),
            }
    }));
}
