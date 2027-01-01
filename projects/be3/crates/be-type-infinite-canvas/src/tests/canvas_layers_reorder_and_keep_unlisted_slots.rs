use crate::{
    CanvasContent, CanvasEntity, CanvasLayerMove, CanvasPoint, CanvasShape, CanvasTransform,
    InfiniteCanvasOperation,
};
use uuid::Uuid;

fn entity(id: Uuid) -> CanvasEntity {
    let transform = CanvasTransform::new(CanvasPoint::default(), CanvasPoint::new(1.0, 1.0), 0.0);
    CanvasEntity::new(CanvasShape::Rectangle, transform).with_id(id)
}

fn run(content: &mut CanvasContent, operation: InfiniteCanvasOperation) {
    let edit = crate::Canvas::edit_in(content, &operation);
    content.apply(&edit);
}

fn canvas(ids: &[Uuid]) -> CanvasContent {
    let mut content = CanvasContent::default();
    for id in ids {
        run(
            &mut content,
            InfiniteCanvasOperation::Add {
                entity: Box::new(entity(*id)),
                pixels: None,
            },
        );
    }
    content
}

fn ids(content: &CanvasContent) -> Vec<Uuid> {
    crate::Canvas::entities(&content)
        .iter()
        .map(|entity| entity.id)
        .collect()
}

#[test]
fn canvas_layers_reorder_and_keep_unlisted_slots() {
    let [a, b, c, d] = std::array::from_fn(|_| Uuid::new_v4());
    for (movement, expected) in [
        (CanvasLayerMove::ForwardOne, [b, a, d, c]),
        (CanvasLayerMove::BackOne, [a, c, b, d]),
        (CanvasLayerMove::BringToFront, [b, d, a, c]),
        (CanvasLayerMove::SendToBack, [a, c, b, d]),
    ] {
        let mut content = canvas(&[a, b, c, d]);
        run(
            &mut content,
            InfiniteCanvasOperation::Reorder {
                ids: vec![a, c],
                movement,
            },
        );
        assert_eq!(ids(&content), expected, "{movement:?}");
    }

    let mut content = canvas(&[a, d, b, c]);
    run(
        &mut content,
        InfiniteCanvasOperation::Place {
            ids: vec![c, d],
            holder: None,
            below: Some(b),
        },
    );
    assert_eq!(ids(&content), [a, c, d, b]);

    run(
        &mut content,
        InfiniteCanvasOperation::Add {
            entity: Box::new(entity(a)),
            pixels: None,
        },
    );
    run(
        &mut content,
        InfiniteCanvasOperation::Remove { ids: vec![d] },
    );
    assert_eq!(ids(&content), [a, c, b]);
}
