use std::collections::BTreeSet;

use super::*;

use be_sdk_api::EditorInstanceId;
use be_sdk_beui::FromEditor;
use be_sdk_beui::be_block_content::{BlockContent, LiveEdit};
use be_sdk_type_guest::editor::{PeerPresence, ToEditor};
use be_type_text::{TextBlock, TextContent};

/// Offline, a block's editors are told its peers left and what the server lacks of their edits;
/// back online, that the peers are here and the server lacks nothing, sealed before or not.
#[test]
fn offline_the_peers_are_gone_and_back_online_nothing_is_left_to_send() {
    let block = Uuid::from_u128(0x7e47);
    let editor = EditorInstanceId(1);
    let cursor = Uuid::from_u128(0xc0);
    let store = crate::ContentStore::new(Uuid::nil());
    store.own(block, TextContent::CONTENT_TYPE);
    store.hold(None, TextBlock::of("shared"));
    store.join_peer(None, 9);
    let shown = PeerPresence {
        client: 9,
        seat: 1,
        kind: cursor,
        value: b"here".to_vec(),
    };
    store.set_presence(None, vec![shown]);
    store.editor_sent(block, editor, FromEditor::FollowLacking);

    let (mut peers, mut lacking) = (0, BTreeSet::new());
    let mut heard = || {
        store.outgoing(editor, |_, frame| {
            match ToEditor::decode(&frame.bytes) {
                Some(ToEditor::Presence { peers: shown, .. }) => peers = shown.len(),
                Some(ToEditor::Lacking {
                    reset,
                    lacking: added,
                    held,
                }) => {
                    if reset {
                        lacking.clear();
                    }
                    lacking.extend(added.iter().map(|lacked| lacked.id));
                    lacking.retain(|id| !held.contains(id));
                }
                _ => {}
            }
            true
        });
        (peers, lacking.len())
    };
    assert_eq!(heard(), (1, 0));

    store.set_online(false);
    let edit = TextBlock::insert(&store.content::<TextContent>(None), 2, 0, b"still ")
        .expect("there is somewhere to type");
    store.editor_sent(
        block,
        editor,
        FromEditor::Operate {
            gesture: None,
            operation: TextContent::encode_operation(&edit),
        },
    );
    assert_eq!(heard(), (0, 1));

    store.set_online(true);
    assert_eq!(heard(), (1, 0));
}
