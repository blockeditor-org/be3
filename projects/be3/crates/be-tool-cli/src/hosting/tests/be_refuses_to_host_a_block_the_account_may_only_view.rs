use super::*;

/// An agent given View on a block cannot host it: `be BLOCK host` ends, saying it needs Edit.
#[test]
fn be_refuses_to_host_a_block_the_account_may_only_view() {
    let device = Device::start();
    let block = device.make(CounterContent::CONTENT_TYPE);
    let (agent, credentials) = tokio::runtime::Runtime::new()
        .expect("a runtime starts")
        .block_on(be_host_stack::create_agent("Helper".to_owned()))
        .expect("the agent is made");
    let (shared, sharing) = mpsc::channel();
    be_host_stack::set_access(
        block,
        agent,
        be_block_graph::Access::View,
        move |answered| {
            let _ = shared.send(answered);
        },
    );
    sharing
        .recv()
        .expect("the server answers")
        .expect("the block is shared");
    let phrase = be_block_keys::RecoveryPhrase::parse(&credentials.phrase).expect("a phrase");
    let task = HostTask {
        token: Password::from(credentials.token.clone()),
        account: agent.into_bytes(),
        identity: Password::new(phrase.secret().to_bytes().to_vec()),
        ..device.task(block, CounterContent::CONTENT_TYPE)
    };
    assert_eq!(
        fails(task),
        "Hosting a block needs Edit on it, which this account lacks"
    );
}
