use futures_util::FutureExt;

use super::*;

/// A module on a thread or in an instance of its own wakes the host as it ends each step, also
/// one in which it only took in what it was sent, which most of a letter's are. Whoever waits on
/// the modules (the stack's worker, whose pass goes over all it holds) is not woken for it.
#[test]
fn a_wake_of_a_module_that_said_nothing_is_not_passed_on() {
    with_test_types(|_, _, _| async move {
        let woken = Arc::new(Mutex::new(None));
        let mut source = in_process::<be_sdk_type_testing::tally::BlockTypes>("test.tally");
        let (start, keeps) = (source.start, Arc::clone(&woken));
        source.start = Box::new(move |wake, waiting| {
            *keeps.lock().unwrap() = Some(Arc::clone(&wake));
            start(wake, waiting)
        });
        let modules = started(vec![source], be_block_client::Clock::manual()).await;
        let mut replicas = Replicas::<Quiet>::new(modules);
        // What starting the module left to take in.
        while replicas.woken().now_or_never().is_some() {}
        let wake = woken
            .lock()
            .unwrap()
            .take()
            .expect("the module was started");
        wake();
        assert!(
            replicas.woken().now_or_never().is_none(),
            "a wait on the modules ended with nothing to take in"
        );
    });
}
