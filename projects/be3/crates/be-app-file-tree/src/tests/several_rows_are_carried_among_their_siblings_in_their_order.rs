use super::*;

#[test]
fn several_rows_are_carried_among_their_siblings_in_their_order() {
    let Listed {
        mut fixture,
        folder,
        inside: [first, second, third, fourth],
    } = listed();
    click_with(&mut fixture, second.id, Modifiers::NONE);
    fixture.opened();
    click_with(&mut fixture, fourth.id, Modifiers::CTRL);
    assert_eq!(
        fixture.opened(),
        Vec::<Uuid>::new(),
        "Ctrl and a click opens nothing"
    );
    fixture.test.take_block_commands();

    fixture.lift(fourth.id);
    let below_third = across(fixture.row(third.id), 0.9);
    assert!(fixture.carry(below_third), "Second goes after Third there");
    let above_first = across(fixture.row(first.id), 0.1);
    assert!(fixture.carry(above_first));
    fixture.put_down(above_first);
    let reordered = |block: Uuid, after: Option<Uuid>| {
        (
            block,
            BlockCommand::Reorder {
                parent: folder.id.into_bytes(),
                after: after.map(Uuid::into_bytes),
            },
        )
    };
    assert_eq!(
        fixture.test.take_block_commands(),
        [
            reordered(second.id, None),
            reordered(fourth.id, Some(second.id))
        ]
    );
}
