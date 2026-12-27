use super::*;

/// A note moved into a folder this device never read, which goes offline before the move began:
/// an undo of it is not left waiting for the connection, but told to come again, and the person
/// why.
#[test]
fn an_undo_waiting_on_what_cannot_be_reached_may_go_later() {
    let mut harness = be_host_testing::Harness::start();
    harness.connect();
    let files = folder("Files");
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let note = note_in(files, &mut transfers, &mut host);
    let elsewhere = folder("Elsewhere");
    be_host_stack::flush_and_send();

    let id = Uuid::from_u128(1);
    transfers.queue(&mut host, EDITOR, note, moving(id, files, elsewhere));
    harness.stop_server();
    be_host_stack::wait_until("noticed the server was gone", |shared| {
        (!shared.connected).then_some(())
    });
    harness.lose(elsewhere);
    transfers.step(&mut host);
    let answer = ask_to_step(&[id], true, EDITOR, &mut transfers, &mut host);
    assert_eq!(answer.get(), Some(&Stepped::Later));
    assert!(refused("hasn't been opened on this device"));
}
