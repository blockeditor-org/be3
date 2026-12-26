use super::*;

/// Two words changed far apart in a long text are two splices, each of its own word: a word
/// deleted between them meanwhile (on another device) stays deleted once the edit is applied,
/// rather than refusing it or coming back.
#[test]
fn changes_to_leaves_the_text_between_two_changes_untouched() {
    let middle = "and so on ".repeat(50);
    let held = format!("the first word {middle}the last word");
    let wanted = format!("the fresh word {middle}the least word");
    let document = Document::new(&Everything {
        body: Text::new(held.as_str()),
        note: RichText::plain(held.as_str()),
        ..Everything::default()
    });
    let wanted_document = Document::new(&Everything {
        body: Text::new(wanted.as_str()),
        note: RichText::plain(wanted.as_str()),
        ..Everything::default()
    });
    let changes = document.changes_to(&wanted_document);
    assert_eq!(
        changes
            .iter()
            .filter(|change| matches!(change, Change::Text { .. }))
            .count(),
        4,
        "one splice per changed word, in each of the two texts: {changes:?}"
    );

    // Meanwhile, the first "and " of the middle is deleted elsewhere.
    let mut edited = document.clone();
    let at = held.find("and").expect("the middle is there");
    let body = edited
        .text(ObjectId::ROOT, Everything::BODY)
        .expect("a body");
    let body = Everything::BODY.edit(ObjectId::ROOT, body.delete(at..at + 4).expect("deleted"));
    edited.apply(&body.into());
    let note = edited
        .rich(ObjectId::ROOT, Everything::NOTE)
        .expect("a note");
    let note = Everything::NOTE.edit(
        ObjectId::ROOT,
        note.text.delete(at..at + 4).expect("deleted"),
    );
    edited.apply(&note.into());
    edited.apply(&Edit(changes));

    let expected = wanted.replacen("and ", "", 1);
    assert_eq!(edited.root().body.to_str_lossy(), expected);
    assert_eq!(edited.root().note.to_str_lossy(), expected);
}
