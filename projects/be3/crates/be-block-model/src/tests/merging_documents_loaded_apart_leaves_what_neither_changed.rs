use super::*;

/// Three documents loaded apart share nothing, and what neither side changed is still found
/// without a text diffed or a grid built again: the merge holds ours of it.
#[test]
fn merging_documents_loaded_apart_leaves_what_neither_changed() {
    let bytes = Document::new(&Everything {
        name: "name".to_owned(),
        items: [Branch::default()].into_iter().collect(),
        table: [(1, "one".to_owned())].into_iter().collect(),
        pixels: Grid::new(Bounds::new(0, 0, 2, 2)),
        log: vec![1, 2].into(),
        body: Text::new("body"),
        note: RichText::new("note", Vec::new()),
        ..Everything::default()
    })
    .to_bytes();
    let load = || Document::<Everything>::from_bytes(&bytes).expect("the bytes decode");
    let (base, mut ours, mut theirs) = (load(), load(), load());
    ours.apply(
        &Everything::NAME
            .set(ObjectId::ROOT, &"ours".to_owned())
            .into(),
    );
    theirs.apply(&Everything::COUNT.add(ObjectId::ROOT, 1).into());

    let (merged, conflicts) = Document::merge(&base, &ours, &theirs);
    assert_eq!(conflicts, 0);
    assert_eq!(merged.root().count, Count(1));
    let fields = |document: &Document<Everything>| {
        let fields = document.tree().fields(ObjectId::ROOT);
        fields.expect("the root").clone()
    };
    assert_eq!(apart(&fields(&merged), &fields(&ours)), [1]);
}
