use super::*;

/// A group holds something: the edit that leaves it nothing removes it, and those it was alone in.
#[test]
fn the_last_thing_out_of_a_group_takes_it_along() {
    let (content, ids) = squares(3);
    let (inner, first) = grouped(&content, &ids[..2]);
    let (nested, second) = grouped(&inner, &[first]);
    assert_eq!(
        Canvas::ids(&nested),
        [second, first, ids[0], ids[1], ids[2]]
    );

    let one = canvas_run(
        &nested,
        InfiniteCanvasOperation::Remove { ids: vec![ids[0]] },
    );
    assert_eq!(Canvas::ids(&one), [second, first, ids[1], ids[2]]);
    let removed = canvas_run(&one, InfiniteCanvasOperation::Remove { ids: vec![ids[1]] });
    assert_eq!(Canvas::ids(&removed), [ids[2]]);

    let place = InfiniteCanvasOperation::Place {
        ids: vec![ids[1]],
        holder: None,
        below: None,
    };
    let moved = canvas_run(&one, place);
    assert_eq!(Canvas::ids(&moved), [ids[2], ids[1]]);
    assert_eq!(middle(&moved, ids[1]), (20.0, 0.0));

    // Grouping all a group holds leaves a group in it.
    let (again, third) = grouped(&one, &[ids[1]]);
    assert_eq!(Canvas::ids(&again), [second, first, third, ids[1], ids[2]]);
}
