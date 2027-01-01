use super::*;

/// A block is named by the object nearest to where its id is kept, however deep that lies.
#[test]
fn the_objects_that_name_a_block_are_found_at_any_depth() {
    let block = Uuid::new_v4();
    let naming = Crate {
        notes: List::from_iter([Tag {
            about: Some(BlockRef(block)),
        }]),
        ..Crate::default()
    };
    let holder = Crate {
        shelves: List::from_iter([naming.clone(), Crate::default()]),
        ..Crate::default()
    };
    let document = Document::new(&Crate {
        shelves: List::from_iter([holder]),
        ..Crate::default()
    });
    let held = document.root().shelves[0].shelves[0].id;

    let named = document.referencing::<Crate>(block);

    let ids: Vec<ObjectId> = named.iter().map(|item| item.id).collect();
    assert_eq!(ids, [held]);
    assert_eq!(named[0].notes.len(), naming.notes.len());
}
