use be_sdk_beui::beui::Modifiers;

use super::*;

const MOVE: Modifiers = Modifiers {
    ctrl: true,
    shift: true,
    ..Modifiers::NONE
};

#[test]
fn ctrl_shift_and_an_arrow_move_a_card_and_a_list_row() {
    let Board {
        mut fixture,
        status,
        done,
    } = board(&[("A", false), ("B", false), ("C", false), ("D", true)]);
    let [a, b, c, d] = [0, 1, 2, 3].map(|index| fixture.row(index));
    fixture.harness.click(fixture.card(0));
    fixture.harness.settle();

    fixture.harness.key(Key::ArrowDown, MOVE);
    fixture.harness.settle();
    assert_eq!(fixture.order(), vec![b, a, c, d], "down its column");
    fixture.harness.key(Key::ArrowDown, MOVE);
    fixture.harness.settle();
    assert_eq!(
        fixture.order(),
        vec![b, c, a, d],
        "and again, the focus still on it"
    );
    fixture.harness.key(Key::ArrowRight, MOVE);
    fixture.harness.settle();
    assert_eq!(
        fixture.database().rows.get(a).unwrap().value(status),
        Some(&DatabaseValue::Enum(done)),
        "into the column beside it"
    );

    fixture.edit(&DatabaseView::set_group_by(Database::VIEW_ID, None));
    fixture.edit(&DatabaseView::set_kind(
        Database::VIEW_ID,
        DatabaseViewKind::List,
    ));
    fixture.harness.settle();
    let before = fixture.order();
    fixture
        .harness
        .click(format!("database-view.list.row.{}", before[1].as_uuid()));
    fixture.harness.settle();
    fixture.harness.key(Key::ArrowUp, MOVE);
    fixture.harness.settle();
    assert_eq!(
        fixture.order(),
        vec![before[1], before[0], before[2], before[3]],
        "a row of the list moves the same way"
    );
}
