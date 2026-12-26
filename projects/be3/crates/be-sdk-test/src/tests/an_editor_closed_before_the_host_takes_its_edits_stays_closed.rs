use super::*;

use be_sdk_beui::FromEditor;
use be_sdk_beui::be_block_content::LiveEdit;
use be_type_text::{TextBlock, TextContent};

/// An editor that lets go of a block while the host takes nothing (`ContentStore::defer`) is let
/// go of after what it sent, which does not attach it again.
#[test]
fn an_editor_closed_before_the_host_takes_its_edits_stays_closed() {
    let block = Uuid::from_u128(0x7e47);
    let store = crate::ContentStore::new(Uuid::nil());
    let editor = store.next_instance();
    store.hold(Some(block), TextBlock::of("mine"));
    store.watch_content(editor, block, true);
    let type_one = |text: &[u8]| {
        TextBlock::insert(&store.content::<TextContent>(Some(block)), 2, 0, text)
            .expect("there is somewhere to type")
    };
    let edit = type_one(b"all ");
    store.defer(true);
    store.editor_sent(
        block,
        editor,
        FromEditor::Operate {
            gesture: None,
            operation: TextContent::encode_operation(&edit),
        },
    );
    store.watch_content(editor, block, false);
    store.defer(false);
    assert_eq!(
        TextBlock::text(&store.content::<TextContent>(Some(block))),
        "all mine"
    );

    store.outgoing(editor, |_, _| true);
    store.apply_elsewhere(
        Some(block),
        TextContent::encode_operation(&type_one(b"not ")),
    );
    let mut told = 0;
    store.outgoing(editor, |_, _| {
        told += 1;
        true
    });
    assert_eq!(told, 0, "the closed editor hears of a later edit");
}
