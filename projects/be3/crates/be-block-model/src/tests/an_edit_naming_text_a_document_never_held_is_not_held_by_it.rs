use super::*;

/// Of an edit made in text only another device had, a document that never had it holds nothing: a
/// mark over it no more than what is typed or deleted in it.
#[test]
fn an_edit_naming_text_a_document_never_held_is_not_held_by_it() {
    let lacks = caption("hello world", Vec::new());
    let mut has = lacks.clone();
    has.apply(&type_into(&has, 3, 5, " brave new"));
    let bold = Some(MarkValue::Bool(true));
    let made = |range| format(&has, 2, range, "bold", bold.clone());
    for (edit, held) in [
        (made(0..4), true),
        (made(6..11), false),
        (type_into(&has, 2, 8, "x"), false),
        (type_into(&has, 2, 2, "x"), true),
    ] {
        assert!(has.holds(&edit), "{edit:?}");
        assert_eq!(lacks.holds(&edit), held, "{edit:?}");
    }
}
