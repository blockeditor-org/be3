use super::*;
use crate::BlockRef;
use uuid::Uuid;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct PlacedLinks {
    rows: List<PlacedRow>,
    main: Option<BlockRef>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct PlacedRow {
    cells: Map<u32, Vec<BlockRef>>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Older {
    rows: List<PlacedRow>,
}

#[test]
fn block_refs_are_found_wherever_they_are_kept() {
    let [main, first, second] = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
    let links = Document::new(&PlacedLinks {
        main: Some(BlockRef(main)),
        rows: [PlacedRow {
            cells: [(1, vec![BlockRef(first), BlockRef(second), BlockRef(main)])]
                .into_iter()
                .collect(),
        }]
        .into_iter()
        .collect(),
    });
    assert_eq!(links.block_refs(), [first, second, main]);

    let older = Document::<Older>::from_bytes(&links.to_bytes()).expect("the bytes decode");
    assert_eq!(older.block_refs(), [first, second, main]);
}
