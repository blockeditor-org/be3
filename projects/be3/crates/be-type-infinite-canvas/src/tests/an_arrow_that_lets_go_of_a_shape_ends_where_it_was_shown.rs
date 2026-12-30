use super::*;
use crate::CanvasBinding;
use be_block_content::{ChildChange, Root};

/// An arrow's end shows at the shape it is bound to, wherever it was left. Let go of by an edit,
/// or because the shape goes with the block it shows, it stays where it was shown.
#[test]
fn an_arrow_that_lets_go_of_a_shape_ends_where_it_was_shown() {
    let block = Uuid::new_v4();
    let mut target = CanvasEntity::new(CanvasShape::Block, rectangle().transform());
    target.block = Some(block);
    target.center_at(CanvasPoint::new(200.0, 0.0));
    let mut arrow = CanvasEntity::path(&[CanvasPoint::new(0.0, 0.0), CanvasPoint::new(200.0, 0.0)]);
    arrow.bindings[1] = Some(CanvasBinding {
        entity: target.id,
        anchor: CanvasPoint::default(),
    });
    let mut content = CanvasContent::default();
    for entity in [&target, &arrow] {
        content = canvas_run(
            &content,
            InfiniteCanvasOperation::Add {
                entity: Box::new(entity.clone()),
                pixels: None,
            },
        );
    }
    target.center_at(CanvasPoint::new(200.0, 300.0));
    content = canvas_run(
        &content,
        InfiniteCanvasOperation::Update {
            entities: vec![target],
        },
    );
    let shown = |content: &CanvasContent| {
        let entities = Canvas::entities(&content);
        let held = entities.into_iter().find(|entity| entity.id == arrow.id);
        held.expect("the arrow is there")
    };
    let was = shown(&content);
    assert!(was.world_points()[1].y > 250.0, "it follows the shape");

    let mut free = was.clone();
    free.bindings = [None, None];
    let freed = canvas_run(
        &content,
        InfiniteCanvasOperation::Update {
            entities: vec![free],
        },
    );
    let delete = Canvas::child_edit(&content, ChildChange::Delete(block), 0);
    let deleted = edited(&content, [delete.expect("a canvas deletes its children")]);
    for content in [freed, deleted] {
        let held = shown(&content);
        assert_eq!(held.bindings, [None, None]);
        assert_eq!(held.world_points(), was.world_points());
    }
}
