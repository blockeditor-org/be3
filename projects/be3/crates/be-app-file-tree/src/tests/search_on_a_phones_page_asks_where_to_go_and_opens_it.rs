use be_sdk_beui::be_block_content::VIEW_TYPE;
use be_sdk_beui::{ChildContent, PickPurpose, PickedBlock};

use super::*;

#[test]
fn search_on_a_phones_page_asks_where_to_go_and_opens_it() {
    let folder = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "House move");
    let place = folder.id;
    let mut fixture = page_shaped(folder, Vec::new(), |test| {
        test.with_size(Vec2::new(390.0, 800.0)).on_phone()
    });
    fixture
        .test
        .hold(Some(PAGE_VIEW), EditorViewContent::default());
    let view = BlockInfo::new(PAGE_VIEW, VIEW_TYPE, BlockParent::Block(SHELL));
    fixture
        .host
        .set_blocks(BlockQuery::Block(PAGE_VIEW), vec![view]);
    for number in [11, 12] {
        let note = named_block(number, PLAIN, MY_FILES, &format!("Note {number}"));
        fixture
            .host
            .set_blocks(BlockQuery::Block(note.id), vec![note]);
    }
    fixture.keep_closed(&[&[11], &[12]]);
    fixture.settle();

    fixture.test.click("file-tree.search");
    fixture.settle();
    let picker = fixture.test.placed_picker().expect("it opens a picker");
    let ChildContent::Picker { filter, .. } = picker.content else {
        unreachable!("placed_picker finds a picker")
    };
    assert_eq!(
        filter.purpose,
        PickPurpose::GoTo {
            place: BlockParent::Block(place),
            recent: [11, 12].map(Uuid::from_u128).to_vec(),
        },
        "what was shown last is offered first, and a new block goes into the folder"
    );
    fixture.opened();
    fixture.test.answer_picker(Ok(Some(PickedBlock {
        block_id: Uuid::from_u128(12),
        block_type: PLAIN,
        linked: true,
        name: None,
        placed: None,
        at: None,
    })));
    fixture.settle();
    assert_eq!(fixture.opened(), [Uuid::from_u128(12)]);
}
