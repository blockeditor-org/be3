use super::*;

const SECOND: u64 = BARS + 1;

/// A bar let go of over another display's edge is on that display from then on, beside its own
/// bars, whichever way it goes; while the display it was moved to is gone it is on the one it was
/// declared on.
#[test]
fn a_bar_dragged_to_another_display_stays_there_and_comes_home_without_it() {
    let mut fixture = Fixture::on(&[SCREEN, BESIDE], &[]);
    fixture.carry("bar.0", BESIDE, DockEdge::Top);
    let moved = fixture.test.rect_of("bar.0");
    assert!(
        BESIDE.contains_rect(moved) && moved.top() < BESIDE.top() + 60.0,
        "along the top of the second display: {moved:?}"
    );
    assert_eq!(fixture.layout.bar_display(&BARS), Some(1));
    fixture
        .test
        .snapshot("a_bar_dragged_to_the_top_of_another_display");

    fixture.show_on([(0, SCREEN)]);
    let home = fixture.test.rect_of("bar.0");
    assert!(
        SCREEN.contains_rect(home),
        "home without that display: {home:?}"
    );
    assert!(!fixture.test.shown("bar.1"), "whose own bar is on none");
    assert_eq!(fixture.layout.bar_display(&SECOND), None);

    fixture.show_on([(0, SCREEN), (1, BESIDE)]);
    assert_eq!(fixture.test.rect_of("bar.0"), moved, "and back with it");

    fixture.carry("bar.1", SCREEN, DockEdge::Top);
    let second = fixture.test.rect_of("bar.1");
    assert!(SCREEN.contains_rect(second), "{second:?}");
    assert_eq!(fixture.layout.bar_display(&SECOND), Some(0));
}
