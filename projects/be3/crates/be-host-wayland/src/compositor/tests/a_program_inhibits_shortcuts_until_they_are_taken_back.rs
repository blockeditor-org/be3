use super::*;

#[test]
fn a_program_inhibits_shortcuts_until_they_are_taken_back() {
    let mut harness = Harness::new();
    let _keyboard = harness.client.keyboard();
    let (window, id) = harness.open();
    harness.click(id);
    let _inhibitor = harness.client.inhibit_shortcuts(&window.surface);
    harness.settle();
    let inhibits = |harness: &mut Harness| {
        let listed = harness.compositor().windows().list().get_untracked()[0].inhibits_shortcuts;
        (harness.client.received.protocols.inhibitor_active, listed)
    };
    assert_eq!(inhibits(&mut harness), (Some(true), true));

    // The host took Super+Escape.
    harness.take_key(id, Key::Escape);
    harness.settle();
    assert_eq!(inhibits(&mut harness), (Some(false), false));
}
