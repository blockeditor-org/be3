use super::*;
use be_lib_sequence::SeqOp;

/// A text whose characters differ only in their last bytes ("é" and "è" share their first) is
/// spliced whole characters at a time: what it inserts reads as text.
#[test]
fn changes_to_splices_a_text_between_its_characters() {
    for (held, wanted) in [
        ("héllo", "hèllo"),
        ("aé", "aè"),
        ("éa", "èa"),
        ("日本", "日朝"),
    ] {
        let document = Document::new(&Everything {
            body: Text::new(held),
            note: RichText::plain(held),
            ..Everything::default()
        });
        let wanted = Document::new(&Everything {
            body: Text::new(wanted),
            note: RichText::plain(wanted),
            ..Everything::default()
        });
        for change in document.changes_to(&wanted) {
            let Change::Text { op, .. } = change else {
                continue;
            };
            let inserted = match op {
                SeqOp::Insert { items, .. }
                | SeqOp::Append { items, .. }
                | SeqOp::Replace { items, .. }
                | SeqOp::Swap { items, .. }
                | SeqOp::Undelete { items, .. } => items,
                SeqOp::Delete { .. } | SeqOp::Move { .. } => Vec::new(),
            };
            assert!(
                std::str::from_utf8(&inserted).is_ok(),
                "{held} to {wanted:?}: {inserted:?}"
            );
        }
        assert_eq!(changed_to(&document, &wanted).root(), wanted.root());
    }
}
