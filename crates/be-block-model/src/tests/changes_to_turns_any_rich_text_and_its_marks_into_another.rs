use super::*;

fn rich(cases: &mut Cases) -> RichText {
    let mut text = String::new();
    for _ in 0..cases.below(4) {
        text.push_str(&cases.word());
        text.push(if cases.chance(4) { '\n' } else { ' ' });
    }
    let len = text.len() as u64;
    let mut seeds = Vec::new();
    for _ in 0..cases.below(3) {
        let start = cases.below(len + 1);
        let end = start + cases.below(len - start + 1);
        let (scope, expand) = match cases.below(3) {
            0 => (Scope::Block, Expand::After),
            1 => (Scope::Inline, Expand::Never),
            _ => (Scope::Inline, Expand::After),
        };
        if scope == Scope::Inline && start == end {
            continue;
        }
        seeds.push(Seed {
            range: start as usize..end as usize,
            scope,
            expand,
            key: Name::new(["bold", "italic", "heading"][cases.below(3) as usize]),
            value: MarkValue::Bool(true),
        });
    }
    RichText::new(text, seeds)
}

/// Any rich text, built or loaded from bytes, whose text and marks both change into any
/// others, formats what the other does once the changes `changes_to` gives are applied: its
/// marks land on the text as it now is.
#[test]
fn changes_to_turns_any_rich_text_and_its_marks_into_another() {
    let mut cases = Cases(0x51f1_5e3b_29c4_77a1);
    for round in 0..300 {
        let mut document = Document::new(&Everything {
            note: rich(&mut cases),
            ..Everything::default()
        });
        if round % 2 == 1 {
            document = Document::from_bytes(&document.to_bytes()).expect("the bytes decode");
        }
        // Sometimes the same text, so only the marks change; sometimes the same marks' ranges.
        let wanted = Document::new(&Everything {
            note: rich(&mut cases),
            ..Everything::default()
        });
        let changed = changed_to(&document, &wanted);
        assert_eq!(
            changed.root().note.seeds(),
            wanted.root().note.seeds(),
            "round {round}"
        );
        assert_eq!(changed.root(), wanted.root(), "round {round}");
    }
}
