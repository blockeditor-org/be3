use super::*;

/// A spawner that found the pipe empty before it took its instances' reports and finds it empty
/// after tells by the counts that something crossed meanwhile, whose report it may not have.
#[test]
fn a_message_done_with_between_two_reads_of_a_pipe_shows_in_what_is_quiet() {
    let wake: crate::Wake = Arc::new(|| ());
    let (holder, server, piped) = pipe(&wake).expect("a pipe");
    let (holder, server) = (Arc::new(holder), Arc::new(server));
    let before = piped.quiet();
    assert_eq!(before, Some([0, 0]));
    let mut asks = Crossing::default();
    asks.sent(&holder, Passed::Frames(vec![b"asks".to_vec()]));
    asks.send();
    assert_eq!(piped.quiet(), None, "it waits for the other");
    let mut takes = Crossing::default();
    takes.took(&server);
    server.take();
    assert_eq!(piped.quiet(), None, "the step that takes it goes on");
    drop(takes);
    assert_eq!(piped.quiet(), Some([0, 1]));
    assert_ne!(piped.quiet(), before);
    // An end let go of is done with all it was sent, and no less crossed.
    drop(server);
    drop(asks);
    assert_eq!(piped.quiet(), Some([0, 1]));
}
