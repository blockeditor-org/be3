use super::*;

/// A hand edit that drops the last line's newline, while a line was typed after it since,
/// leaves the two lines apart rather than joined.
#[test]
fn merged_toward_ends_a_line_another_was_put_after() {
    let with_body = |body: &str| Everything {
        body: Text::new(body),
        ..Everything::default()
    };
    let base = Document::new(&with_body("a\n"));
    let read = Document::<Everything>::from_bytes(&base.to_bytes()).expect("the bytes decode");
    let mut live = base.clone();
    live.apply(&Edit(live.changes_to(&Document::new(&with_body("a\nx\n")))));
    let wanted = Document::new(&with_body("a"));
    let merged = Document::merged_toward(&read, &live, &wanted).expect("nothing was removed");
    assert_eq!(merged.root().body.to_str_lossy(), "a\nx\n");
}
