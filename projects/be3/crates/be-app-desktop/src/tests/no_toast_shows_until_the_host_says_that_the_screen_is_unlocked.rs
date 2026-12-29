use super::*;

#[test]
fn no_toast_shows_until_the_host_says_that_the_screen_is_unlocked() {
    let mut fixture = Fixture::away_from_linux();
    fixture.settle();
    fixture.notify(&[notification(1, "Mail", "From Ada", "")]);
    assert!(!fixture.test.shown(&toast(1)), "the screen may be locked");

    fixture.test.set_watched::<ScreenLockedWatch>(&false);
    fixture.settle();
    assert!(fixture.test.shown(&toast(1)));
}
