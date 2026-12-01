use be_sdk_beui::be_block_content::BlockContent;
use be_type_workspace::FolderContent;

use super::*;

/// The tool bar's View menu stays while the files zoom from one block into another (a folder's
/// tile, a crumb), and acts on the block zoomed into now.
#[test]
fn the_view_menu_follows_the_block_zoomed_into() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let (outer, inner) = (Uuid::from_u128(4), Uuid::from_u128(5));
    let draft = named_block(6, PLAIN, inner, "Draft");
    let mut held = named_block(5, FolderContent::CONTENT_TYPE, outer, "Inner");
    held.references = vec![draft.id];
    let listed = folder_of(&mut fixture, 4, "Outer", vec![held.clone()]);
    my_files(&mut fixture, vec![listed]);
    fixture.settle();
    fixture.test.click(format!("file-tree.{outer}.row"));
    fixture.host.set_blocks(
        be_sdk_beui::BlockQuery::References(outer),
        vec![held.clone()],
    );
    fixture.settle();
    fixture.test.click("file-tree.view");
    fixture.settle();
    fixture.click_item("Large icons");
    let large = fixture.row(inner);

    fixture.test.click(format!("file-tree.{inner}.row"));
    fixture.host.set_blocks(
        be_sdk_beui::BlockQuery::References(inner),
        vec![draft.clone()],
    );
    fixture.settle();
    assert_eq!(fixture.test.label("file-tree.here"), "Inner");
    let tree_row = fixture.row(draft.id);
    fixture.test.click("file-tree.view");
    fixture.settle();
    fixture.click_item("Small icons");
    let small = fixture.row(draft.id);
    assert_ne!(
        small, tree_row,
        "the block zoomed into now shows as small icons"
    );
    assert!(small.width() < large.width());

    fixture.test.click("file-tree.back");
    fixture.settle();
    assert_eq!(
        fixture.row(inner),
        large,
        "and the block above it keeps its own large icons"
    );
}
