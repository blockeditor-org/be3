use crate::attach::Local;
use crate::detach::{Going, Outcome};

use super::*;

/// Another device that went before it sealed left its edits with the server alone, which no commit
/// holds: detaching takes them into one first, and the local account has them.
#[test]
fn a_detach_has_what_another_device_left_out_of_every_commit() {
    let harness = Harness::start();
    let personal = Some(harness.personal());
    let block = Uuid::new_v4();
    let mut outside = Outside::open(harness.outside_config().organization(personal), block, true);
    outside.add(4);
    outside.seal();
    outside.add(3);
    drop(outside);
    let counts = |counter: Option<CounterContent>| counter.map(|it| it.root().value());
    assert_eq!(counts(harness.elsewhere(block)), Some(4));

    harness.connect_personal();
    wait_until("has reached the server", |shared| shared.connected);
    let leaves = runtime().block_on(crate::detach::look());
    let leaves = leaves.expect("it looks").expect("the server is reached");
    assert!(leaves.files >= 1, "{leaves:?}");

    let (to, going) = (local(), Going::default());
    let detached =
        crate::detach::detach(to.clone(), "Counter".to_owned(), Vec::new(), going.clone());
    let detached = runtime().block_on(detached).expect("it detaches");
    assert!(matches!(detached, Outcome::Done));
    assert!(!going.cancel(), "nothing is left to cancel");
    let fetched = going.fetched();
    assert_eq!((fetched.files, fetched.of), (leaves.files, leaves.files));
    crate::stop_and_wait();

    let peer =
        crate::worker::local(&to.config(&harness.config(harness.directory.join("personal"))))
            .expect("the local account opens");
    let count = runtime().block_on(peer.open::<CounterContent>(block));
    assert_eq!(counts(count.expect("the counter opens")), Some(7));
}

fn local() -> Local {
    Local {
        account: Uuid::new_v4(),
        identity: [9; 32],
        name: "Here".to_owned(),
    }
}
