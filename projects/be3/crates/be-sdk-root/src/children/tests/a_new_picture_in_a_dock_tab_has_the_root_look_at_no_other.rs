use super::*;

#[test]
fn a_new_picture_in_a_dock_tab_has_the_root_look_at_no_other() {
    let few = looked_at(2, Place::Tab);
    assert_eq!(few, looked_at(20, Place::Tab));
    assert_eq!((few.settled, few.layered), (0, 0));
}
