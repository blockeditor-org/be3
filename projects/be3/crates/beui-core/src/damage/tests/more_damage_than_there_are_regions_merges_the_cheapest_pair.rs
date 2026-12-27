use super::*;

#[test]
fn more_damage_than_there_are_regions_merges_the_cheapest_pair() {
    let mut damage = Damage::default();
    for column in 0..8 {
        let left = column as f32 * 30.0;
        damage.add(WindowId::MAIN, rect(left, 0.0, left + 5.0, 5.0));
    }
    damage.add(WindowId::MAIN, rect(6.0, 0.0, 10.0, 5.0));
    let region = damage
        .take()
        .of(WindowId::MAIN, rect(0.0, 0.0, 300.0, 100.0));

    assert_eq!(
        region.rects(),
        [
            rect(0.0, 0.0, 10.0, 5.0),
            rect(30.0, 0.0, 35.0, 5.0),
            rect(60.0, 0.0, 65.0, 5.0),
            rect(90.0, 0.0, 95.0, 5.0),
            rect(120.0, 0.0, 125.0, 5.0),
            rect(150.0, 0.0, 155.0, 5.0),
            rect(180.0, 0.0, 185.0, 5.0),
            rect(210.0, 0.0, 215.0, 5.0),
        ],
        "the ninth region has to join whichever of the eight it grows least"
    );
}
