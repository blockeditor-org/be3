use be_sdk_beui::{BlockInfo, BlockParent, BlockQuery};

use super::*;

/// My files holding the folder named `name`, with one child.
fn folder(folder: Uuid, child: Uuid, name: &str) -> Vec<BlockInfo> {
    let mut listed = BlockInfo::new(folder, Uuid::nil(), BlockParent::Block(MY_FILES));
    listed.set_name(name);
    listed.references = vec![child];
    vec![listed]
}

#[test]
fn renaming_a_folder_renames_it_where_its_childrens_inspection_names_it() {
    let mut fixture = editor();
    let (id, child) = (Uuid::from_u128(10), Uuid::from_u128(11));
    my_files(&mut fixture, folder(id, child, "Plans"));
    fixture.settle();
    fixture.test.click(format!("file-tree.{id}.chevron"));
    fixture.settle();
    let mut inside = BlockInfo::new(child, Uuid::nil(), BlockParent::Block(id));
    inside.set_name("Draft");
    fixture
        .host
        .set_blocks(BlockQuery::References(id), vec![inside]);
    fixture.settle();
    fixture.choose_more(child, "Inspect");
    assert_eq!(
        fixture.test.label("file-tree.inspect.parent"),
        format!("Plans ({id})")
    );
    fixture.test.click("file-tree.inspect.close");
    fixture.settle();

    // A rename alone runs no build: the folder's row and its child's inspection are set, which
    // inspecting it again shows.
    fixture
        .host
        .set_blocks(BlockQuery::References(MY_FILES), folder(id, child, "Ideas"));
    fixture.settle();
    fixture.choose_more(child, "Inspect");
    assert_eq!(
        fixture.test.label("file-tree.inspect.parent"),
        format!("Ideas ({id})"),
        "the child's inspection names its parent as it is now called"
    );
}
