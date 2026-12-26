use super::*;
use crate::visits::Visits;

#[test]
fn a_new_picture_of_one_app_has_the_root_look_at_no_other() {
    let (few, many) = (looked_at(2, Place::Card), looked_at(20, Place::Card));
    // Its layer shows what it draws, so only what describes it is told.
    let own = Visits {
        described: 1,
        ..Visits::default()
    };
    assert_eq!((few, many), (own, own));
}
