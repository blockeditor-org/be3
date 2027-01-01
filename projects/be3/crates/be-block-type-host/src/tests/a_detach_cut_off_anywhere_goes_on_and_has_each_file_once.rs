use fleet::Carries;
use fleet::attaching::*;

use super::*;

/// The network stops after each message in turn, and the process after each time it wrote to its
/// database since: what the local account got is let go of, as it was never the device's, and done
/// again it has each file and line once. Nothing of the account on the server changes.
#[test]
fn a_detach_cut_off_anywhere_goes_on_and_has_each_file_once() {
    let (mut messages, mut writes, mut stops) = (0, 0, 0);
    while let Some(within) = stopped_after(messages, writes) {
        (messages, writes) = match within {
            true => (messages, writes + 1),
            false => (messages + 1, 0),
        };
        stops += 1;
    }
    assert!(stops > 30, "it stopped only {stops} times");
}

/// Whether the process ended within what it wrote after its last message: none once the whole of
/// it was done.
fn stopped_after(messages: u64, writes: usize) -> Option<bool> {
    let mut device = Attaching::new();
    let chat = device.elsewhere(async |online| {
        make_own(online).await;
        let chat = text(online, "chat", BlockParent::Block(unfiled(online))).await;
        say(online, chat, "one").await;
        say(online, chat, "two").await;
        write(online, chat, "chat again").await;
        chat
    });
    let before = device.elsewhere(files);
    let up = Carries::Next(messages);
    let detach = async |accounts: &mut Accounts| {
        let detached = accounts.detach().await.expect("the server answers");
        detached.expect("it has all of it");
    };
    let (ran, within) = device.run_until(writes, up, detach);
    device.forget_local();
    device.run(detach).expect("the network carries it");
    let read = device.run(async |accounts| {
        let local = &accounts.local;
        (files(local).await, said(local, chat).await)
    });
    let after = format!("stopped after {messages} messages and {writes} writes");
    let said = ["one", "two"].map(str::to_owned).to_vec();
    assert_eq!(read, Some((before.clone(), said)), "{after}");
    assert_eq!(device.elsewhere(files), before, "{after}");
    (within || ran.is_none()).then_some(within)
}
