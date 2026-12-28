use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Amount {
    size: u32,
    label: String,
    of: List<Amount>,
}

/// The same record in a build whose `size` holds words.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Worded {
    size: String,
    label: String,
    of: List<Worded>,
}

/// A field that is not as any build of this one's types writes it reads as its default, and keeps
/// its bytes while others of its object change, until it is set, to its default too: what is saved
/// then holds nothing of it.
#[test]
fn a_damaged_field_is_kept_until_it_is_written_over() {
    let inner = Worded {
        size: "small".to_owned(),
        ..Worded::default()
    };
    let worded = |label: &str| {
        Document::new(&Worded {
            size: "large".to_owned(),
            label: label.to_owned(),
            of: List::with_ids([(ObjectId::from_uuid(uuid::Uuid::from_u128(1)), inner.clone())]),
        })
    };
    let read = |document: &Document<Amount>| {
        Document::<Amount>::from_bytes(&document.to_bytes()).expect("it loads")
    };
    let mut amount = Document::<Amount>::from_bytes(&worded("shirt").to_bytes()).unwrap();
    let root = ObjectId::ROOT;
    assert_eq!(amount.root().size, 0);
    assert_eq!(amount.misread(), Some(Misread::Damaged));
    assert!(!amount.is_locked(root));

    amount.apply(&Amount::LABEL.set(root, &"coat".to_owned()).into());
    assert_eq!(amount.to_bytes(), worded("coat").to_bytes());

    let of = amount.ids(root, Amount::OF)[0];
    for (object, size, left) in [(root, 4, Some(Misread::Damaged)), (of, 0, None)] {
        amount.apply(&Amount::SIZE.set(object, &size).into());
        assert_eq!(amount.field(object, Amount::SIZE), size);
        assert_eq!(amount.misread(), left, "{size}");
        assert_eq!(read(&amount), amount, "{size}");
        assert_eq!(read(&amount).misread(), left, "{size}");
    }

    let mut without = Document::<Amount>::from_bytes(&worded("shirt").to_bytes()).unwrap();
    without.apply(&Amount::SIZE.set(root, &1).into());
    let removal = Edit::from(Change::remove(of));
    let step = without.step(&removal).expect("it is removed");
    without.apply(&removal);
    assert_eq!(without.misread(), None);
    without.apply(&step.undo());
    assert_eq!(without.misread(), Some(Misread::Damaged), "it is back");
}
