use super::*;

/// A display's bars are its monitor's: moved on one they stay put on the others, and stay as they
/// were left while the monitor is gone. One the dock had no bars of starts as the first is.
#[test]
fn a_display_keeps_its_own_bars_and_a_new_one_starts_like_the_first() {
    let mut fixture = Fixture::on(&[SCREEN, BESIDE], &[]);
    fixture.bars.set(vec![0]);
    fixture.show_on([(0, SCREEN)]);
    fixture.carry("bar.0", SCREEN, DockEdge::Top);
    let first = fixture.test.rect_of("bar.0");
    assert!(first.top() < 60.0, "along the top: {first:?}");

    fixture.show_on([(0, SCREEN), (1, BESIDE)]);
    let started = fixture.test.rect_of("bar.1");
    assert!(
        BESIDE.contains_rect(started) && started.top() < BESIDE.top() + 60.0,
        "the new display's is along the top too: {started:?}"
    );

    fixture.carry("bar.1", BESIDE, DockEdge::Bottom);
    let left = fixture.test.rect_of("bar.1");
    assert!(
        BESIDE.contains_rect(left) && left.bottom() > BESIDE.bottom() - 60.0,
        "moved to the foot: {left:?}"
    );
    assert_eq!(
        fixture.test.rect_of("bar.0"),
        first,
        "the first's stays put"
    );

    fixture.show_on([(0, SCREEN)]);
    fixture.show_on([(0, SCREEN), (1, BESIDE)]);
    assert_eq!(fixture.test.rect_of("bar.1"), left, "it comes back there");
}
