use super::*;
use crate::Place;

/// Each replica refuses what another build may send: a place that names no list, which would land
/// in whatever list the thing is in, and a list for what is the same in every one.
#[test]
fn a_place_is_set_for_a_list_and_nothing_else_is() {
    let (plane, [_, _, cup]) = plane();
    let told = |change: Change, told: Option<Place>| match change {
        Change::Set {
            object,
            field,
            value,
            ..
        } => Change::Set {
            object,
            field,
            list: told,
            value,
        },
        other => other,
    };
    let list = Thing::INSIDE.of(ObjectId::ROOT);
    let untold = told(slid(cup, ObjectId::ROOT, 50), None);
    let named = Thing::NAME.set(cup, &"mug".to_owned());

    assert_eq!(after(&plane, [untold]), plane);
    assert_eq!(after(&plane, [told(named, Some(list))]), plane);
}
