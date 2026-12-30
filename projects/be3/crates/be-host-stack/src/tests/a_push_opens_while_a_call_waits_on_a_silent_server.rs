use futures_util::FutureExt;

use super::*;

/// A push is opened from what the device keeps, for a person who sees it now: it waits for no
/// server, nor behind what does, nor what waits behind that. This one is sealed for nobody, which the answer says.
#[test]
fn a_push_opens_while_a_call_waits_on_a_silent_server() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    flush_and_send();

    harness.relay().stall();
    let muted = set_mute(block, be_block_protocol::NotifyMode::Off);
    let file = files::plain_file(block);
    let opened = runtime().block_on(crate::open_push(be_block_protocol::PushMessage {
        organization: running_organization().expect("a stack runs"),
        block,
        sender: harness.account,
        sealed: b"no notification".to_vec(),
    }));
    assert!(opened.is_err());
    assert!(file.now_or_never().is_none(), "the file waits for the call");
    assert!(
        muted.now_or_never().is_none(),
        "the server was silent as the push opened"
    );
    harness.relay().cut();
}
