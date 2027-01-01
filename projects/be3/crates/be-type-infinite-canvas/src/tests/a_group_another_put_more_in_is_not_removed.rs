use super::*;

/// Removing a group takes what its remover saw in it. With something put in it meanwhile it stays,
/// whole. Told only when both sides are merged, the group goes and what was put in it is where it
/// was before.
#[test]
fn a_group_another_put_more_in_is_not_removed() {
    let (content, ids) = squares(3);
    let (base, group) = grouped(&content, &ids[..2]);
    let remove = InfiniteCanvasOperation::Remove { ids: vec![group] };
    let remove = Canvas::edit_in(&base, &remove);
    let put = InfiniteCanvasOperation::Place {
        ids: vec![ids[2]],
        holder: Some(group),
        below: None,
    };
    let put = Canvas::edit_in(&base, &put);

    let live = edited(&base, [put.clone(), remove.clone()]);
    let (apart, _) = merged(
        &base,
        &edited(&base, [remove.clone()]),
        &edited(&base, [put]),
    );

    assert_eq!(Canvas::ids(&live), [group, ids[0], ids[1], ids[2]]);
    assert_eq!(Canvas::ids(&apart), [ids[2]]);
    assert_eq!(middle(&apart, ids[2]), (40.0, 0.0));
    assert_eq!(Canvas::ids(&edited(&base, [remove])), [ids[2]]);
}
