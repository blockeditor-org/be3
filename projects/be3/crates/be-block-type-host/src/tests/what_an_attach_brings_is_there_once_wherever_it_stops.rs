use fleet::Carries;
use fleet::attaching::*;

use super::*;

/// The network stops after every message in turn, either way, and the process ends there; the next
/// one compares again and brings the rest.
#[test]
fn what_an_attach_brings_is_there_once_wherever_it_stops() {
    let ways: [fn(u64) -> [Carries; 2]; 2] = [
        |next| [Carries::Next(next), Carries::Everything],
        |next| [Carries::Everything, Carries::Next(next)],
    ];
    for (way, next) in ways.into_iter().zip(["to the server", "from it"]) {
        let mut stops = 0;
        loop {
            if stopped_after(stops, way, next) {
                break;
            }
            stops += 1;
        }
        assert!(
            stops > 20,
            "it stopped only {stops} times on the way {next}"
        );
    }
}

/// Whether nothing was stopped any more.
fn stopped_after(stops: u64, way: fn(u64) -> [Carries; 2], named: &str) -> bool {
    let mut device = Attaching::new();
    device.elsewhere(async |online| {
        make_own(online).await;
        let theirs = text(online, "theirs", BlockParent::Block(my_files(online))).await;
        list(online, my_files(online), &[theirs]).await;
    });
    let made = device.run(async |accounts| {
        let local = &accounts.local;
        make_own(local).await;
        let filed = text(local, "filed", BlockParent::Block(my_files(local))).await;
        list(local, my_files(local), &[filed]).await;
        text(local, "loose", BlockParent::Block(unfiled(local))).await;
        let work = workspace(local, "Work").await;
        let plan = text(local, "a plan", BlockParent::Block(work)).await;
        list(local, work, &[plan]).await;
        write(local, plan, "plan").await;
        (work, plan)
    });
    let (work, plan) = made.expect("a local account waits for no network");

    let [up, down] = way(stops);
    device.carries(up, down);
    let first = device.run(async |accounts| accounts.attach().await);
    device.carries(Carries::Everything, Carries::Everything);
    let again = device.run(async |accounts| {
        accounts.attach().await;
        assert!(
            accounts.survey().await.rows.is_empty(),
            "all of it is there"
        );
        // Attached again, only what is new goes.
        let local = &accounts.local;
        write(local, plan, "a better plan").await;
        let more = text(local, "more", BlockParent::Block(work)).await;
        list(local, work, &[plan, more]).await;
    });
    again.expect("the network carries all");
    let [up, down] = way(stops);
    device.carries(up, down);
    let second = device.run(async |accounts| accounts.attach().await);
    device.carries(Carries::Everything, Carries::Everything);
    let last = device.run(async |accounts| {
        accounts.attach().await;
        accounts.survey().await.rows.is_empty()
    });
    assert_eq!(last, Some(true), "all of it is there");
    assert_eq!(
        device.elsewhere(files),
        [
            "Files from Laptop",
            "Files from Laptop/Unfiled",
            "Files from Laptop/Unfiled/loose: loose",
            "Files from Laptop/filed: filed",
            "My files",
            "My files/theirs: theirs",
            "Unfiled",
            "Work",
            "Work/a plan: a better plan",
            "Work/more: more",
        ],
        "stopped after {stops} messages {named}"
    );
    first.is_some() && second.is_some()
}
