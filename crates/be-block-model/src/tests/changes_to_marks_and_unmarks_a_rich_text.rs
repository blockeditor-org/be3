use super::*;

fn bold(range: std::ops::Range<usize>) -> Seed {
    Seed {
        range,
        scope: Scope::Inline,
        expand: Expand::After,
        key: Name::new("bold"),
        value: MarkValue::Bool(true),
    }
}

/// A rich text whose marks differ, over the same text, is marked and unmarked by the changes
/// `changes_to` gives until it reads as the one wanted.
#[test]
fn changes_to_marks_and_unmarks_a_rich_text() {
    for (held, wanted) in [
        (vec![], vec![bold(0..5)]),
        (vec![bold(0..5)], vec![]),
        (vec![bold(0..5)], vec![bold(6..11)]),
    ] {
        let document = Document::new(&Everything {
            note: RichText::new("hello world", held),
            ..Everything::default()
        });
        let wanted = Document::new(&Everything {
            note: RichText::new("hello world", wanted),
            ..Everything::default()
        });
        assert_eq!(changed_to(&document, &wanted).root(), wanted.root());
    }
}
