use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::Key;
use be_type_workspace::FolderContent;

use super::*;

/// A folder, and the few blocks it holds.
pub(super) fn projects() -> (BlockInfo, Vec<BlockInfo>) {
    let folder = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    let inside = ["Plans", "Budget", "Photos", "Notes", "Roadmap"]
        .into_iter()
        .enumerate()
        .map(|(at, name)| named_block(10 + at as u128, PLAIN, folder.id, name))
        .collect();
    (folder, inside)
}

#[test]
fn a_block_s_children_show_as_small_or_large_icons() {
    let (folder, inside) = projects();
    let [plans, budget, photos] = [0, 1, 2].map(|at: usize| inside[at].id);
    let mut fixture = page(folder, inside);
    let tree_row = fixture.row(plans);

    fixture.show_as("small-icons");
    let (first, second) = (fixture.row(plans), fixture.row(budget));
    assert!(
        first.top() == second.top() && first.right() < second.left(),
        "small icons lay the children out side by side, {first:?} then {second:?}"
    );
    assert_ne!(first, tree_row);
    fixture.test.snapshot("a_folder_s_children_as_small_icons");

    fixture.show_as("large-icons");
    let large = fixture.row(plans);
    assert!(
        large.width() > first.width() && large.height() > first.height(),
        "large icons are bigger cards than small ones"
    );
    fixture.test.snapshot("a_folder_s_children_as_large_icons");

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

    fixture.show_as("compact-tree");
    assert_eq!(
        fixture.row(plans),
        tree_row,
        "the tree comes back as it was"
    );
}
