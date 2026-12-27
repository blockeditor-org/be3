use super::*;

#[test]
fn a_docked_child_whose_place_another_editor_takes_closes() {
    // It is the harness that checks which editors are there once the tabs name others.
    looked_at(2, Place::TakenTab);
}
