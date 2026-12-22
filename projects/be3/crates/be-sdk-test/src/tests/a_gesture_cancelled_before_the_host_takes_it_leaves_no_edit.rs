use super::*;

use be_sdk_api::EditorInstanceId;
use be_sdk_beui::FromEditor;
use be_sdk_beui::be_block_content::{BlockContent, LiveEdit};
use be_sdk_type_guest::editor::Gesture;
use be_type_text::{TextBlock, TextContent};

/// What an editor sends while the host takes nothing (`ContentStore::defer`) is taken in the
/// order it was sent, a gesture's end after its edits.
#[test]
fn a_gesture_cancelled_before_the_host_takes_it_leaves_no_edit() {
    let block = Uuid::from_u128(0x7e47);
    let store = crate::ContentStore::new(Uuid::nil());
    store.own(block, TextContent::CONTENT_TYPE);
    store.hold(None, TextBlock::of("as it was"));
    let edit = TextBlock::insert(&store.content::<TextContent>(None), 2, 0, b"not ")
        .expect("there is somewhere to type");

    store.defer(true);
    for message in [
        FromEditor::Gesture {
            id: 1,
            gesture: Gesture::BeginTentative,
        },
        FromEditor::Operate {
            gesture: Some(1),
            operation: TextContent::encode_operation(&edit),
        },
        FromEditor::Gesture {
            id: 1,
            gesture: Gesture::Cancel,
        },
    ] {
        store.editor_sent(block, EditorInstanceId(1), message);
    }
    store.defer(false);

    assert_eq!(
        TextBlock::text(&store.content::<TextContent>(None)),
        "as it was"
    );
}
