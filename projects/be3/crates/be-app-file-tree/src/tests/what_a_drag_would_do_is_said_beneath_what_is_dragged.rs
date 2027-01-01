use be_sdk_beui::Failure;

use super::*;

/// How many blocks there are, the folder they would go to, and who gains access by it.
#[test]
fn what_a_drag_would_do_is_said_beneath_what_is_dragged() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let recipes = folder_of(&mut fixture, 4, "Recipes", Vec::new());
    let shared = folder_of(&mut fixture, 5, "Shared", Vec::new());
    let first = named_block(6, PLAIN, MY_FILES, "First");
    let second = named_block(7, PLAIN, MY_FILES, "Second");
    let rows = vec![
        recipes.clone(),
        shared.clone(),
        first.clone(),
        second.clone(),
    ];
    my_files(&mut fixture, rows);
    fixture.settle();
    click_with(&mut fixture, first.id, Modifiers::NONE);
    click_with(&mut fixture, second.id, Modifiers::CTRL);

    let from = fixture.row(first.id).center();
    fixture.test.down(from, PointerButton::Primary);
    fixture.test.hover(from + Vec2::new(0.0, 4.0));
    fixture.test.hover(from + Vec2::new(0.0, 10.0));
    fixture.settle();
    assert_eq!(fixture.test.label("file-tree.carried"), "2 blocks");
    let over = |fixture: &mut Fixture, folder: Uuid| {
        let middle = fixture.row(folder).center();
        fixture.test.hover(middle);
        fixture.settle();
        fixture.test.label("file-tree.goes")
    };
    assert_eq!(over(&mut fixture, recipes.id), "Move to Recipes");
    fixture.test.set_gaining(Ok(4));
    let goes = over(&mut fixture, shared.id);
    assert_eq!(goes, "Move and share with 4 people");
    fixture.test.settle();
    fixture
        .test
        .snapshot("what_a_drag_would_do_is_said_beneath_what_is_dragged");
    fixture.test.set_gaining(Err(Failure::Unavailable));
    assert_eq!(over(&mut fixture, recipes.id), "Move to Recipes");
    assert!(fixture.says("Can\u{2019}t tell who gains access right now."));
}
