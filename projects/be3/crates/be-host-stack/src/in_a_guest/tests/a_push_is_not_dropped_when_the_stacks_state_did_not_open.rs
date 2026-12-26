use be_wasm_host_types::ReceivedPush;
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// With the accounts unreadable, nothing says whether a push is this device's: the instance says
/// why, so that whoever handed it over has it sent again, rather than that there is nothing to show.
#[test]
fn a_push_is_not_dropped_when_the_stacks_state_did_not_open() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-unread-push-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(directory.join("accounts.sqlite3")).expect("the accounts are blocked");
    let mut served = Served::new(directory.clone());
    let opened = stack::open_push(&mut served.connection, ReceivedPush::Sealed(vec![3; 120]));
    assert_eq!(
        served.answer(opened),
        Err("the stack's state did not open".to_owned())
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
