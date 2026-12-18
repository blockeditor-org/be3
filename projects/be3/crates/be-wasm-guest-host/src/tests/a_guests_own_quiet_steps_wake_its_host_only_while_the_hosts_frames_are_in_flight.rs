use super::*;

/// The host waits on what it sent the guest until the step that took it, and any the guest woke
/// itself for straight after, are done: a quiet step (one that sent nothing) wakes it until then,
/// so it hears the step ended. Past that, the steps the guest's worker runs on its own (its
/// timers' and sockets' answers) wake it only for what they send, or an idle page would draw a
/// frame for each (the root's web host test's idle spell).
#[test]
fn a_guests_own_quiet_steps_wake_its_host_only_while_the_hosts_frames_are_in_flight() {
    let wakes = Arc::new(AtomicUsize::new(0));
    let woken = Arc::clone(&wakes);
    let waiting: Arc<std::sync::atomic::AtomicBool> = Arc::default();
    let channel = InProcess::<Echo>::start(
        Arc::new(move || {
            woken.fetch_add(1, Ordering::SeqCst);
        }),
        Arc::clone(&waiting),
    );
    let mut worker = Worker::new(channel, Arc::clone(&waiting));
    assert_eq!(worker.queue(vec![b"hello".to_vec()]), None);
    assert!(
        waiting.load(Ordering::SeqCst),
        "the host waits on the frames it sent"
    );
    let received = polled(&mut worker, 4).unwrap();
    assert!(received.contains(&b"hello".to_vec()));
    assert!(worker.settled());
    assert!(
        !waiting.load(Ordering::SeqCst),
        "with the step on the host's frames done, nothing of the host's is in flight"
    );
}
