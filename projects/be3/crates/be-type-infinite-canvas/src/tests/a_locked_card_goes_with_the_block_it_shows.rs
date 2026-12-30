use super::*;

use be_block_content::{ChildChange, Root};

/// A lock binds what a person does on the canvas. The card would name nothing.
#[test]
fn a_locked_card_goes_with_the_block_it_shows() {
    let (content, ids) = squares(3);
    let (content, group) = grouped(&content, &ids[..1]);
    let blocks = [1, 2].map(Uuid::from_u128);
    let card = |block, holder: Option<Uuid>, locked| {
        let mut card = found(&content, ids[1]).with_id(Uuid::new_v4());
        card.shape = CanvasShape::Editor;
        card.block = Some(block);
        card.locked = locked;
        if let Some(holder) = holder {
            card.name_holder(holder);
        }
        card
    };
    let cards = [
        card(blocks[0], None, true),
        card(blocks[1], Some(group), false),
    ];
    let mut content = cards.iter().fold(content.clone(), |content, card| {
        let entity = Box::new(card.clone());
        let pixels = None;
        canvas_run(&content, InfiniteCanvasOperation::Add { entity, pixels })
    });
    let mut locked = found(&content, group);
    locked.locked = true;
    let entities = vec![locked];
    content = canvas_run(&content, InfiniteCanvasOperation::Update { entities });

    for (card, block) in cards.iter().zip(blocks) {
        assert!(Canvas::ids(&content).contains(&card.id));
        let delete = Canvas::child_edit(&content, ChildChange::Delete(block), 0);
        content = edited(&content, [delete.unwrap()]);
        assert!(!Canvas::ids(&content).contains(&card.id));
    }
    assert_eq!(Canvas::ids(&content), [group, ids[0], ids[1], ids[2]]);
}
