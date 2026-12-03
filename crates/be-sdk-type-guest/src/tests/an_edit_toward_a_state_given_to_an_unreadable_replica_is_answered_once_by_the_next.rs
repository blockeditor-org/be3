use super::*;

/// An edit toward a state edited by hand that reaches a replica that cannot read its content is
/// not answered there (its editor hears the content will not open, which its host takes as the
/// edit refused); given again to the replica opened next, it is made once and answered once.
#[test]
fn an_edit_toward_a_state_given_to_an_unreadable_replica_is_answered_once_by_the_next() {
    let mut sim = Sim::<CounterContent>::new(2, counter_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, Counter::add(3));
    sim.settle();
    sim.close(0);
    let base = sim.head_content();
    let mut wanted = base.clone();
    be_block_content::LiveEdit::apply(&mut wanted, &Counter::add(1));
    let edit = FromEditor::EditToward {
        id: 7,
        base: base.encode(),
        wanted: wanted.encode(),
    };

    sim.unreadable_loads = 1;
    sim.open(1);
    sim.attach(1, 2, true);
    sim.send_from_editor(1, 2, edit.clone());
    sim.settle();
    let received = sim.take_received(1, 2);
    assert!(
        !received
            .iter()
            .any(|message| matches!(message, ToEditor::EditedToward { .. })),
        "a replica that cannot read answers nothing: {received:?}"
    );
    assert!(
        received
            .iter()
            .any(|message| matches!(message, ToEditor::Failed(_))),
        "its editor hears it will not open: {received:?}"
    );
    sim.close(1);

    sim.open(1);
    sim.attach(1, 2, true);
    sim.send_from_editor(1, 2, edit);
    sim.settle();
    let answers: Vec<_> = sim
        .take_received(1, 2)
        .into_iter()
        .filter(|message| matches!(message, ToEditor::EditedToward { .. }))
        .collect();
    assert!(
        matches!(answers.as_slice(), [ToEditor::EditedToward { id: 7, result: Ok(()) }]),
        "{answers:?}"
    );
    assert_eq!(count(&sim.content(1)), 4, "made once");
}
