use super::*;

/// `base` typed into until it reads `typed`, and an edit made toward `wanted` from `base` read
/// as bytes carried into it, as the body and as the note: what each reads.
fn merged(base: &str, typed: &str, wanted: &str) -> [String; 2] {
    let state = |text: &str| Everything {
        body: Text::new(text),
        note: RichText::plain(text),
        ..Everything::default()
    };
    let built = Document::new(&state(base));
    let mut live = built.clone();
    live.apply(&Edit(live.changes_to(&Document::new(&state(typed)))));
    let read = Document::<Everything>::from_bytes(&built.to_bytes()).expect("the bytes decode");
    let merged = Document::merged_toward(&read, &live, &Document::new(&state(wanted)))
        .expect("nothing was removed");
    let root = merged.root();
    [
        root.body.to_str_lossy().into_owned(),
        root.note.to_str_lossy().into_owned(),
    ]
}

/// A line one side inserts just before a line the other changed is kept, before the change,
/// in a text and in a rich text alike.
#[test]
fn merged_toward_keeps_a_line_inserted_beside_a_line_changed() {
    for (base, typed, wanted, expected) in [
        ("p\n", "x\np\n", "P\n", "x\nP\n"),
        ("p\nq\n", "p\nx\nq\n", "p\nQ\n", "p\nx\nQ\n"),
        ("p\nq\n", "q\np\n", "P\nq\n", "q\nP\n"),
    ] {
        let got = merged(base, typed, wanted);
        assert_eq!(
            got,
            [expected, expected],
            "{base:?} typed {typed:?}, wanted {wanted:?}"
        );
    }
}
