use super::*;

fn text(cases: &mut Cases) -> String {
    let mut text = String::new();
    for _ in 0..cases.below(4) {
        text.push_str(&cases.word());
        text.push(if cases.chance(4) { '\n' } else { ' ' });
    }
    text
}

/// Any document whose text, rich text, series, register and count are changed into any
/// others reads as them once the changes `changes_to` gives are applied, whether it was built
/// or loaded from bytes.
#[test]
fn changes_to_turns_any_text_into_another() {
    let mut cases = Cases(0x2545_f491_4f6c_dd1d);
    for round in 0..300 {
        let made = |cases: &mut Cases| Everything {
            name: cases.word(),
            count: Count(cases.below(20) as i64 - 10),
            log: Series::new((0..cases.below(6)).map(|_| cases.below(9) as u32).collect()),
            body: Text::new(text(cases)),
            note: RichText::plain(text(cases)),
            ..Everything::default()
        };
        let mut document = Document::new(&made(&mut cases));
        if round % 2 == 1 {
            document = Document::from_bytes(&document.to_bytes()).expect("the bytes decode");
        }
        let wanted = Document::new(&made(&mut cases));
        assert_eq!(changed_to(&document, &wanted).root(), wanted.root());
    }
}
