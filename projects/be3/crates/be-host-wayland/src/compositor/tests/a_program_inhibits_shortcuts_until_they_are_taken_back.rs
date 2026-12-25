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

    // A key the host takes takes nothing back.
    harness.take_key(id, Key::ArrowUp);
    harness.settle();
    assert_eq!(inhibits(&mut harness), (Some(true), true));
    let taken_back = (Input::PointerUnlocked, Instant::now());
    (harness.compositor().windows()).deliver(id, [taken_back], None);
    harness.settle();
    assert_eq!(inhibits(&mut harness), (Some(false), false));
    harness.click(id);
    harness.settle();
    assert_eq!(inhibits(&mut harness), (Some(true), true));
}
