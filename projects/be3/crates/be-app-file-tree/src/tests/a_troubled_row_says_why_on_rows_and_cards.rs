use be_sdk_beui::be_block::{TAG_DEFINITIONS, TAGGED, Tags, TagsContent};
use be_sdk_beui::be_block_content::be_block_model::BlockRef;
use be_sdk_beui::be_block_content::metadata::Artifact;
use be_sdk_beui::be_block_content::{ARTIFACT, BlockContent};
use be_sdk_beui::{BlockCommand, Unreadable};

use super::a_row_says_at_most_two_things_of_its_block::marks;
use super::*;

const TEXT: Uuid = Uuid::from_u128(0x73);

/// What keeps a block from being read or opened is said below its name, on every size of row and card,
/// and what else there is to say of one is its marks, which a small card has no room for: a deleted link's target can be brought back.
#[test]
fn a_troubled_row_says_why_on_rows_and_cards() {
    let (tags, urgent, later) = (
        Uuid::from_u128(30),
        Uuid::from_u128(31),
        Uuid::from_u128(32),
    );
    let mut folder = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "House move");
    let flat = named_block(15, FolderContent::CONTENT_TYPE, MY_FILES, "Old flat");
    let inside = |id, name| named_block(id, TEXT, folder.id, name);
    let unread = |id, name, unreadable| {
        let mut block = inside(id, name);
        block.unreadable = Some(unreadable);
        block
    };
    let mut locked = inside(14, "Keys");
    locked.locked = true;
    let mut deleted = named_block(16, TEXT, flat.id, "Draft");
    deleted.deleted = true;
    let linked = named_block(17, TEXT, flat.id, "Meter readings");
    let mut tagged = inside(18, "Movers");
    tagged
        .metadata
        .insert(&TAGGED, &vec![BlockRef(urgent), BlockRef(later)]);
    let mut made = inside(19, "Plan as a picture");
    let artifact = Artifact {
        source: BlockRef(linked.id),
        source_type: TEXT,
        exporter: "png".to_owned(),
        settings: Vec::new(),
        rest: Default::default(),
    };
    made.metadata.insert(&ARTIFACT, &artifact);
    let listed = vec![
        unread(10, "Packing list", Unreadable::Damaged),
        unread(11, "Floor plan", Unreadable::Gone),
        unread(12, "Costs", Unreadable::PartDamaged),
        unread(13, "Dates", Unreadable::PartNewer),
        locked,
        deleted.clone(),
        linked.clone(),
        tagged.clone(),
        made.clone(),
    ];
    folder.references = listed.iter().map(|block| block.id).collect();
    let mut above = files_workspace(&Host::default(), std::slice::from_ref(&folder));
    above.metadata.insert(&TAG_DEFINITIONS, &BlockRef(tags));
    let tag = |id: Uuid, name| {
        let kind = be_sdk_beui::be_block::TagContent::CONTENT_TYPE;
        named_block(id.as_u128(), kind, tags, name)
    };
    let definitions = named_block(tags.as_u128(), TagsContent::CONTENT_TYPE, MY_FILES, "Tags");
    let mut fixture = page_shaped(folder.clone(), listed, |test| {
        let named = [tag(urgent, "Urgent"), tag(later, "Later")];
        for block in named.into_iter().chain([above, folder, definitions]) {
            test.store().add_block(block);
        }
        test
    });
    let home = BlockQuery::Block(flat.id);
    fixture.host.set_blocks(home, vec![flat]);
    fixture
        .test
        .catalog(a_folders_page_shows_what_it_holds_by_its_picture_or_its_icon::kinds());
    let mut defined = TagsContent::default();
    defined.apply(&Tags::add(urgent));
    defined.apply(&Tags::add(later));
    fixture.test.hold(Some(tags), defined);
    fixture
        .test
        .hold(Some(PAGE_VIEW), EditorViewContent::default());
    fixture.settle();

    for size in ["comfortable", "large", "small"] {
        fixture.show_as(size);
        for why in [
            "Damaged, can't be read",
            "Part of it is damaged",
            "From a newer version",
            "Waiting for its key",
            "Link to a deleted block",
            "Link, lives in Old flat",
        ] {
            assert!(fixture.says(why), "{why}, {size}");
        }
        let marked = [
            (&deleted, "restore"),
            (&linked, "link"),
            (&tagged, "tags"),
            (&made, "generated"),
        ];
        for (block, mark) in marked.into_iter().filter(|_| size != "small") {
            assert_eq!(marks(&fixture, block.id), [mark], "{}, {size}", block.id);
        }
        fixture
            .test
            .snapshot(&format!("a_troubled_row_says_why_{size}"));
    }

    fixture.show_as("large");
    fixture.asked();
    fixture
        .test
        .click(format!("file-tree.{}.restore", deleted.id));
    fixture.settle();
    let change = Uuid::nil();
    assert_eq!(
        fixture.asked(),
        vec![(deleted.id, BlockCommand::Restore { change })]
    );
}
