use super::*;

fn with_body(body: &str) -> Everything {
    Everything {
        body: Text::new(body),
        ..Everything::default()
    }
}

fn typed_into(base: &Document<Everything>, body: &str) -> Document<Everything> {
    let mut live = base.clone();
    live.apply(&Edit(live.changes_to(&Document::new(&with_body(body)))));
    live
}

/// Text both the live document and the hand edit inserted at the same place is kept, what was
/// typed and then the hand edit's (what one added of the other's once, lines a line apart); a
/// long line only one side changed merges by line beside the other's change, even one both
/// changed; and a hand edit
/// that changes a long line what was typed since changes too is refused rather than lose what
/// was typed.
#[test]
fn merged_toward_keeps_what_both_inserted_at_one_place_and_refuses_a_long_line_both_changed() {
    let base = Document::new(&with_body("ab\n"));
    let read = Document::<Everything>::from_bytes(&base.to_bytes()).expect("the bytes decode");
    let live = typed_into(&base, "aXb\n");
    let wanted = Document::new(&with_body("aYb\n"));
    let merged = Document::merged_toward(&read, &live, &wanted).expect("nothing was removed");
    assert_eq!(merged.root().body.to_str_lossy(), "aXYb\n");

    // What one side added that begins with what the other added is not doubled.
    let live = typed_into(&base, "aXb\n");
    let wanted = Document::new(&with_body("aXYb\n"));
    let merged = Document::merged_toward(&read, &live, &wanted).expect("nothing was removed");
    assert_eq!(merged.root().body.to_str_lossy(), "aXYb\n");

    // Lines both added after a last line with no newline each stay a line of their own.
    let base = Document::new(&with_body("a\n"));
    let read = Document::<Everything>::from_bytes(&base.to_bytes()).expect("the bytes decode");
    let live = typed_into(&base, "a\nb");
    let wanted = Document::new(&with_body("a\nc"));
    let merged = Document::merged_toward(&read, &live, &wanted).expect("nothing was removed");
    assert_eq!(merged.root().body.to_str_lossy(), "a\nb\nc");

    // A long line only one side changed, beside a line the other changed, merges by line.
    let long = "x".repeat(5000);
    let base = Document::new(&with_body(&format!("s\n{long}\n")));
    let read = Document::<Everything>::from_bytes(&base.to_bytes()).expect("the bytes decode");
    let live = typed_into(&base, &format!("S\n{long}\n"));
    let wanted = Document::new(&with_body(&format!("s\n{long}y\n")));
    let merged = Document::merged_toward(&read, &live, &wanted).expect("each changed its own line");
    assert_eq!(merged.root().body.to_str_lossy(), format!("S\n{long}y\n"));

    // A long line only one side changed stays out of the characters merged where both changed
    // a short line beside it.
    let live = typed_into(&base, &format!("S1\n{long}\n"));
    let wanted = Document::new(&with_body(&format!("S2\n{long}y\n")));
    let merged =
        Document::merged_toward(&read, &live, &wanted).expect("the long line is one side's");
    assert_eq!(merged.root().body.to_str_lossy(), format!("S2\n{long}y\n"));

    let long = "x".repeat(5000);
    let base = Document::new(&with_body(&long));
    let read = Document::<Everything>::from_bytes(&base.to_bytes()).expect("the bytes decode");
    let live = typed_into(&base, &format!("T{}", &long[1..]));
    let wanted = Document::new(&with_body(&format!("{}H", &long[..long.len() - 1])));
    assert!(
        Document::merged_toward(&read, &live, &wanted).is_err(),
        "a long line both changed is refused"
    );
}
