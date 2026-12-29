use super::*;
use be_sdk_beui::testing::Host;

use be_sdk_beui::FromEditor;
use be_sdk_beui::be_block_content::{BlockContent, LiveEdit};
use be_type_text::{TextBlock, TextContent};

/// Two editors on one store (`BeuiTest::new_beside`) each edit their own block as their own
/// host says, whichever opened last.
#[test]
fn an_editor_beside_another_is_judged_by_its_own_host() {
    let store = crate::ContentStore::new(Uuid::nil());
    let editors = [(1, false), (2, true)].map(|(block, editable)| {
        let block = Uuid::from_u128(block);
        let host = Host::default();
        host.set_block_type(TextContent::CONTENT_TYPE);
        host.set_editable(editable);
        let editor = store.next_instance();
        store.runs_under(editor, host, Some(block), Vec::new(), |_| false);
        store.hold(Some(block), TextBlock::of("mine"));
        (editor, block)
    });
    let texts = editors.map(|(editor, block)| {
        let edit = TextBlock::insert(&store.content::<TextContent>(Some(block)), 2, 0, b"all ")
            .expect("there is somewhere to type");
        store.editor_sent(
            block,
            editor,
            FromEditor::Operate {
                gesture: None,
                operation: TextContent::encode_operation(&edit),
            },
        );
        TextBlock::text(&store.content::<TextContent>(Some(block)))
    });
    assert_eq!(texts, ["mine", "all mine"]);
}
