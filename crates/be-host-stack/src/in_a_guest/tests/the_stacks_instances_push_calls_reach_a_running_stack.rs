use be_wasm_stack_api::stack::embed as stack;
use be_wasm_stack_api::{Account, PushEndpoint, PushService, StartConfig};

use super::*;

/// With a stack running, the stack's push calls reach its worker, which answers them itself: a
/// local account's, with no server, refuses each as needing one rather than for want of a
/// stack, and a push whose sealed part is not one it can open opens no notification.
#[test]
fn the_stacks_instances_push_calls_reach_a_running_stack() {
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-running-push-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let organization = uuid::Uuid::new_v4();
    let config = StartConfig {
        account: Account {
            local: true,
            server_url: String::new(),
            token: String::new(),
            account: *uuid::Uuid::from_u128(1).as_bytes(),
            organization: *organization.as_bytes(),
            identity: [7; 32],
            display_name: "Guest".to_owned(),
            email: "guest@example.com".to_owned(),
        },
        apps: Vec::new(),
        build: None,
        utc_offset: 0,
    };
    let mut served = Served::new(directory.clone());
    let started = stack::start(&mut served.connection, config);
    served.answer(started);
    // A local account's stack has no server to ask: its worker says so.
    let refused = || crate::worker::NEEDS_CONNECTION.to_owned();

    let key = stack::push_key(&mut served.connection);
    assert_eq!(served.answer(key), Err(refused()));
    let endpoint = PushEndpoint {
        service: PushService::WebPush,
        address: "https://push.example.com/endpoint".to_owned(),
        p256dh: vec![4; 65],
        auth: vec![7; 16],
    };
    let registered = stack::register_push(&mut served.connection, endpoint);
    assert_eq!(served.answer(registered), Err(refused()));
    let unregistered = stack::unregister_push(
        &mut served.connection,
        "https://push.example.com/endpoint".to_owned(),
    );
    assert_eq!(served.answer(unregistered), Err(refused()));

    let push = be_block_protocol::PushMessage {
        organization,
        block: uuid::Uuid::new_v4(),
        sender: uuid::Uuid::new_v4(),
        sealed: vec![1; 64],
    };
    let opened = stack::open_push(&mut served.connection, push.encode());
    assert_eq!(
        served.answer(opened),
        None,
        "a sealed part it cannot open shows nothing"
    );
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
