use be_sdk_beui::be_block::{
    TAG_DEFINITIONS, TAGGED, Tag, TagColor, TagContent, Tags, TagsContent, WORKSPACE_TYPE,
};
use be_sdk_beui::be_block_content::be_block_model::BlockRef;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;

use super::*;
use crate::tags::TagsRoot;

#[test]
fn a_workspaces_tags_are_added_named_and_list_the_blocks_they_are_on() {
    let (workspace, tags, urgent, notes) = (
        Uuid::from_u128(0x10),
        Uuid::from_u128(0x11),
        Uuid::from_u128(0x12),
        Uuid::from_u128(0x13),
    );
    let host = Host::default();
    host.set_block_type(TagsContent::CONTENT_TYPE);
    host.set_editable(true);
    host.set_client_id(Uuid::from_u128(0x14));
    let mut editor = BeuiTest::<TagsRoot>::new(open(&host, tags));
    let store = editor.store();
    let mut team = BlockInfo::new(workspace, WORKSPACE_TYPE, BlockParent::Root);
    team.set_name("Team");
    team.metadata.insert(&TAG_DEFINITIONS, &BlockRef(tags));
    team.references = vec![notes];
    store.add_block(team);
    store.add_block(BlockInfo::new(
        tags,
        TagsContent::CONTENT_TYPE,
        BlockParent::Block(workspace),
    ));
    let mut tag = BlockInfo::new(urgent, TagContent::CONTENT_TYPE, BlockParent::Block(tags));
    tag.set_name("Urgent");
    store.add_block(tag);
    let mut tagged = BlockInfo::new(notes, Uuid::from_u128(1), BlockParent::Block(workspace));
    tagged.set_name("Launch notes");
    tagged.metadata.insert(&TAGGED, &vec![BlockRef(urgent)]);
    store.add_block(tagged);
    let mut listed = TagsContent::default();
    listed.apply(&Tags::add(urgent));
    editor.hold(None, listed);
    editor.hold(
        Some(urgent),
        TagContent::new(&Tag {
            name: "Urgent".to_owned(),
            color: TagColor::Red,
        }),
    );
    editor.run();

    editor.click("tags.new-name");
    editor.type_text("Later");
    editor.click("tags.add");

    let held = editor.content::<TagsContent>(None).root().tags();
    assert_eq!(held.len(), 2, "adding a tag lists it beside the other");
    let added = held
        .into_iter()
        .find(|tag| *tag != urgent)
        .expect("the new tag is a block of its own");
    let store = editor.store();
    assert_eq!(
        store.block(added).and_then(|info| info.parent),
        Some(BlockParent::Block(tags)),
        "a tag lives under the tags it is one of"
    );
    editor.snapshot("a_workspaces_tags_are_added_named_and_list_the_blocks_they_are_on");
    editor.snapshot_looks("a_workspaces_tags");
    assert!(
        editor.shown(&format!("tags.block.{notes}")),
        "a tag lists the blocks it is on"
    );
}
