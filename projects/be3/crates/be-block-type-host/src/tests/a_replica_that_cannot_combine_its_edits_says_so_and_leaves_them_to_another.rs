use super::fleet::{Step::*, *};

/// The head moves under a device in the server's session, and the content of the commit both sides
/// hold is gone from it and from the server. Nothing of its waits to be set aside: it says that it
/// cannot combine its edits, and neither asks again nor gives up a later one. They stay in the
/// server's journal, so the next device that holds the lease saves them all, each once.
#[test]
fn a_replica_that_cannot_combine_its_edits_says_so_and_leaves_them_to_another() {
    let mut fleet = Fleet::new(DEVICES);
    let mut edits = Edits::default();
    edits.take(
        &mut fleet,
        &[PublishElsewhere, Settle, Tell(0, Told::Claim)],
    );
    edits.take(
        &mut fleet,
        &[Settle, Add(0), Settle, Tell(0, Told::Lose), Settle],
    );
    edits.take(
        &mut fleet,
        &[PublishElsewhere, Settle, Tell(0, Told::Seal), Settle],
    );
    assert!(fleet.uncombined(0), "{}", fleet.statuses());
    edits.take(&mut fleet, &[Add(0), Settle]);
    for _ in 0..4 {
        round(&mut fleet);
    }
    assert!(fleet.uncombined(0), "{}", fleet.statuses());
    assert_eq!(fleet.set_aside(), 0, "nothing waited");

    fleet.stop(0);
    for _ in 0..4 {
        round(&mut fleet);
    }
    assert_eq!(
        times(fleet.on_the_server(), edits.made),
        vec![1; edits.made as usize],
        "{}",
        fleet.statuses()
    );
}
