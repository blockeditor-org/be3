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

/// A mark over text that changed with it lands on the text it formats as `wanted` has it, not
/// where `wanted`'s own positions would put it, whether the document was built or loaded.
#[test]
fn changes_to_marks_text_that_moved_where_it_now_is() {
    for loaded in [false, true] {
        let mut document = Document::new(&Everything {
            note: RichText::new("hello world", vec![bold(6..11)]),
            ..Everything::default()
        });
        if loaded {
            document = Document::from_bytes(&document.to_bytes()).expect("the bytes decode");
        }
        let wanted = Document::new(&Everything {
            note: RichText::new("say hello world", vec![bold(4..9)]),
            ..Everything::default()
        });
        let changed = changed_to(&document, &wanted);
        assert_eq!(changed.root().note.seeds(), vec![bold(4..9)]);
        assert_eq!(changed.root(), wanted.root());
    }
}
