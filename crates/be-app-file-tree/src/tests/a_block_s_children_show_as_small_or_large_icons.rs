use be_sdk_beui::beui::Key;

use super::*;

/// My files holding a folder that holds a few blocks, zoomed into the folder.
pub(super) fn zoomed_into_a_folder(fixture: &mut Fixture) -> (Uuid, Vec<Uuid>) {
    containers_hold_blocks(fixture);
    let folder = Uuid::from_u128(4);
    let inside: Vec<_> = ["Plans", "Budget", "Photos", "Notes", "Roadmap"]
        .into_iter()
        .enumerate()
        .map(|(at, name)| named_block(10 + at as u128, PLAIN, folder, name))
        .collect();
    let listed = folder_of(fixture, 4, "Projects", inside.clone());
    my_files(fixture, vec![listed]);
    fixture.settle();
    // A view that kept the folder zoomed into reopens there.
    if !fixture.test.shown("file-tree.here") {
        fixture.test.click(format!("file-tree.{folder}.row"));
    }
    fixture
        .host
        .set_blocks(be_sdk_beui::BlockQuery::References(folder), inside.clone());
    fixture.settle();
    assert_eq!(fixture.test.label("file-tree.here"), "Projects");
    (folder, inside.iter().map(|block| block.id).collect())
}

fn show(fixture: &mut Fixture, label: &str) {
    fixture.test.click("file-tree.view");
    fixture.settle();
    fixture.click_item(label);
}

#[test]
fn a_block_s_children_show_as_small_or_large_icons() {
    let mut fixture = editor();
    let (_, inside) = zoomed_into_a_folder(&mut fixture);
    let [plans, budget, photos, ..] = inside[..] else {
        unreachable!()
    };
    let tree_row = fixture.row(plans);

    show(&mut fixture, "Small icons");
    let (first, second) = (fixture.row(plans), fixture.row(budget));
    assert!(
        first.top() == second.top() && first.right() < second.left(),
        "small icons lay the children out side by side, {first:?} then {second:?}"
    );
    assert_ne!(first, tree_row);
    fixture
        .test
        .snapshot("a_folder_s_children_as_small_icons");

    show(&mut fixture, "Large icons");
    let large = fixture.row(plans);
    assert!(
        large.width() > first.width() && large.height() > first.height(),
        "large icons are bigger cards than small ones"
    );
    fixture
        .test
        .snapshot("a_folder_s_children_as_large_icons");

    fixture.test.take_opens();
    fixture.test.click(format!("file-tree.{plans}.row"));
    fixture.settle();
    assert_eq!(fixture.opened(), vec![plans], "a tile opens its block");
    fixture.test.key(Key::ArrowRight, Modifiers::NONE);
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert_eq!(
        fixture.opened(),
        vec![budget],
        "the arrows move along the tiles and Enter opens the one reached"
    );
    fixture.test.key(Key::ArrowRight, Modifiers::NONE);
    fixture.settle();
    fixture.test.key(Key::Enter, Modifiers::NONE);
    fixture.settle();
    assert_eq!(fixture.opened(), vec![photos]);

    show(&mut fixture, "Tree");
    assert_eq!(
        fixture.row(plans),
        tree_row,
        "the tree comes back as it was"
    );
}
