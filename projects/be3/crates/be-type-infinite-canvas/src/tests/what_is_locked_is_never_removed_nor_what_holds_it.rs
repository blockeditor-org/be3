use super::*;

#[test]
fn what_is_locked_is_never_removed_nor_what_holds_it() {
    let (content, ids) = squares(4);
    let (content, inner) = grouped(&content, &ids[..2]);
    let (content, outer) = grouped(&content, &[inner, ids[2]]);
    let locking = |content: &CanvasContent, id: Uuid| {
        let mut locked = found(content, id);
        locked.locked = true;
        let entities = vec![locked];
        canvas_run(content, InfiniteCanvasOperation::Update { entities })
    };
    let removed = |content: &CanvasContent, ids: &[Uuid]| {
        let ids = ids.to_vec();
        Canvas::ids(&canvas_run(
            content,
            InfiniteCanvasOperation::Remove { ids },
        ))
    };

    let one = locking(&content, ids[0]);
    assert_eq!(removed(&one, &[outer]), [outer, inner, ids[0], ids[3]]);
    assert_eq!(removed(&one, &ids), [outer, inner, ids[0]]);

    let group = locking(&content, inner);
    let kept = [outer, inner, ids[0], ids[1], ids[3]];
    assert_eq!(removed(&group, &[outer]), kept);
    assert_eq!(removed(&group, &[ids[0]]), Canvas::ids(&group));
}
