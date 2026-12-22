use super::*;

use be_sdk_api::ops::STREAM_WINDOW;
use be_sdk_beui::be_block_content::LiveEdit as _;
use be_type_text::{TextBlock, TextContent};

/// An editor waits for its host to accept what it sent before it sends past a window; one that
/// closes has no later, so what is left goes with its answer to the close.
#[test]
fn an_editor_closed_with_more_edits_than_a_window_sends_them_all() {
    let block = Uuid::new_v4();
    let mut test = BeuiTest::<ChildRoot>::editing(block);
    test.hold(None, TextBlock::of("mine"));
    test.run();
    let edits = STREAM_WINDOW as usize * 2 + 5;
    let edit = TextBlock::insert(&test.content::<TextContent>(None), 2, 0, b"a")
        .expect("there is somewhere to type");
    for _ in 0..edits {
        test.host()
            .operate_content(TextContent::encode_operation(&edit));
    }
    let before = test.applied(None);
    let closed = test.close();
    assert_eq!(closed.applied(None) - before, edits as u64);
}
