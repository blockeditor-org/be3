use be_sdk_beui::BlockQuery;
use be_sdk_beui::be_block_content::BlockContent;
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn a_folder_carried_in_is_not_taken_by_the_page_of_one_inside_it() {
    let outer = named_block(3, FolderContent::CONTENT_TYPE, MY_FILES, "Work");
    let middle = named_block(4, FolderContent::CONTENT_TYPE, outer.id, "Projects");
    let folder = named_block(2, FolderContent::CONTENT_TYPE, middle.id, "House");
    let first = named_block(5, PLAIN, folder.id, "First");
    let takes = |carried: Uuid| {
        let mut fixture = page(folder.clone(), vec![first.clone()]);
        for above in [&outer, &middle] {
            let block = BlockQuery::Block(above.id);
            fixture.host.set_blocks(block, vec![above.clone()]);
        }
        fixture.settle();
        let beneath = fixture.row(first.id).center() + Vec2::new(0.0, 140.0);
        fixture.arrive(carried, beneath)
    };
    assert!(!takes(outer.id));
    assert!(!takes(middle.id));
    assert!(takes(Uuid::from_u128(9)));
}
