use super::*;

#[test]
fn a_child_a_dock_keeps_unplaced_costs_a_frame_nothing() {
    // Kept anew by every settle, it changes nothing the next one would go by.
    assert_eq!(looked_at(2, Place::HiddenTab).settled, 0);
}
