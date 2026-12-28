use super::*;

/// Two settings blocks of one account may each name a profile for this device: asked for one after
/// the other, each would let go of the other, for as long as neither is known.
#[test]
fn profiles_named_by_settings_not_merged_yet_are_asked_for_together() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let cache = RefCell::new(Cache::default());
    let (one, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
    for _ in 0..2 {
        for profile in [one, other] {
            assert_eq!(Stack(&cache).settings_profile(profile), None);
        }
    }
    let wanted = be_host_stack::wanted(be_host_stack::Owner::Profile);
    assert_eq!(wanted, [one, other].map(be_host_stack::Query::Block));
}
