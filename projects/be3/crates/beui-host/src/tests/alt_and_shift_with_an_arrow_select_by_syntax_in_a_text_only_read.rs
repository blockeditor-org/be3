use super::*;

#[test]
fn alt_and_shift_with_an_arrow_select_by_syntax_in_a_text_only_read() {
    let _root = crate::reactive::RootScope::new();
    let source = "- one\n- two\n";
    let mut text = TouchedText::placed(source, |state, area| {
        view! {
            <styled::TextArea @node_ref=&area state={state} read_only=true />
        }
    });
    text.harness.click(text.at(0, 40.0));
    let keys = Modifiers {
        alt: true,
        shift: true,
        ..Modifiers::NONE
    };
    text.harness.key(Key::ArrowUp, keys);
    text.harness.frame(Vec::new());
    assert!(!text.state.selection_ranges()[0].is_empty());
    assert_eq!(text.text(), source);
}
