use super::*;
use crate::{Presentation, PresentationContent};
use be_block_content::{BlockMove, MovedBlock};

/// Two slides come to a presentation in one move and one is given notes, which nothing else
/// holds: taken back, the other goes, and that one stays with its notes.
#[test]
fn a_slide_given_notes_since_its_move_stays_where_it_went() {
    let blocks = [Uuid::new_v4(), Uuid::new_v4()];
    let slides = [ObjectId::new(), ObjectId::new()];
    let empty = PresentationContent::default();
    let mut paste = Edit::default();
    for (slide, block) in slides.into_iter().zip(blocks) {
        paste.0.extend(empty.root().insert(slide, 0, block).0);
    }
    let step = empty.step(&paste).expect("a paste is undoable");
    let notes = Uuid::new_v4();
    let noted = edited(
        &empty,
        [paste, Presentation::set_notes(slides[0], Some(notes))],
    );
    let of = BlockMove {
        id: Uuid::new_v4(),
        blocks: blocks
            .map(|block| MovedBlock {
                block,
                parent: None,
            })
            .to_vec(),
        from: Some(Uuid::new_v4()),
        to: Some(Uuid::new_v4()),
    };

    let undone = edited(&noted, noted.step_move(&step, &of, true));
    assert_eq!(BlockContent::references(&undone), [blocks[0], notes]);

    let bare = edited(&noted, [Presentation::set_notes(slides[0], None)]);
    let undone = edited(&bare, bare.step_move(&step, &of, true));
    assert!(BlockContent::references(&undone).is_empty());
}
