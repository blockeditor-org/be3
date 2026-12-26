use super::*;

/// `document` with `key` of its latest map holding `value` under the stamp it held: a value
/// changed by hand in a state read as bytes, which keeps the stamps it read.
fn rewritten(document: &Document<Everything>, key: u32, value: &str) -> Document<Everything> {
    let objects = document.tree.objects().iter().map(|(id, object)| {
        let mut object = object.clone();
        if *id == ObjectId::ROOT
            && let Some(crate::Value::Latest(entries)) =
                object.fields.get_mut(usize::from(Everything::SEEN.index()))
        {
            let entry = entries
                .get_mut(&crate::stored::encode(&key))
                .expect("the key is held");
            entry.value = Some(crate::stored::encode(&value.to_owned()));
        }
        (*id, object)
    });
    Document::from_tree(crate::Tree::from_objects(objects))
}

/// A latest map's value changed by hand under the stamp it was read with is carried into the
/// live document, which other keys were written in since, rather than losing to the stamp it
/// holds there.
#[test]
fn merged_toward_takes_a_latest_value_changed_under_the_stamp_it_read() {
    let mut base = Document::new(&Everything::default());
    base.apply(&Edit(vec![
        Everything::SEEN.put(ObjectId::ROOT, &1, Some(&"one".to_owned()), stamp(5, 1)),
        Everything::SEEN.put(ObjectId::ROOT, &2, Some(&"two".to_owned()), stamp(5, 1)),
    ]));
    let read = Document::<Everything>::from_bytes(&base.to_bytes()).expect("the bytes decode");
    let mut live = base.clone();
    live.apply(&Edit(vec![Everything::SEEN.put(
        ObjectId::ROOT,
        &2,
        Some(&"TWO".to_owned()),
        stamp(6, 2),
    )]));
    let wanted = rewritten(&read, 1, "ONE");

    let merged = Document::merged_toward(&read, &live, &wanted).expect("nothing was removed");
    let seen = merged.root().seen;
    assert_eq!(seen.get(&1).map(String::as_str), Some("ONE"));
    assert_eq!(seen.get(&2).map(String::as_str), Some("TWO"));
    let mut carried = live.clone();
    carried.apply(&Edit(live.changes_to(&merged)));
    assert_eq!(carried.root(), merged.root());
}
