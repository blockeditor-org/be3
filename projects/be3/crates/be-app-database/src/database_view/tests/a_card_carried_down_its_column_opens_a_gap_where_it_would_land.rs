use std::time::Duration;

use super::*;

#[test]
fn a_card_carried_down_its_column_opens_a_gap_where_it_would_land() {
    let Board { mut fixture, .. } = board(&[("A", false), ("B", false), ("C", false), ("D", true)]);
    let [a, b, c, d] = [0, 1, 2, 3].map(|index| fixture.row(index));
    let card = |row: ObjectId| format!("database-view.card.{}.lines", row.as_uuid());
    let rested = fixture.harness.rect_of(&card(a));
    let next = fixture.harness.rect_of(&card(b));
    let passed = fixture.harness.rect_of(&card(c));

    let below = passed.center() - Vec2::new(0.0, 4.0);
    fixture.lift(rested.center(), below);
    fixture.harness.record();
    for _ in 0..3 {
        fixture.harness.advance(Duration::from_millis(50));
        fixture.harness.run();
        fixture.harness.run();
        fixture.harness.record();
    }
    assert_eq!(
        fixture.order(),
        vec![a, b, c, d],
        "nothing is committed while the card is carried"
    );
    let ghost = fixture.harness.rect_of("database-view.card-ghost");
    assert!(
        ghost.contains(below),
        "the carried card's preview follows the pointer"
    );
    assert_eq!(
        [a, b].map(|row| fixture.harness.rect_of(&card(row)).top()),
        [rested.top(), next.top()],
        "the card stays in its place, and so does the one it passed"
    );
    let gliding = fixture.harness.rect_of(&card(c));
    assert!(
        gliding.top() > (passed.top() + passed.top() + next.top() - rested.top()) / 2.0,
        "the card it would land before glides down, but is at {gliding:?}, from {passed:?}"
    );

    fixture.put(below);
    fixture.harness.record();
    fixture
        .harness
        .snapshot("a_card_carried_down_its_column_opens_a_gap_where_it_would_land");
    assert_eq!(fixture.order(), vec![b, a, c, d]);
    assert_eq!(
        fixture.data().selected_row(),
        None,
        "dropping a card does not open it"
    );
    assert!(fixture.harness.rect_of(&card(a)).top() < fixture.harness.rect_of(&card(c)).top());
}
