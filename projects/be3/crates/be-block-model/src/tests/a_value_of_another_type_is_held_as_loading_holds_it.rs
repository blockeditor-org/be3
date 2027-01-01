use super::*;

use crate::stored::encode;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Shelf {
    size: u32,
    label: String,
    #[schema(critical)]
    owner: Option<uuid::Uuid>,
    under: List<Shelf>,
}

fn reloaded(document: &Document<Shelf>) -> Document<Shelf> {
    Document::from_bytes(&document.to_bytes()).expect("it loads")
}

/// A replica that applied an edit whose value is well formed but of another type and one that
/// loaded the document since hold the same: what is edited next lands alike on both.
#[test]
fn a_value_of_another_type_is_held_as_loading_holds_it() {
    let root = ObjectId::ROOT;
    let base = Document::new(&Shelf {
        size: 3,
        label: "top".to_owned(),
        owner: None,
        under: [Shelf::default()].into_iter().collect(),
    });
    let child = base.ids(root, Shelf::UNDER)[0];
    let block = uuid::Uuid::from_u128(7);
    let set = |object, field, value| Change::Set {
        object,
        field,
        list: None,
        value,
    };
    let words = encode(&"large".to_owned());
    let size = Shelf::SIZE.of(root).field;
    let owner = Shelf::OWNER.of(root).field;

    let mut shelf = Shelf::blank();
    shelf[usize::from(size)] = crate::Value::Register(words.clone());
    let place = Shelf::UNDER.of(child);
    let id = ObjectId::new();
    let inserted = Change::Insert {
        place,
        anchor: Anchor::End,
        client: 1,
        objects: vec![(id, crate::Object::new(Some(place), shelf))],
    };
    let changes = [
        (root, set(root, size, words.clone())),
        (child, set(child, size, words.clone())),
        (root, set(root, owner, words.clone())),
        (
            root,
            Change::SetIf {
                object: root,
                field: size,
                list: None,
                expected: encode(&3_u32),
                value: words,
            },
        ),
        (id, inserted),
    ];
    for (locked, change) in changes {
        let mut live = base.clone();
        live.block_refs();
        live.apply(&change.clone().into());
        let held = live.tree.object(locked).expect("it is there");
        assert_eq!(held.misread(), Some(Misread::Damaged), "{change:?}");
        let mut later = reloaded(&live);
        assert_eq!(live, later, "{change:?}");
        for next in [
            Shelf::LABEL.set(locked, &"renamed".to_owned()),
            Shelf::SIZE.set(locked, &4),
        ] {
            live.apply(&next.clone().into());
            later.apply(&next.into());
        }
        assert_eq!(live, later, "after {change:?}");
        assert_eq!(live.to_bytes(), later.to_bytes());

        // An own edit of it not yet confirmed is taken back whole.
        let mut confirmed = base.clone();
        let mut ahead = base.clone();
        ahead.apply(&change.clone().into());
        let first = Shelf::LABEL.set(root, &"first".to_owned());
        ahead.rebase(&mut confirmed, &first.into(), &[], &mut Vec::new());
        let mut ahead = base.clone();
        let own = Edit(vec![change.clone()]);
        ahead.apply(&own);
        let mut confirmed = base.clone();
        let taken = Shelf::SIZE.set(root, &9);
        ahead.rebase(
            &mut confirmed,
            &taken.clone().into(),
            &[own.clone()],
            &mut Vec::new(),
        );
        let mut expected = base.clone();
        expected.apply(&taken.into());
        expected.apply(&own);
        assert_eq!(ahead, expected, "{change:?} rebased");
    }

    let mut live = base.clone();
    live.block_refs();
    live.apply(&Shelf::OWNER.set(root, &Some(block)).into());
    live.apply(&set(root, owner, encode(&3_u8)).into());
    assert!(live.block_refs().is_empty(), "what it replaced is gone");
}
