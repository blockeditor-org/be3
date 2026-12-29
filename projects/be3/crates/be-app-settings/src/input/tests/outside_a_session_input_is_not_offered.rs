use super::*;
use be_sdk_beui::beui::Vec2;
use be_sdk_beui::testing::Host;

#[test]
fn outside_a_session_input_is_not_offered() {
    let mut elsewhere = open(Host::default());
    assert!(
        !elsewhere.shown("input.layout"),
        "only a Linux session takes input settings"
    );
    assert!(!elsewhere.shown("input.remaps"));
    elsewhere.snapshot("outside_a_session_input_is_not_offered");

    let mut session = editor(Vec::new());
    session.set_size(Vec2::new(800.0, 1400.0));
    session.run();
    assert!(session.shown("input.layout"));
    assert!(session.shown("input.remaps"));
}
