use super::*;

/// What waits for an instance to take in what it was sent until now is told so as that is done,
/// though the pipe never empties.
#[test]
fn a_spawner_hears_of_each_step_that_is_done_with_messages_while_more_come() {
    let woken = Arc::new(AtomicUsize::new(0));
    let wake: crate::Wake = {
        let woken = Arc::clone(&woken);
        Arc::new(move || {
            woken.fetch_add(1, Ordering::SeqCst);
        })
    };
    let (holder, server, piped) = pipe(&wake).expect("a pipe");
    let (holder, server) = (Arc::new(holder), Arc::new(server));
    let sends = || {
        let mut step = Crossing::default();
        step.sent(&holder, Passed::Frames(vec![b"more".to_vec()]));
        step.send();
    };
    sends();
    for round in 1..4 {
        let (sent, _) = piped.crossed(1);
        let mut step = Crossing::default();
        step.took(&server);
        server.take();
        sends();
        drop(step);
        assert_eq!(piped.quiet(), None, "more came meanwhile");
        assert_eq!(
            piped.crossed(1).1,
            sent,
            "what was sent before is done with"
        );
        assert_eq!(
            woken.load(Ordering::SeqCst),
            round,
            "and the spawner hears so"
        );
    }
}
