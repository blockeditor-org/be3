use be_wasm_host_types::{PushEndpoint, PushService};
use be_wasm_stack_api::{DevWorkspace, DeviceClass, StartConfig, stack::embed as stack};

use super::*;

/// The endpoint a browser made is registered with the account's server, and forgotten again. The
/// core is told of each once the server answered, in the step that takes the answer in, where the
/// core is stepped too; and the instance goes on.
#[test]
fn the_stacks_instance_registers_a_push_endpoint_with_its_server_and_forgets_it() {
    be_lib_build_id::install("test");
    let server = be_host_server::testing::Server::start();
    let ada = server.account("Ada");
    let directory = std::env::temp_dir().join(format!(
        "be-host-stack-instance-registers-push-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let mut served = Served::reaching(
        directory.clone(),
        Some(Arc::new(be_lib_net::Native::default())),
    );
    let config = StartConfig {
        dev_workspace: Some(DevWorkspace {
            server: Some(server.url()),
            token: Some(server.token(ada.id)),
        }),
        device: DeviceClass::Desktop,
        desktop: false,
        device_name: "Desktop".to_owned(),
        background: false,
        apps: Vec::new(),
        // Its calls greet the server with its build, which is the server's.
        build: Some(r#"{"id":"test"}"#.to_owned()),
    };
    start_and_open(&mut served, config);

    let address = "https://fcm.googleapis.com/fcm/send/ada".to_owned();
    let endpoint = PushEndpoint {
        service: PushService::WebPush,
        address: address.clone(),
        p256dh: be_lib_web_push::DeviceKeys::generate().public(),
        auth: vec![7; 16],
    };
    let registered = stack::register_push(&mut served.connection, endpoint);
    assert_eq!(served.answer(registered), Ok(()));
    assert_eq!(server.push_addresses(ada.id), [address.clone()]);

    let forgotten = stack::unregister_push(&mut served.connection, address);
    assert_eq!(served.answer(forgotten), Ok(()));
    assert!(server.push_addresses(ada.id).is_empty());
    // It runs on, and answers what it is asked next.
    let key = stack::push_key(&mut served.connection);
    assert!(served.answer(key).is_ok_and(|key| key.len() == 65));
    drop(served);
    let _ = std::fs::remove_dir_all(&directory);
}
