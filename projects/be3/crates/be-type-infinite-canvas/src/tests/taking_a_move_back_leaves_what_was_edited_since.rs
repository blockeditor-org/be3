use super::*;

use be_block_content::{BlockMove, MovedBlock};

/// A sticky and a card come to a canvas in one move. Taken back, the sticky goes only while it is
/// as it came: written in, here or by someone whose edit comes first in the order, it stays, whole.
/// The card, which stands for the block the move takes along, goes though it was nudged. Made
/// again, the move leaves a sticky that stayed as it is.
#[test]
fn taking_a_move_back_leaves_what_was_edited_since() {
    let block = Uuid::new_v4();
    let sticky = rectangle();
    let card = CanvasEntity {
        block: Some(block),
        ..CanvasEntity::new(CanvasShape::Editor, rectangle().transform)
    };
    let (words, frame) = (sticky.id, card.id);
    let empty = CanvasContent::default();
    let paste: Edit = [sticky, card]
        .into_iter()
        .flat_map(|entity| {
            let add = InfiniteCanvasOperation::Add {
                entity: Box::new(entity),
                pixels: None,
            };
            Canvas::edit_in(&empty, &add).0
        })
        .collect();
    let step = empty.step(&paste).expect("a paste is undoable");
    let pasted = edited(&empty, [paste]);
    let of = BlockMove {
        id: Uuid::new_v4(),
        blocks: vec![MovedBlock {
            block,
            parent: None,
        }],
        from: Some(Uuid::new_v4()),
        to: Some(Uuid::new_v4()),
    };
    let shown = |content: &CanvasContent| {
        let ids: Vec<_> = content
            .root()
            .entities()
            .iter()
            .map(|entity| entity.id)
            .collect();
        (ids.contains(&words), ids.contains(&frame))
    };

    let back = pasted.step_move(&step, &of, true);
    let undone = edited(&pasted, back.clone());
    assert_eq!(shown(&undone), (false, false), "as it came, all of it goes");
    let again = edited(&undone, undone.step_move(&step, &of, false));
    assert_eq!(shown(&again), (true, true));

    let typed = Canvas::retext(&pasted, 2, words, "Later words").expect("it holds text");
    let written = edited(&pasted, [typed]);
    let raced = edited(&written, back);
    assert_eq!(shown(&raced), (true, false), "the words came first");

    let mut aside = entity_of(&written, frame);
    aside.transform.center.x += 5.0;
    let nudge = InfiniteCanvasOperation::Update {
        entities: vec![aside],
    };
    let nudged = canvas_run(&written, nudge);
    let undone = edited(&nudged, nudged.step_move(&step, &of, true));
    let again = edited(&undone, undone.step_move(&step, &of, false));
    for (content, card) in [(&undone, false), (&again, true)] {
        assert_eq!(shown(content), (true, card));
        assert_eq!(entity_of(content, words).text.to_str_lossy(), "Later words");
    }
}

fn entity_of(content: &CanvasContent, id: Uuid) -> CanvasEntity {
    let entities = content.root().entities();
    let found = entities.into_iter().find(|entity| entity.id == id);
    found.expect("it is there")
}
