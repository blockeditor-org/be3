use super::*;

#[test]
fn a_documents_terms_are_those_of_its_text_in_order() {
    let long = "x".repeat(150);
    let body = format!("Straße strasse STRASSE ﬁne fine É e\u{301} {long} word {long} Word Kelvin");
    let text = Text {
        name: "Word, word".to_owned(),
        body,
    };
    let (found, lengths) = run(crate::tokens::document_terms(&Store::default(), &text));
    let mut expected: BTreeMap<Vec<u8>, Vec<u32>> = BTreeMap::new();
    for (field, text) in [(crate::NAME, &text.name), (crate::BODY, &text.body)] {
        for (position, term) in crate::terms(text).enumerate() {
            let key = crate::tokens::key(field, &term);
            expected.entry(key).or_default().push(position as u32);
        }
    }
    assert_eq!(found, expected);
    assert_eq!(lengths, [2, 16]);
}
