use super::*;

#[test]
fn a_field_built_since_a_copy_leaves_what_was_copied_on_offer() {
    let _root = crate::reactive::RootScope::new();
    let more = create_signal(false);
    let mut text = TouchedText::placed("Hello there", move |state, area| {
        view! {
            <List spacing=0.0>
                <Frame height=150.0>
                    <styled::TextArea @node_ref=&area state={state} />
                </Frame>
                <Show value={more}>
                    <styled::TextInput value="A search" />
                </Show>
            </List>
        }
    });
    let (word, elsewhere) = (text.at(0, 8.0), text.at(0, 60.0));
    text.hold(word);
    text.harness.touch(TouchPhase::End, word);
    let copy = find_text(text.harness.document(), text.root, "Copy", Match::Exact);
    let copy = text.harness.center(copy.expect("the word can be copied"));
    text.tap(copy);
    more.set(true);
    text.harness.settle();
    text.tap(elsewhere);
    text.harness.advance(Duration::from_millis(400));
    assert_eq!(text.offers(), ["Paste", "Select All"]);
}
