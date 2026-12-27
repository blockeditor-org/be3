use super::*;

/// A block read in the background holds the bytes it was read from for a moment only.
#[test]
fn an_editor_long_after_the_opening_is_not_sent_the_stored_bytes() {
    let (mut sim, stored) = opened_on_a_form_of_its_own(1);
    sim.advance(crate::replica::STORED_FORM_KEPT - 1);
    sim.attach(0, 1, true);
    assert_eq!(snapshot_sent(&mut sim, 0, 1), stored);

    let (mut sim, _) = opened_on_a_form_of_its_own(1);
    sim.advance(crate::replica::STORED_FORM_KEPT);
    sim.attach(0, 1, true);
    assert_eq!(snapshot_sent(&mut sim, 0, 1), measured(1.5, 2.5));
}
