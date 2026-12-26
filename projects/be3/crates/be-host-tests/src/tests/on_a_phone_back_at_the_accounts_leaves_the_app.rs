use super::*;
use beui_layer_drive::Reply;

/// The root's accounts cover all it shows while nobody is signed in, and are nowhere to go back
/// from.
#[test]
fn on_a_phone_back_at_the_accounts_leaves_the_app() {
    let mut host = HostTest::signed_out();
    host.run(&["resize", "390x844"]);
    host.wait("Button \"Add account\"");
    assert!(
        matches!(host.driven().request(&["back"]), Ok(Reply::Error(_))),
        "a phone's back leaves the app"
    );
    host.close();
}
