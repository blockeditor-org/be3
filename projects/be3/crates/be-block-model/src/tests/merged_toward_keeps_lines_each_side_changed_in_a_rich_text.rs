use super::*;

fn bold(range: std::ops::Range<usize>) -> Seed {
    Seed {
        range,
        scope: Scope::Inline,
        expand: Expand::Never,
        key: Name::new("bold"),
        value: MarkValue::Bool(true),
    }
}

fn with_note(text: &str, seeds: Vec<Seed>) -> Everything {
    Everything {
        note: RichText::new(text, seeds),
        ..Everything::default()
    }
}

/// `base` typed into until it is `typed`, an edit made toward `wanted` from `base` read as
/// bytes, carried into it.
fn merged(base: &Everything, typed: &Everything, wanted: &Everything) -> RichText {
    let built = Document::new(base);
    let mut live = built.clone();
    live.apply(&Edit(live.changes_to(&Document::new(typed))));
    let read = Document::<Everything>::from_bytes(&built.to_bytes()).expect("the bytes decode");
    Document::merged_toward(&read, &live, &Document::new(wanted))
        .expect("nothing was removed")
        .root()
        .note
        .clone()
}

/// In a rich text, lines each side changed of its own both stand, a long one included, and
/// lines both added after a last line with no newline each stay a line of their own, every
/// line keeping its marks.
#[test]
fn merged_toward_keeps_lines_each_side_changed_in_a_rich_text() {
    let base = with_note("a\nb\n", vec![bold(0..1)]);
    let typed = with_note("A\nb\n", vec![bold(0..1)]);
    let wanted = with_note("a\nB\n", vec![bold(0..1), bold(2..3)]);
    assert_eq!(
        merged(&base, &typed, &wanted),
        RichText::new("A\nB\n", vec![bold(0..1), bold(2..3)])
    );

    let long = "x".repeat(5000);
    let base = with_note(&format!("s\n{long}\n"), vec![bold(2..7)]);
    let typed = with_note(&format!("S\n{long}\n"), vec![bold(0..1), bold(2..7)]);
    let wanted = with_note(&format!("s\n{long}y\n"), vec![bold(2..7)]);
    assert_eq!(
        merged(&base, &typed, &wanted),
        RichText::new(format!("S\n{long}y\n"), vec![bold(0..1), bold(2..7)])
    );

    let base = with_note("a\n", vec![bold(0..1)]);
    let typed = with_note("a\nb", vec![bold(0..1), bold(2..3)]);
    let wanted = with_note("a\nc", vec![bold(0..1)]);
    assert_eq!(
        merged(&base, &typed, &wanted),
        RichText::new("a\nb\nc", vec![bold(0..1), bold(2..3)])
    );
}
