use super::*;

/// An edit of another device's that lands before any editor is there, one the journal holds when
/// the replica opens, and content that replaces what was read.
#[test]
fn an_editor_after_an_edit_is_not_sent_the_stored_bytes() {
    let (mut sim, _) = opened_on_a_form_of_its_own(2);
    sim.open(1);
    sim.attach(1, 1, true);
    sim.operate(1, 1, Measured::WIDTH.set(ObjectId::ROOT, &3.5).into());
    sim.settle();
    sim.attach(0, 1, true);
    assert_eq!(snapshot_sent(&mut sim, 0, 1), measured(3.5, 2.5));

    sim.crash(0);
    sim.open(0);
    sim.attach(0, 2, true);
    assert_eq!(snapshot_sent(&mut sim, 0, 2), measured(3.5, 2.5));

    let (mut sim, _) = opened_on_a_form_of_its_own(1);
    assert!(sim.change(
        0,
        Change::Replace {
            bytes: measured(4.5, 5.5),
            restores: false
        }
    ));
    sim.settle();
    sim.attach(0, 1, true);
    assert_eq!(snapshot_sent(&mut sim, 0, 1), measured(4.5, 5.5));
}
