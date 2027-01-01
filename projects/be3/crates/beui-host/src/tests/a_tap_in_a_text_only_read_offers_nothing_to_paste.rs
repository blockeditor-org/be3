use super::*;

#[test]
fn a_tap_in_a_text_only_read_offers_nothing_to_paste() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::placed("Hello there", |state, area| {
        view! {
            <styled::TextArea @node_ref=&area state={state} read_only=true />
        }
    });
    let (word, elsewhere) = (text.at(0, 8.0), text.at(0, 60.0));
    text.hold(word);
    text.harness.touch(TouchPhase::End, word);
    let copy = find_text(text.harness.document(), text.root, "Copy", Match::Exact);
    let copy = text.harness.center(copy.expect("the word can be copied"));
    text.tap(copy);
    text.tap(elsewhere);
    text.harness.advance(Duration::from_millis(400));
    assert_eq!(text.offers(), [""; 0]);
}
