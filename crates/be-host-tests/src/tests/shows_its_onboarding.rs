use super::*;

#[test]
fn shows_its_onboarding() {
    // With no workspace the block stack waits for an account, so the root shows its accounts,
    // filling the window it is told of: they reach past the 400 points the fixture's size once
    // gave it.
    let mut host = HostTest::signed_out();
    host.wait("Button \"Add account\"");
    let (x, _, width, _) = host.place("Button \"Add account\"");
    assert!(
        x + width > 400.0,
        "the root's accounts reach past 400 points: Add account is at {x}, {width} wide"
    );
    host.snapshot("be_root_shows_its_onboarding");
    host.close();
}
