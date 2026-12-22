use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

#[test]
fn enter_in_the_organization_connects_to_it() {
    let mut boat = Boat::new();
    boat.test.click("boat.sign-in.key");
    boat.test.type_text(boat.secret);
    boat.test.click("boat.sign-in.organization");
    boat.test.type_text("harbour");
    boat.test.key(Key::Enter, Modifiers::NONE);

    let me = boat.fetch();
    assert_eq!(me.request.url, "https://boat.dev/api/v1/me");
    assert_eq!(
        me.request.header_value("X-Boat-Org"),
        Some("harbour"),
        "the key is checked with the organization just typed"
    );
}
