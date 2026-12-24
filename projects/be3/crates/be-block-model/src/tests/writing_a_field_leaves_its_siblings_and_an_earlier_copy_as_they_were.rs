use super::*;

/// The fields of an object are shared between copies of its document, and those of a list's
/// blank objects between them, so a write of any kind of field copies just that one first.
#[test]
fn writing_a_field_leaves_its_siblings_and_an_earlier_copy_as_they_were() {
    let filled = Document::new(&Everything {
        name: "name".to_owned(),
        count: Count(1),
        items: [Branch::default(), Branch::default()].into_iter().collect(),
        table: [(1, "one".to_owned())].into_iter().collect(),
        pixels: Grid::new(Bounds::new(0, 0, 2, 2)),
        log: vec![1, 2].into(),
        body: Text::new("body"),
        note: RichText::new("note", Vec::new()),
        ..Everything::default()
    });
    let loaded = Document::<Everything>::from_bytes(&filled.to_bytes()).expect("the bytes decode");
    let bytes = loaded.to_bytes();
    let field = |document: &Document<Everything>, index: usize| {
        document.tree().fields(ObjectId::ROOT).expect("the root")[index].clone()
    };
    let stamped = Everything::SEEN.put(ObjectId::ROOT, &1, Some(&"one".to_owned()), stamp(1, 1));
    let drawn = Everything::PIXELS.paint(ObjectId::ROOT, [(1, 1, [3, 4])]);
    let to = |wanted: Everything| Edit(loaded.changes_to(&Document::new(&wanted)));
    let root = || loaded.root();
    let edits: [(usize, Edit); 9] = [
        (
            0,
            Everything::NAME
                .set(ObjectId::ROOT, &"new".to_owned())
                .into(),
        ),
        (1, Everything::COUNT.add(ObjectId::ROOT, 2).into()),
        (
            2,
            to(Everything {
                items: List::default(),
                ..root()
            }),
        ),
        (
            3,
            Everything::TABLE
                .put(ObjectId::ROOT, &2, Some(&"two".to_owned()))
                .into(),
        ),
        (4, drawn.into()),
        (
            5,
            to(Everything {
                log: vec![1, 2, 3].into(),
                ..root()
            }),
        ),
        (
            6,
            to(Everything {
                body: Text::new("a body"),
                ..root()
            }),
        ),
        (
            7,
            to(Everything {
                note: RichText::new("a note", Vec::new()),
                ..root()
            }),
        ),
        (8, stamped.into()),
    ];
    for (index, edit) in edits {
        let mut edited = loaded.clone();
        edited.apply(&edit);
        assert_ne!(field(&edited, index), field(&loaded, index), "{index}");
        let (ours, theirs) = (
            edited.tree().fields(ObjectId::ROOT).expect("the root"),
            loaded.tree().fields(ObjectId::ROOT).expect("the root"),
        );
        assert_eq!(apart(ours, theirs), [index]);
        assert_eq!(
            loaded.to_bytes(),
            bytes,
            "a write of {index} reached a copy"
        );

        // A peer's edit is made once, in the confirmed copy, and the visible one shares it.
        let (mut visible, mut confirmed) = (loaded.clone(), loaded.clone());
        visible.rebase(&mut confirmed, &edit, &[], &mut Vec::new());
        assert_eq!(field(&visible, index), field(&edited, index), "{index}");
        assert_eq!(
            apart(
                visible.tree().fields(ObjectId::ROOT).expect("the root"),
                confirmed.tree().fields(ObjectId::ROOT).expect("the root"),
            ),
            [],
            "a peer's write of {index}"
        );
    }

    let labelled = loaded.tree().list_ids(Everything::ITEMS.of(ObjectId::ROOT));
    let mut edited = loaded.clone();
    edited.apply(&Branch::LABEL.set(labelled[0], &"first".to_owned()).into());
    assert_eq!(edited.field(labelled[1], Branch::LABEL), "");
    assert_eq!(edited.field(labelled[0], Branch::WEIGHT), Count(0));
}
