use be_sdk_api::Watched;

/// Whoever runs the block stack (the stack's instance) publishes what its editors watch of the
/// account through the state it shares (`StackState::serve_open`): its contacts, where
/// its workspaces came from, storage and mutes, so an editor the instance serves hears them.
#[test]
fn the_open_organization_publishes_what_its_editors_watch_of_the_account() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let store = be_host_stack::accounts::AccountStore::open(":memory:").expect("the accounts open");
    let mut state = crate::StackState::open(store, false).expect("the stack's state opens");
    let published = || {
        be_host_base::watches::published()
            .into_iter()
            .map(|(open, _)| open)
            .collect::<Vec<_>>()
    };
    let watched = [
        be_sdk_api::ContactsWatch::OPEN,
        be_sdk_api::CameFromWatch::OPEN,
        be_sdk_api::StorageUsageWatch::OPEN,
        be_sdk_api::MutesWatch::OPEN,
    ];
    assert!(watched.iter().all(|open| !published().contains(open)));
    state.serve_open(&be_host_stack::Changes::everything());
    for open in watched {
        assert!(
            published().contains(&open),
            "{open:?} is published: {:?}",
            published()
        );
    }
}
