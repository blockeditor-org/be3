use super::*;

/// `be BLOCK host` (projects/be3/guides/apps/runtime.md, "Headless") hosts a block with no
/// display: be-root, run without a UI, has the stack's instance sign in as another device of
/// the account and run the counter's host component, which claims the lease and adds one to the
/// counter, as this device sees. Asked to stop as it hosts, it answers once the component ended
/// and what it wrote is saved, and says nothing is left to send.
#[test]
fn be_hosts_a_block_while_no_other_device_does() {
    let device = Device::start();
    let block = device.make(CounterContent::CONTENT_TYPE);
    be_host_stack::hold(block, CounterContent::CONTENT_TYPE);
    be_host_stack::wait_until("listed the counter", |shared| {
        shared.graph.get(block).map(|_| ())
    });
    let hosted = Hosted::start(device.task(block, CounterContent::CONTENT_TYPE));
    hosted.tells("Hosting here now");
    let count = || {
        be_host_stack::content(block)
            .and_then(|content| CounterContent::decode(content.bytes()).ok())
            .map(|counter| counter.root().value())
    };
    be_host_stack::wait_until("the host component added one", |_| {
        (count()? >= 1).then_some(())
    });
    hosted.stopper.stop();
    let (told, ended) = hosted.ends();
    assert_eq!(
        (told, ended),
        (Vec::new(), Ok(None)),
        "all it wrote is saved"
    );
    assert_eq!(count(), Some(1));
}
