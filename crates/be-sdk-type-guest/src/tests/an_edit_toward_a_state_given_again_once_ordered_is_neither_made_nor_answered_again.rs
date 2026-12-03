use super::*;

/// An edit toward a state edited by hand that a replica took, given again to the replica opened
/// next though the order already holds what it made (as a host's replay can), is neither made
/// again nor answered again.
#[test]
fn an_edit_toward_a_state_given_again_once_ordered_is_neither_made_nor_answered_again() {
    let mut sim = Sim::<CounterContent>::new(1, counter_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.operate(0, 1, Counter::add(3));
    sim.settle();
    let base = sim.content(0);
    let mut wanted = base.clone();
    be_block_content::LiveEdit::apply(&mut wanted, &Counter::add(1));
    let edit = FromEditor::EditToward {
        id: 7,
        base: base.encode(),
        wanted: wanted.encode(),
    };
    sim.send_from_editor(0, 1, edit.clone());
    sim.settle();
    assert_eq!(count(&sim.content(0)), 4);
    let answered = |received: &[ToEditor]| {
        received
            .iter()
            .filter(|message| matches!(message, ToEditor::EditedToward { id: 7, .. }))
            .count()
    };
    assert_eq!(answered(&sim.take_received(0, 1)), 1);

    // Given again as the last edit, as a host that counted one fewer of them journaled would,
    // though the order holds it.
    assert_eq!(sim.devices[0].status.journaled_taken, 2, "both edits are in the order");
    sim.devices[0].status.journaled_taken -= 1;
    sim.given_again.push((1, edit));
    sim.reopen(0);
    assert_eq!(answered(&sim.take_received(0, 1)), 0, "answered once");
    assert_eq!(count(&sim.content(0)), 4, "made once");
}
