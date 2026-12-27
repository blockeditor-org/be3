use super::*;
use crate::{Presentation, PresentationContent};
use be_block_content::{ChildChange, ObjectId, Root};
use uuid::Uuid;

fn shown(presentation: &PresentationContent) -> Vec<Option<Uuid>> {
    presentation
        .root()
        .slides
        .iter()
        .map(|slide| slide.block.map(|block| block.0))
        .collect()
}

#[test]
fn a_presentation_moves_slides_by_index_and_follows_its_children() {
    let [first, second, third] = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
    let mut presentation = PresentationContent::default();
    for block in [first, second] {
        let edit = Presentation::child_edit(&presentation, ChildChange::Add(block), 0)
            .expect("a presentation takes children");
        presentation.apply(&edit);
    }
    let slide = ObjectId::new();
    let edit = presentation.root().insert(slide, 0, third);
    presentation.apply(&edit);
    assert_eq!(shown(&presentation), [third, first, second].map(Some));

    let edit = presentation.root().move_to(slide, 2);
    presentation.apply(&edit);
    assert_eq!(shown(&presentation), [first, second, third].map(Some));

    let replacement = Uuid::new_v4();
    for change in [
        ChildChange::Delete(first),
        ChildChange::Replace {
            old: third,
            new: replacement,
        },
    ] {
        let edit = Presentation::child_edit(&presentation, change, 0)
            .expect("a presentation takes children");
        presentation.apply(&edit);
    }
    assert_eq!(shown(&presentation), [second, replacement].map(Some));
    assert_eq!(
        BlockContent::references(&presentation),
        [second, replacement]
    );
}
