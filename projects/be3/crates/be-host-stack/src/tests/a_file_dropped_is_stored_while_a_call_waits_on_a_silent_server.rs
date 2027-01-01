use futures_util::FutureExt;

use super::*;

/// What reads no tree, a dropped file's bytes going into its block's part and a thumbnail read, waits
/// for no call about another block that a silent server does not answer.
#[test]
fn a_file_dropped_is_stored_while_a_call_waits_on_a_silent_server() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let [muted, held] = [Uuid::new_v4(), Uuid::new_v4()];
    make(muted, CounterContent::CONTENT_TYPE);
    make(held, CounterContent::CONTENT_TYPE);
    open(held, CounterContent::CONTENT_TYPE);
    add(held, 1);
    wait_for_count(held, 1);
    flush_and_send();

    harness.relay().stall();
    let mute = set_mute(muted, be_block_protocol::NotifyMode::Off);
    let stored = runtime().block_on(files::store_dropped(held, 1, b"dropped".to_vec(), true));
    assert!(matches!(stored, Ok(Some(_))), "{stored:?}");
    let read = runtime().block_on(thumbnails::read(held, false));
    assert!(read.is_ok_and(|read| read.source.is_some()));
    assert!(
        mute.now_or_never().is_none(),
        "the server was silent as the file was stored"
    );
    harness.relay().cut();
}
