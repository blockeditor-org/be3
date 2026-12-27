use super::*;

/// A replica opened again is given what its order does not hold again, gestures among it: a drag,
/// an undo group and a cancelled one are what they were, not a second step of the same.
#[test]
fn a_drag_given_again_to_a_replica_opened_again_is_one_undo_step() {
    let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.stalled_submits = true;
    let gesture = |id, gesture| FromEditor::Gesture { id, gesture };
    let operate = |gesture, text: &str| FromEditor::Operate {
        gesture,
        operation: ChecklistContent::encode_operation(&add(text)),
    };
    let sent = [
        gesture(1, Gesture::Begin),
        operate(Some(1), "typed"),
        operate(Some(1), "on"),
        gesture(1, Gesture::Commit),
        gesture(2, Gesture::BeginTentative),
        operate(Some(2), "dragged"),
        operate(Some(2), "far"),
        gesture(2, Gesture::Commit),
        gesture(3, Gesture::Begin),
        operate(Some(3), "cancelled"),
        gesture(3, Gesture::Cancel),
    ];
    for message in &sent {
        sim.send_from_editor(0, 1, message.clone());
    }
    sim.settle();
    let made = ["typed", "on", "dragged", "far"];
    assert_eq!(texts(&sim.content(0)), made);

    let opening = Opening {
        content_type: ChecklistContent::CONTENT_TYPE,
        ..opening(sim.devices[0].client, None, sim.lease.clone())
    };
    sim.with_replica(0, |replica, host| replica.reopen(host, opening));
    sim.with_replica(0, |replica, host| replica.attach(host, 1, true, 0));
    for message in sent {
        sim.send_from_editor(0, 1, message);
    }
    sim.with_replica(0, |replica, host| replica.resent(host, 1));
    sim.with_replica(0, |replica, host| replica.all_resent(host));
    sim.settle();
    assert_eq!(texts(&sim.content(0)), made);
    let mut seen = Vec::new();
    while sim.change(0, Change::Undo) {
        seen.push(texts(&sim.content(0)).join(" "));
    }
    assert_eq!(seen, ["typed on", ""]);
}
