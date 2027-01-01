use super::*;

use crate::Entity;
use be_block_model::ObjectId;

/// Nothing turns a holder yet, but one that is turned turns what it holds, and what is put in it or
/// moved there goes where it is seen to go.
#[test]
fn what_a_turned_holder_holds_is_turned_with_it() {
    let (content, ids) = squares(3);
    let (content, group) = grouped(&content, &ids[..2]);
    let quarter = std::f32::consts::FRAC_PI_2;
    let turn = Entity::ROTATION.set_in_list(
        Canvas::ENTITIES.of(ObjectId::ROOT),
        ObjectId::from_uuid(group),
        &quarter,
    );
    let turned = edited(&content, [turn.into()]);
    let near = |content: &CanvasContent, id: Uuid, x: f32, y: f32| {
        let at = middle(content, id);
        assert!(
            (at.0 - x).abs() < 0.001 && (at.1 - y).abs() < 0.001,
            "{at:?}"
        );
    };
    near(&turned, ids[0], 10.0, -10.0);
    near(&turned, ids[1], 10.0, 10.0);
    assert_eq!(found(&turned, ids[1]).transform().rotation, quarter);

    let moved = edited(&turned, [moving(&turned, ids[1], 5.0, 0.0)]);
    near(&moved, ids[1], 15.0, 10.0);

    let put = InfiniteCanvasOperation::Place {
        ids: vec![ids[2]],
        holder: Some(group),
        below: None,
    };
    let put = canvas_run(&turned, put);
    near(&put, ids[2], 40.0, 0.0);
    assert_eq!(found(&put, ids[2]).transform().rotation, 0.0);
}
