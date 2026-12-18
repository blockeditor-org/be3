use be_sdk_beui::be_block_content::EditorView;

use super::a_block_s_children_show_as_small_or_large_icons::zoomed_into_a_folder;
use super::*;

#[test]
fn a_block_s_arrangement_is_kept_in_the_view() {
    let mut fixture = viewed(EditorView::document(None));
    let (_, inside) = zoomed_into_a_folder(&mut fixture);
    let tree_row = fixture.row(inside[0]);
    fixture.test.click("file-tree.view");
    fixture.settle();
    fixture.click_item("Large icons");
    let tile = fixture.row(inside[0]);
    assert_ne!(tile, tree_row);
    let saved = fixture.test.content::<EditorViewContent>(None);

    let mut reopened = viewed(saved);
    zoomed_into_a_folder(&mut reopened);
    assert_eq!(
        reopened.row(inside[0]),
        tile,
        "the folder shows as large icons again"
    );
    reopened.test.click("file-tree.back");
    reopened.settle();
    assert!(
        reopened
            .test
            .shown("file-tree.00000000-0000-0000-0000-000000000004.chevron"),
        "above it, the files are a tree"
    );
}
