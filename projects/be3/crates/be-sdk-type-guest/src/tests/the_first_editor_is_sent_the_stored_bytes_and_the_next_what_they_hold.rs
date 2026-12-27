use super::*;

/// The host's own editor, there before any other, is sent no snapshot and takes nothing from them.
#[test]
fn the_first_editor_is_sent_the_stored_bytes_and_the_next_what_they_hold() {
    let (mut sim, stored) = opened_on_a_form_of_its_own(1);
    let host = be_sdk_type_api::HOST_EDITOR;
    sim.attach(0, host, true);
    sim.attach(0, 1, true);
    sim.attach(0, 2, true);
    let to_host = sim.take_received(0, host);
    assert!(
        !to_host
            .iter()
            .any(|message| matches!(message, ToEditor::Snapshot(_)))
    );
    assert_eq!(snapshot_sent(&mut sim, 0, 1), stored);
    assert_eq!(
        snapshot_sent(&mut sim, 0, 2),
        measured(1.5, 2.5),
        "the replica let go of the bytes"
    );
    for editor in [1, 2] {
        assert_eq!(
            sim.mirror(0, editor).root(),
            Measured {
                width: 1.5,
                height: 2.5
            }
        );
    }

    sim.operate(0, 1, Measured::WIDTH.set(ObjectId::ROOT, &3.5).into());
    sim.settle();
    for editor in [1, 2] {
        assert_eq!(sim.mirror(0, editor).root().width, 3.5);
    }
}
