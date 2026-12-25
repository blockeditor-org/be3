use super::*;

#[test]
fn a_monitor_away_at_a_restart_has_its_bars_where_they_were_once_back() {
    let mut fixture = Fixture::on(&[SCREEN, BESIDE], &[]);
    fixture.carry("bar.1", BESIDE, DockEdge::Top);
    fixture.carry("bar.0", BESIDE, DockEdge::Bottom);
    let left = ["bar.0", "bar.1"].map(|bar| fixture.test.rect_of(bar));
    assert!(left.iter().all(|bar| BESIDE.contains_rect(*bar)));
    let saved = fixture.layout.snapshot();

    let mut fixture = Fixture::on(&[SCREEN, BESIDE], &[]);
    fixture.show_on([(0, SCREEN)]);
    fixture.layout.restore(saved);
    fixture.test.settle();
    let home = fixture.test.rect_of("bar.0");
    assert!(SCREEN.contains_rect(home), "home meanwhile: {home:?}");
    assert!(!fixture.test.shown("bar.1"));

    fixture.show_on([(0, SCREEN), (1, BESIDE)]);
    let back = ["bar.0", "bar.1"].map(|bar| fixture.test.rect_of(bar));
    assert_eq!(back, left);
}
