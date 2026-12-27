use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Amount {
    size: u32,
    label: String,
}

/// The same record in a build whose `size` holds words.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Worded {
    size: String,
    label: String,
}

#[test]
fn a_value_this_build_cannot_read_locks_its_object_and_is_saved_as_it_was() {
    let newer = Document::new(&Worded {
        size: "large".to_owned(),
        label: "shirt".to_owned(),
    });

    let mut older = Document::<Amount>::from_bytes(&newer.to_bytes()).expect("the bytes decode");
    assert_eq!(older.root().label, "shirt");
    assert_eq!(older.root().size, 0);
    assert!(older.is_locked(ObjectId::ROOT));
    assert_eq!(newer.misread(), None);
    assert_eq!(older.misread(), Some(Misread::Damaged));
    older.apply(&Amount::SIZE.set(ObjectId::ROOT, &4).into());

    assert_eq!(older.to_bytes(), newer.to_bytes());
}
