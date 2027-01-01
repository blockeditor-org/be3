use super::*;

/// A view of one of many things that hold each other reads that one: not all in it.
#[test]
fn reading_one_object_alone_leaves_out_what_it_holds_of_its_kind() {
    let block = Uuid::new_v4();
    let held = Crate {
        notes: List::from_iter([Tag::default()]),
        ..Crate::default()
    };
    let shelf = Crate {
        shows: Some(BlockRef(block)),
        notes: List::from_iter([Tag::default(), Tag::default()]),
        shelves: List::from_iter([held]),
    };
    let document = Document::new(&Crate {
        shelves: List::from_iter([shelf]),
        ..Crate::default()
    });
    let id = document.root().shelves[0].id;

    let alone: Crate = document.read_alone(id).unwrap();

    assert_eq!(alone.shows, Some(BlockRef(block)));
    assert_eq!(alone.notes.len(), 2);
    assert!(alone.shelves.is_empty());
    assert_eq!(document.reread_alone(id, alone.clone()), Some(alone));
    let whole: Crate = document.read(id).unwrap();
    assert_eq!(whole.shelves[0].notes.len(), 1);
}
