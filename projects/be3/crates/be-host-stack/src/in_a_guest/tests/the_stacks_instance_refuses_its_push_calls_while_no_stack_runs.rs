use be_wasm_host_types::{PushEndpoint, PushService, ReceivedPush};
use be_wasm_stack_api::stack::embed as stack;

use super::*;

/// The stack's push calls answer through the instance: with no stack running each is refused
/// at once, why given, and a push opens no notification; nor does one that does not decode.
#[test]
fn the_stacks_instance_refuses_its_push_calls_while_no_stack_runs() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-push-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let mut served = Served::new(directory.clone());
    let refused = || "Open an organization first.".to_owned();

    let key = stack::push_key(&mut served.connection);
    assert_eq!(served.answer(key), Err(refused()));
    let registered = stack::register_push(
        &mut served.connection,
        PushEndpoint {
            service: PushService::WebPush,
            address: "https://push.example.com/endpoint".to_owned(),
            p256dh: vec![4; 65],
            auth: vec![7; 16],
        },
    );
    assert_eq!(served.answer(registered), Err(refused()));
    let unregistered = stack::unregister_push(
        &mut served.connection,
        "https://push.example.com/endpoint".to_owned(),
    );
    assert_eq!(served.answer(unregistered), Err(refused()));
    let push = be_block_protocol::PushMessage {
        organization: uuid::Uuid::new_v4(),
        block: uuid::Uuid::new_v4(),
        sender: uuid::Uuid::new_v4(),
        sealed: vec![1; 64],
    };
    let opened = stack::open_push(&mut served.connection, ReceivedPush::Opened(push.encode()));
    assert_eq!(served.answer(opened), Ok(None), "no stack runs to open it");
    let opened = stack::open_push(
        &mut served.connection,
        ReceivedPush::Opened(b"not a push".to_vec()),
    );
    assert_eq!(
        served.answer(opened),
        Ok(None),
        "a push too short to decode"
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
