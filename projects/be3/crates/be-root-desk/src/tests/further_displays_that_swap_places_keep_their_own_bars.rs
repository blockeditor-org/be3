use super::*;

const THIRD: Rect = Rect::from_min_max(Pos2::new(1500.0, 100.0), Pos2::new(2100.0, 600.0));

#[test]
fn further_displays_that_swap_places_keep_their_own_bars() {
    let mut fixture = Fixture::on(&[SCREEN, BESIDE, THIRD], &[]);
    fixture.carry("bar.1", BESIDE, DockEdge::Top);
    let mut swapped = shown([(0, SCREEN), (1, BESIDE), (2, THIRD)]);
    let (one, two) = (swapped[1].name.clone(), swapped[2].name.clone());
    (swapped[1].name, swapped[2].name) = (two, one);
    fixture
        .around
        .update(|around| around.displays.clone_from(&swapped));
    fixture.test.settle();
    let (first, second) = (
        fixture.test.rect_of("bar.1"),
        fixture.test.rect_of("bar.2"),
    );
    assert!(
        THIRD.contains_rect(first) && first.top() < THIRD.top() + 60.0,
        "along the top of its monitor, now the third: {first:?}"
    );
    assert!(
        BESIDE.contains_rect(second) && second.bottom() > BESIDE.bottom() - 60.0,
        "along the foot of its own, now the second: {second:?}"
    );
}
