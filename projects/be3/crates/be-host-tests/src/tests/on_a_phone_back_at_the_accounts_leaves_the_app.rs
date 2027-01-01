use super::*;
use beui_layer_drive::Reply;

/// The root's welcome covers all it shows while nobody is signed in, and is nowhere to go back
/// from.
#[test]
fn on_a_phone_back_at_the_accounts_leaves_the_app() {
    let mut host = HostTest::signed_out();
    host.become_a_phone("390x844");
    host.wait("#welcome.device");
    assert!(
        matches!(host.driven().request(&["back"]), Ok(Reply::Error(_))),
        "a phone's back leaves the app"
    );
    host.close();
}
