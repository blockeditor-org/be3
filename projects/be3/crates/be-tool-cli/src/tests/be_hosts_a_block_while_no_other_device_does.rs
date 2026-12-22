use super::*;

use be_type_example_counter::CounterContent;
use be_wasm_password::Password;

/// `be BLOCK host` (projects/be3/guides/apps/runtime.md, "Headless") hosts a block with no
/// display: be-root, run without a UI, has the stack's instance sign in as another device of
/// the account and run the counter's host component, which claims the lease and adds one to the
/// counter, as this device sees. It stops once asked, what the component wrote saved.
#[test]
fn be_hosts_a_block_while_no_other_device_does() {
    manifests();
    // Both devices run the staged type modules: a session names as its host only one running the
    // build of the type it speaks.
    let server = be_host_server::testing::Server::start();
    let counter = server.account("Counter");
    let harness = be_host_stack::testing::Harness::start(be_host_stack::testing::SignIn {
        url: server.url(),
        account: counter.id,
        token: server.token(counter.id),
        email: counter.email,
    });
    harness.connect();
    be_host_stack::wait_until("knew the counter type", |_| {
        be_host_stack::is_known(CounterContent::CONTENT_TYPE).then_some(())
    });
    let block = Uuid::now_v7();
    be_host_stack::create(
        block,
        CounterContent::CONTENT_TYPE,
        BlockParent::Root,
        BlockMetadata::default(),
        None,
        false,
    );
    be_host_stack::flush_and_send();
    be_host_stack::hold(block, CounterContent::CONTENT_TYPE);
    be_host_stack::wait_until("listed the counter", |shared| {
        shared.graph.get(block).map(|_| ())
    });

    let task = be_wasm_stack_api::HostTask {
        server: harness.url().to_owned(),
        gateway: None,
        token: Password::from(harness.token().to_owned()),
        account: harness.account().into_bytes(),
        organization: harness.organization().into_bytes(),
        identity: Password::new(harness.identity().to_vec()),
        block: block.into_bytes(),
        block_type: CounterContent::CONTENT_TYPE.into_bytes(),
    };
    let directory = std::env::temp_dir().join(format!("be-hosting-{}", Uuid::new_v4().simple()));
    let (started, starting) = std::sync::mpsc::channel();
    let kept = directory.clone();
    let hosted = std::thread::spawn(move || {
        let hosting = crate::hosting::Hosting::start(&task, &kept)?;
        started.send(hosting.stopper()).expect("the test waits");
        let mut told = Vec::new();
        hosting.run(|said| told.push(said.to_owned()))?;
        Ok::<_, String>(told)
    });
    let Ok(stopper) = starting.recv() else {
        panic!("be-root did not start: {:?}", hosted.join());
    };
    be_host_stack::wait_until("the host component added one", |_| {
        be_host_stack::content(block)
            .and_then(|content| CounterContent::decode(content.bytes()).ok())
            .is_some_and(|counter| counter.root().value() >= 1)
            .then_some(())
    });
    stopper.stop();
    let told = hosted
        .join()
        .expect("the host ends")
        .expect("the host runs");
    assert!(
        told.iter().any(|said| said == "hosting"),
        "it said it hosts: {told:?}"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
