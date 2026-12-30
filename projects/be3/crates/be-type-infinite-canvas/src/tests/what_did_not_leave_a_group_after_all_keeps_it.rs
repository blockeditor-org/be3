use super::what_a_newer_build_makes_of_points_or_of_what_it_holds_has_a_box_around_that::later;
use super::*;

/// A group goes once all it held is moved out of it. Whatever refuses the move, what it was to move
/// is still there, in the group it was in.
#[test]
fn what_did_not_leave_a_group_after_all_keeps_it() {
    let (content, ids) = squares(3);
    let [thing, other, deep] = ids[..] else {
        panic!("three squares");
    };
    let (content, inner) = grouped(&content, &[thing]);
    let (content, outer) = grouped(&content, &[inner]);
    let (content, target) = grouped(&content, &[other]);
    let (mut base, mut lowest) = (content, None);
    let mut top = deep;
    for _ in 0..28 {
        let (next, group) = grouped(&base, &[top]);
        lowest = lowest.or(Some(group));
        (base, top) = (next, group);
    }

    let place = |ids: Vec<Uuid>, holder: Option<Uuid>| InfiniteCanvasOperation::Place {
        ids,
        holder,
        below: None,
    };
    let into_target = place(vec![inner], Some(target));
    let id = Uuid::from_u128(77);
    let with_other = InfiniteCanvasOperation::Group {
        id,
        ids: vec![inner, other],
    };
    let apart = InfiniteCanvasOperation::Ungroup { ids: vec![inner] };

    let without_target = InfiniteCanvasOperation::Remove { ids: vec![target] };
    let without_target = canvas_run(&base, without_target);
    let target_deep = canvas_run(&base, place(vec![target], lowest));
    for (told, meanwhile, operation) in [
        ("the target is deleted", &without_target, &into_target),
        ("the target is deleted", &without_target, &with_other),
        ("the target is too deep", &target_deep, &into_target),
        ("the target is too deep", &target_deep, &with_other),
        ("the target is newer", &later(&base, target), &into_target),
        ("the target is newer", &later(&base, target), &with_other),
        ("what moves is newer", &later(&base, inner), &into_target),
        ("what moves is newer", &later(&base, inner), &with_other),
        ("what moves is newer", &later(&base, thing), &apart),
    ] {
        let after = edited(meanwhile, [Canvas::edit_in(&base, operation)]);
        let holders: Vec<Uuid> = Canvas::holders(&after, thing).collect();
        assert_eq!(holders, [inner, outer], "{told}: {operation:?}");
    }
}
