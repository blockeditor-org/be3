use be_sdk_beui::beui::{Key, Modifiers};
use be_sdk_beui::{
    BlockParent, ChildContent, Search, SearchResults, TemplateCategory, TemplateDescriptor,
};

use super::*;

/// The games have a group of their own under "More kinds", and typing finds each by its name and
/// all of them by the group's.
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

    let typed = |fixture: &mut Fixture<_>, text: &str| {
        let search = Search {
            text: text.to_owned(),
            within: None,
            types: Vec::new(),
        };
        fixture.test.type_text(text);
        fixture.settle();
        fixture.host.set_search(search, SearchResults::default());
        fixture.settle();
    };
    typed(&mut fixture, "game");
    assert!(fixture.says("Chess") && fixture.says("Connect Four"));
    assert!(!fixture.says("Sheet"), "that is no game");
    for _ in "game".chars() {
        fixture.test.key(Key::Backspace, Modifiers::NONE);
    }
    typed(&mut fixture, "chess");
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
