use super::*;

#[test]
fn removing_an_agent_the_server_no_longer_has_succeeds() {
    let harness = Harness::start();
    harness.connect();
    assert_eq!(
        runtime().block_on(remove_block_agent(Uuid::new_v4())),
        Ok(()),
        "an agent already gone is as removed as asked"
    );
}
