use uuid::Uuid;

use super::*;
use crate::Value;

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
/// good: nothing else finds it there. What names another too stays, and says what is wrong.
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
    assert_eq!(links.unread_naming(gone), Some(Misread::Damaged));
    assert_eq!(links.drop_naming(stays), Edit::default());
    let edit = links.drop_naming(gone);
    assert_eq!(edit.0.len(), 5);
    let mut reloaded = Document::<Links>::from_bytes(&links.to_bytes()).unwrap();
    for links in [&mut links, &mut reloaded] {
        links.apply(&edit);
        assert_eq!(*links, Document::new(&Links::default()));
        assert!(links.block_refs().is_empty());
    }

    // Of a map only the entry that names it goes, and no field that names the other too.
    let mut links = ruined(&[stays, gone]);
    let edit = links.drop_naming(gone);
    assert_eq!(edit.0.len(), 2);
    links.apply(&edit);
    let some = links.field(ObjectId::ROOT, Links::SOME);
    assert_eq!(some.unread().collect::<Vec<_>>(), [(&0, Misread::Damaged)]);
    assert_eq!(links.block_refs(), [stays, gone]);
    assert_eq!(links.unread_naming(gone), Some(Misread::Damaged));

    // Made of what was damaged, it changes nothing that another device repaired before it lands.
    let mut links = ruined(&[gone]);
    let edit = links.drop_naming(gone);
    let root = ObjectId::ROOT;
    let entry = links.tree().object(root).unwrap().fields.get(2).cloned();
    let Some(Value::Map(entry)) = entry else {
        panic!("a map");
    };
    let (key, _) = entry.first_key_value().expect("an entry");
    let points = links.series(root, Links::MANY).expect("a series");
    let repair = Edit(vec![
        Links::ONE.set(root, &Some(BlockRef(stays))),
        Links::SOME.put(root, &0, Some(&"zero".to_owned())),
        Change::Put {
            object: root,
            field: Links::KEYED.index(),
            key: key.clone(),
            value: None,
        },
        (Links::MANY.append(root, points, &[1])).expect("it goes in"),
        (Links::LISTED.insert(root, Anchor::End, &Links::default())).1,
    ]);
    links.apply(&repair);
    let repaired = links.clone();
    links.apply(&edit);
    assert_eq!(links, repaired);
    // Nor one put back to its default.
    let mut links = ruined(&[gone]);
    links.apply(&Links::ONE.set(root, &None).into());
    let repaired = links.clone();
    links.apply(&Edit(
        edit.0
            .into_iter()
            .filter(|change| matches!(change, Change::SetIf { field: 0, .. }))
            .collect(),
    ));
    assert_eq!(links, repaired);
}
