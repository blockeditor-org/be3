use super::*;
use be_block_protocol::NotifyMode;

/// What a reply calls back reads what the worker did before it answered: a block set to notify of
/// nothing is among the mutes as the setting is said to be made.
#[test]
fn a_reply_calls_back_once_what_its_command_did_can_be_read() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    wait_until("read the mutes and sent the block", |shared| {
        shared.reads.mutes.stored > 0 && shared.connected && shared.waiting == 0 && !shared.draining
    });

    let (heard, hearing) = std::sync::mpsc::channel();
    crate::set_mute(block, NotifyMode::Off, move |set| {
        let _ = heard.send((set, crate::mutes()));
    });
    assert_eq!(
        hearing.recv(),
        Ok((Ok(()), Some(vec![(block, NotifyMode::Off)])))
    );
}
