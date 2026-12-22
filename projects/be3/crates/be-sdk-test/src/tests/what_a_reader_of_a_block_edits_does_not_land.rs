use super::*;

use be_sdk_api::{AccessLevel, EditorInstanceId};
use be_sdk_beui::FromEditor;
use be_sdk_beui::be_block_content::{BlockContent, LiveEdit};
use be_type_text::{TextBlock, TextContent};

/// The replica drops what an account that may only view a block sends, as it does on the host,
/// so an app that lets a reader edit fails its test.
#[test]
fn what_a_reader_of_a_block_edits_does_not_land() {
    let block = Uuid::from_u128(0x7e47);
    let store = crate::ContentStore::new(Uuid::nil());
    let mut info = BlockInfo::new(block, TextContent::CONTENT_TYPE, BlockParent::Root);
    info.access = AccessLevel::View;
    store.add_block(info.clone());
    store.hold(Some(block), TextBlock::of("read me"));
    let edit = TextBlock::insert(&store.content::<TextContent>(Some(block)), 2, 0, b"Do ")
        .expect("there is somewhere to type");
    let typed = FromEditor::Operate {
        gesture: None,
        operation: TextContent::encode_operation(&edit),
    };

    store.editor_sent(block, EditorInstanceId(1), typed.clone());
    assert_eq!(
        TextBlock::text(&store.content::<TextContent>(Some(block))),
        "read me"
    );
    assert!(store.take_written(Some(block)).is_empty());

    info.access = AccessLevel::Edit;
    store.add_block(info);
    store.editor_sent(block, EditorInstanceId(1), typed);
    assert_eq!(
        TextBlock::text(&store.content::<TextContent>(Some(block))),
        "Do read me"
    );
}
