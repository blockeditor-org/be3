use super::*;

#[test]
fn shows_its_onboarding() {
    // With no workspace the block stack waits for an account, so the root shows its welcome,
    // filling the window it is told of: it reaches past the 400 points the fixture's size once
    // gave it.
    let mut host = HostTest::signed_out();
    host.wait("#welcome.link");
    let (x, _, width, _) = host.place("#welcome.link");
    assert!(
        x + width > 400.0,
        "the root's welcome reaches past 400 points: Open a link is at {x}, {width} wide"
    );
    host.snapshot("be_root_shows_its_onboarding");
    host.close();
}
