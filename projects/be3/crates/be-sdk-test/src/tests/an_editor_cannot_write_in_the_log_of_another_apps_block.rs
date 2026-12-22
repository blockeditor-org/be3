use super::*;

use be_sdk_api::EditorInstanceId;
use be_sdk_beui::FromEditor;
use be_sdk_beui::be_block_content::Along;
use be_sdk_type_guest::editor::ToEditor;
use be_type_text::{TextBlock, TextContent};

/// Only the app that declares a block's type writes in its log: the host signs each entry as
/// that app, and answers any other's append with why not.
#[test]
fn an_editor_cannot_write_in_the_log_of_another_apps_block() {
    let block = Uuid::from_u128(0x7e47);
    let editor = EditorInstanceId(1);
    let store = crate::ContentStore::new(Uuid::nil());
    store.runs_under(EditorHost::default(), vec![Uuid::from_u128(0x07e2)]);
    store.hold(Some(block), TextBlock::of("not this app's"));
    store.editor_sent(
        block,
        editor,
        FromEditor::Append {
            token: 7,
            bytes: b"signed as someone else".to_vec(),
            along: Along {
                announcement: None,
                redacts: None,
            },
        },
    );

    let mut refused = Vec::new();
    store.outgoing(editor, |_, frame| {
        if let Some(ToEditor::Appended { token, result }) = ToEditor::from_frame(frame) {
            refused.push((token, result.is_err()));
        }
        true
    });
    assert_eq!(refused, [(7, true)]);
    assert!(store.log(Some(block)).is_empty());
    assert_eq!(
        TextBlock::text(&store.content::<TextContent>(Some(block))),
        "not this app's"
    );
}
