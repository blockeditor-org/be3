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
/// typed and then the hand edit's; and a hand edit that changes a long line what was typed
/// since changes too is refused rather than lose what was typed.
#[test]
fn merged_toward_keeps_what_both_inserted_at_one_place_and_refuses_a_long_line_both_changed() {
    let base = Document::new(&with_body("ab\n"));
    let read = Document::<Everything>::from_bytes(&base.to_bytes()).expect("the bytes decode");
    let live = typed_into(&base, "aXb\n");
    let wanted = Document::new(&with_body("aYb\n"));
    let merged = Document::merged_toward(&read, &live, &wanted).expect("nothing was removed");
    assert_eq!(merged.root().body.to_str_lossy(), "aXYb\n");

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
