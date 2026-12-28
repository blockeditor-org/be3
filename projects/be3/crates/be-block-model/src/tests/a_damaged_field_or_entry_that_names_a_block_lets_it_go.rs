use uuid::Uuid;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Links {
    one: Option<BlockRef>,
    some: Map<u32, String>,
    keyed: Map<BlockRef, bool>,
    many: Series<u32>,
    listed: List<Links>,
}

/// `Links` with a block in each field, none as `Links` holds one.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct RuinedLinks {
    one: Series<BlockRef>,
    some: Map<u32, BlockRef>,
    keyed: Map<(BlockRef, u32), bool>,
    many: Series<BlockRef>,
    listed: Series<BlockRef>,
}

/// What is damaged is lost already, so it goes with a block it names, which it would hold for
/// good: nothing else finds it there. What names another stays.
#[test]
fn a_damaged_field_or_entry_that_names_a_block_lets_it_go() {
    let (gone, stays) = (Uuid::from_u128(7), Uuid::from_u128(8));
    let ruined = |blocks: &[Uuid]| {
        let blocks: Vec<BlockRef> = blocks.iter().copied().map(BlockRef).collect();
        let numbered = || (0..).zip(blocks.iter().copied());
        let ruined = Document::new(&RuinedLinks {
            one: blocks.clone().into(),
            some: numbered().collect(),
            keyed: numbered().map(|(at, block)| ((block, at), true)).collect(),
            many: blocks.clone().into(),
            listed: blocks.clone().into(),
        });
        Document::<Links>::from_bytes(&ruined.to_bytes()).expect("it loads")
    };
    let mut links = ruined(&[gone]);
    assert_eq!(links.block_refs(), [gone]);
    assert!(!links.locks_naming(gone));
    assert_eq!(links.drop_naming(stays), Edit::default());
    let edit = links.drop_naming(gone);
    assert_eq!(edit.0.len(), 5);
    let mut reloaded = Document::<Links>::from_bytes(&links.to_bytes()).unwrap();
    for links in [&mut links, &mut reloaded] {
        links.apply(&edit);
        assert_eq!(*links, Document::new(&Links::default()));
        assert!(links.block_refs().is_empty());
    }

    // Of a map only the entry that names it goes.
    let mut links = ruined(&[stays, gone]);
    links.apply(&links.drop_naming(gone));
    let some = links.field(ObjectId::ROOT, Links::SOME);
    assert_eq!(some.unread().collect::<Vec<_>>(), [(&0, Misread::Damaged)]);
    assert_eq!(links.block_refs(), [stays]);
}
