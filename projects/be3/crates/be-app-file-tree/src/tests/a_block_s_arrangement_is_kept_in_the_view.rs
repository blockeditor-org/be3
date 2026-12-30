use be_sdk_beui::be_block_content::BlockContent;
use be_type_workspace::FolderContent;

use super::a_block_s_children_show_as_small_or_large_icons::projects;
use super::*;

/// The pages of a tab share its view, which keeps how each of their containers is arranged.
#[test]
fn a_block_s_arrangement_is_kept_in_the_view() {
    let (folder, inside) = projects();
    let plans = inside[0].id;
    let mut fixture = page(folder.clone(), inside.clone());
    let tree_row = fixture.row(plans);
    fixture.show_as("large-icons");
    let tile = fixture.row(plans);
    assert_ne!(tile, tree_row);
    let saved = fixture.test.kept_view(Some(PAGE_VIEW));

    let reopened = page_in(saved.clone(), folder, inside);
    assert_eq!(
        reopened.row(plans),
        tile,
        "the folder shows as large icons again"
    );
    let other = named_block(5, FolderContent::CONTENT_TYPE, MY_FILES, "Travel");
    let packing = named_block(20, PLAIN, other.id, "Packing");
    let other = page_in(saved, other, vec![packing.clone()]);
    assert_eq!(
        other.row(packing.id).width(),
        tree_row.width(),
        "another's page is a tree"
    );
}
