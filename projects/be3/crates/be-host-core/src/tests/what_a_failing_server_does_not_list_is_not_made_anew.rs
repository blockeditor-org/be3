use super::*;

/// A device that kept nothing of its blocks asks the server for the session its settings name, and
/// the server's store fails: that is said, and once the server answers, the session shows as it was.
#[test]
fn what_a_failing_server_does_not_list_is_not_made_anew() {
    let harness = be_host_testing::Harness::start();
    let relay = harness.server().relay();
    let url = format!("http://{}", relay.address());
    let data = kept_account_at(&harness, url.clone());
    let mut core = started(&data, String::new());
    let settings = settings_of(&mut core);
    let session = core.showing().expect("a session shows");
    be_host_stack::flush_and_send();
    core.stop();
    be_host_stack::stop_and_wait();
    drop(core);
    let kept = be_wasm_stack_api::Keeps::Organization(be_wasm_stack_api::KeptOrganization {
        account: harness.account().into_bytes(),
        organization: harness.organization().into_bytes(),
    });
    let config = be_host_stack::Config {
        server_url: url,
        ..harness.config(be_host_stack::instance::DATA.into())
    };
    be_host_stack::start_over(&config, kept).expect("what the device kept goes");

    harness
        .server()
        .fail_reads(Some(std::sync::Arc::new(move |query| {
            match query {
                be_block_protocol::Query::Blocks { blocks, .. } => blocks.contains(&session),
                // What is in the settings, the session among it.
                be_block_protocol::Query::Tree { .. } => true,
                _ => false,
            }
        })));
    let mut core = started(&data, String::new());
    let view = opens(&mut core, |view| {
        matches!(view.opening, Some(Opening::Failed(_)))
    });
    let Some(Opening::Failed(failure)) = view.opening else {
        unreachable!()
    };
    assert_eq!(failure.detail, "Couldn't load this block");

    harness.server().fail_reads(None);
    be_host_stack::refetch(be_host_stack::Query::Block(session));
    assert_eq!(settings_of(&mut core), settings);
    assert_eq!(core.showing(), Some(session));
    let _ = std::fs::remove_dir_all(&data);
}
