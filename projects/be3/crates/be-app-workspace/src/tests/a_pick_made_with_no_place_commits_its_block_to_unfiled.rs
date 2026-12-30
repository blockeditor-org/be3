use be_sdk_beui::BlockParent;

use super::*;

#[test]
fn a_pick_made_with_no_place_commits_its_block_to_unfiled() {
    let (mut fixture, _) = editor();
    fixture.test.catalog(catalog());
    let mut fixture = picking(&fixture, filter(), BlockParent::Unfiled);
    fixture.settle();
    fixture
        .test
        .click(format!("picker.new.{TEMPLATE_EDITOR}/main"));
    fixture.settle();
    fixture.settle();

    assert_eq!(
        fixture
            .test
            .take_child_commits()
            .into_iter()
            .map(|(_, parent, name)| (parent, name))
            .collect::<Vec<_>>(),
        vec![(BlockParent::Unfiled, None)],
        "asked by an editor with no block of its own and no place, the new block goes to Unfiled"
    );
}
