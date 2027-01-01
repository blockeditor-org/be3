use super::*;

/// What changes nothing ends no sharing.
#[test]
fn a_write_that_changes_nothing_copies_nothing() {
    let loaded = Document::new(&Everything {
        name: "name".to_owned(),
        table: [(1, "one".to_owned())].into_iter().collect(),
        ..Everything::default()
    });
    let root = ObjectId::ROOT;
    let one = "one".to_owned();
    let kept: [Change; 5] = [
        Everything::NAME.set(root, &"name".to_owned()),
        Change::SetIf {
            object: root,
            field: Everything::NAME.index(),
            list: None,
            expected: crate::stored::encode(&"other".to_owned()),
            value: crate::stored::encode(&"new".to_owned()),
        },
        Everything::COUNT.add(root, 0),
        Everything::TABLE.put(root, &1, Some(&one)),
        Change::PutIf {
            object: root,
            field: Everything::TABLE.index(),
            key: crate::stored::encode_item(&1_u32),
            expected: Some(crate::stored::encode_item(&"other".to_owned())),
            value: None,
        },
    ];
    for change in kept {
        let mut edited = loaded.clone();
        edited.apply(&change.clone().into());
        assert_eq!(
            apart(
                edited.tree().fields(root).expect("the root"),
                loaded.tree().fields(root).expect("the root"),
            ),
            [],
            "{change:?}"
        );
    }
}
