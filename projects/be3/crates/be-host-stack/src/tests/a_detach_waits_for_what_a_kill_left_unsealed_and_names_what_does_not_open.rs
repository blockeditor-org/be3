use std::sync::atomic::Ordering;

use be_wasm_stack_api::NotCarried;

use crate::attach::Local;
use crate::detach::{Going, Outcome};

use super::*;

/// A kill leaves an edit on this device alone. While its type's app is not here to take it into a
/// commit, its block is named and nothing is detached. With the app, detaching has it sealed first.
#[test]
fn a_detach_waits_for_what_a_kill_left_unsealed_and_names_what_does_not_open() {
    let harness = Harness::start();
    harness.connect_personal();
    let block = Uuid::new_v4();
    make_in(
        block,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
    );
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 5);
    wait_for_count(block, 5);
    kill();

    crate::types::WITHOUT_COUNTER.store(true, Ordering::SeqCst);
    harness.connect_personal();
    wait_until("has reached the server", |shared| shared.connected);
    let Outcome::Lacking(rows) = detach(&local()) else {
        panic!("the edit would be lost");
    };
    let whys: Vec<_> = rows.iter().map(|(_, row)| row.why).collect();
    assert_eq!(whys, [NotCarried::Unsaved]);
    kill();

    crate::types::WITHOUT_COUNTER.store(false, Ordering::SeqCst);
    harness.connect_personal();
    wait_until("has reached the server", |shared| shared.connected);
    let to = local();
    assert!(matches!(detach(&to), Outcome::Done));
    crate::stop_and_wait();
    let config = to.config(&harness.config(harness.directory.join("personal")));
    let peer = crate::worker::local(&config).expect("the local account opens");
    let count = runtime().block_on(peer.open::<CounterContent>(block));
    let count = count.expect("the counter opens").expect("it has content");
    assert_eq!(count.root().value(), 5);
}

fn detach(to: &Local) -> Outcome {
    let detached = crate::detach::detach(
        to.clone(),
        "Counter".to_owned(),
        Vec::new(),
        Going::default(),
    );
    runtime().block_on(detached).expect("it is answered")
}

fn local() -> Local {
    Local {
        account: Uuid::new_v4(),
        identity: [9; 32],
        name: "Here".to_owned(),
    }
}
