use super::*;

#[test]
fn two_peers_of_one_organization_share_a_counter() {
    let harness = Harness::start();
    harness.connect();
    let block = Uuid::new_v4();

    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 7);
    wait_for_count(block, 7);
    flush_and_send();
    stop();

    let elsewhere = std::env::temp_dir().join(format!("be-host-be-peer-{}", Uuid::new_v4()));
    start(Config {
        local: false,
        server_url: harness.url.clone(),
        token: harness.token.clone(),
        account: harness.account,
        organization: harness.organization,
        identity: harness.identity(),
        display_name: "Counter".to_owned(),
        email: "counter@example.com".to_owned(),
        data_dir: elsewhere.clone(),
        clock: be_block_client::Clock::real(),
    });
    open(block, CounterContent::CONTENT_TYPE);

    wait_for_count(block, 7);
    stop_and_wait();
    let _ = std::fs::remove_dir_all(&elsewhere);
}
