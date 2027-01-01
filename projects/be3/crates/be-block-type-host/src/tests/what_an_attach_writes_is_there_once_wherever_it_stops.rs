use fleet::Carries;
use fleet::attaching::*;

use super::*;

/// The process ends after each message in turn and after each time it wrote to its database since:
/// a chat's lines are there once each, in order, and what a repository holds of its versions is
/// there, once it is attached again.
#[test]
fn what_an_attach_writes_is_there_once_wherever_it_stops() {
    let (mut messages, mut writes, mut stops) = (0, 0, 0);
    loop {
        match stopped_after(messages, writes) {
            Stopped::Within => writes += 1,
            Stopped::Sent => (messages, writes) = (messages + 1, 0),
            Stopped::Nowhere => break,
        }
        stops += 1;
    }
    assert!(stops > 30, "it stopped only {stops} times");
}

/// Where the process ended.
enum Stopped {
    /// Before the last it wrote after a message.
    Within,
    /// After that.
    Sent,
    Nowhere,
}

fn stopped_after(messages: u64, writes: usize) -> Stopped {
    let mut device = Attaching::new();
    device.elsewhere(make_own);
    let made = device.run(async |accounts| {
        let local = &accounts.local;
        let chat = text(local, "chat", BlockParent::Root).await;
        let repository = text(local, "repository", BlockParent::Root).await;
        say(local, chat, "one").await;
        let version = hold_version(local, repository).await;
        (chat, repository, version)
    });
    let (chat, repository, first) = made.expect("a local account waits for no network");
    device.run(async |accounts| accounts.attach().await);
    let made = device.run(async |accounts| {
        say(&accounts.local, chat, "two").await;
        hold_version(&accounts.local, repository).await
    });
    let second = made.expect("a local account waits for no network");
    assert_ne!(first, second);

    let up = Carries::Next(messages);
    let (attached, within) = device.run_until(writes, up, async |accounts| accounts.attach().await);
    let last = device.run(async |accounts| {
        accounts.attach().await;
        say(&accounts.local, chat, "three").await;
        accounts.attach().await;
        accounts.survey().await.rows.is_empty()
    });
    assert_eq!(last, Some(true), "all of it is there");
    let after = format!("stopped after {messages} messages and {writes} writes");
    device.elsewhere(async |online| {
        online.refresh_keys(None).await.expect("its keys are read");
        assert_eq!(said(online, chat).await, ["one", "two", "three"], "{after}");
        for version in [first, second] {
            let fetched = online.try_fetch(version).await;
            assert!(fetched.expect("the server answers"), "{after}");
        }
    });
    match (within, attached) {
        (true, _) => Stopped::Within,
        (false, None) => Stopped::Sent,
        (false, Some(())) => Stopped::Nowhere,
    }
}
