use super::*;
use be_sdk_beui::testing::Host;

use be_sdk_beui::FromEditor;
use be_sdk_beui::be_block_content::{Along, BlockContent};
use be_sdk_type_guest::editor::ToEditor;
use be_type_chat::{ChatContent, ChatEntry};

/// Only the app that declares a block's type writes in its log: the host signs each entry as
/// that app, and answers any other's append with why not.
#[test]
fn an_editor_cannot_write_in_the_log_of_another_apps_block() {
    let block = Uuid::from_u128(0x7e47);
    let entry = ChatEntry::Message {
        time: 0,
        body: "signed as someone else".to_owned(),
        reply_to: None,
        attachments: Vec::new(),
    };
    for (declared, taken) in [
        (Uuid::from_u128(0x07e2), false),
        (ChatContent::CONTENT_TYPE, true),
    ] {
        let store = crate::ContentStore::new(Uuid::nil());
        let editor = store.next_instance();
        store.runs_under(editor, Host::default(), None, vec![declared], |_| false);
        store.register(be_type_chat::registrations());
        store.hold(Some(block), ChatContent::default());
        store.editor_sent(
            block,
            editor,
            FromEditor::Append {
                token: 7,
                bytes: entry.encode(),
                along: Along {
                    announcement: None,
                    redacts: None,
                },
            },
        );

        let mut answers = Vec::new();
        store.outgoing(editor, |_, frame| {
            if let Some(ToEditor::Appended { token, result }) = ToEditor::decode(&frame.bytes) {
                answers.push((token, result.is_ok()));
            }
            true
        });
        assert_eq!(answers, [(7, taken)]);
        assert_eq!(store.log(Some(block)).len(), usize::from(taken));
    }
}
