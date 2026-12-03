use super::*;

fn edited_toward(received: &[ToEditor]) -> usize {
    received
        .iter()
        .filter(|message| matches!(message, ToEditor::EditedToward { .. }))
        .count()
}

/// An edit toward a state edited by hand that reaches a replica whose opening is not to be had
/// yet is not answered there: the host gives it again to the replica it opens next (its
/// replay), which takes it and answers it, once.
#[test]
fn an_edit_toward_a_state_given_to_a_replica_not_yet_open_is_answered_once_by_the_next() {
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

    sim.not_yet_loads = 1;
    sim.open(1);
    sim.attach(1, 2, true);
    sim.send_from_editor(1, 2, edit.clone());
    sim.settle();
    assert_eq!(
        edited_toward(&sim.take_received(1, 2)),
        0,
        "a replica waiting to open answers nothing"
    );
    sim.close(1);
    assert_eq!(edited_toward(&sim.take_received(1, 2)), 0, "nor once let go");

    sim.open(1);
    sim.attach(1, 2, true);
    sim.send_from_editor(1, 2, edit);
    sim.settle();
    let received = sim.take_received(1, 2);
    assert_eq!(edited_toward(&received), 1, "the next replica answers it once");
    assert!(
        received.iter().any(|message| matches!(
            message,
            ToEditor::EditedToward { id: 7, result: Ok(()) }
        )),
        "{received:?}"
    );
    assert_eq!(count(&sim.content(1)), 4);
}
