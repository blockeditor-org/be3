/// What was said of the account being a guest (`set_guest`) goes with the stack it was said
/// for: a stack started anew, for whatever organization, makes its settings as no guest's
/// until the state says otherwise, so a test that left it said cannot change what the next
/// makes.
#[test]
fn a_stack_started_anew_is_no_guests_until_said() {
    be_host_stack::set_guest(true);
    let harness = be_host_testing::Harness::start();
    harness.connect();
    assert!(!be_host_stack::guest());
}
