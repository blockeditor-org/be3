use be_sdk_worker_echo::{ECHO as WORKER, ECHOED};

use super::*;

/// Every call of a worker in an app runs on one instance of its module, each answered with its
/// own answer, one whose caller let go of it included: its answer is dropped, not another's.
#[test]
fn calls_of_a_worker_share_one_instance_and_are_each_answered() {
    let mut pump = Pump::echo_app();
    let page = vec![7u8; 4 << 20];
    let whole = page.clone();
    let answers = pump.run(async move {
        let one = WORKER.call(&b"one".to_vec());
        drop(WORKER.call(&b"dropped".to_vec()));
        let two = WORKER.call(&b"two".to_vec());
        let page = WORKER.call(&page);
        // Awaited out of the order they were made in.
        let (page, two, one) = (page.await, two.await, one.await);
        [one, two, page]
    });
    assert_eq!(
        answers,
        [b"one".as_slice(), b"two", &whole].map(|job| Ok([ECHOED, job].concat()))
    );
    assert_eq!(pump.server.instances.len(), 1);
}
