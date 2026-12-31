use super::*;

use be_block_content::{ChildChange, Root};

/// A block means nothing on any shape but `CanvasShape::Block`.
#[test]
fn a_shape_that_only_names_a_deleted_block_stays_without_it() {
    let (content, ids) = squares(1);
    let block = Uuid::from_u128(1);
    let mut square = found(&content, ids[0]).with_id(Uuid::new_v4());
    square.block = Some(block);
    let (entity, pixels) = (Box::new(square.clone()), None);
    let content = canvas_run(&content, InfiniteCanvasOperation::Add { entity, pixels });
    assert_eq!(found(&content, square.id).block, Some(block));
    let delete = Canvas::child_edit(&content, ChildChange::Delete(block), 0);
    let content = edited(&content, [delete.unwrap()]);
    assert_eq!(found(&content, square.id).block, None);
}
