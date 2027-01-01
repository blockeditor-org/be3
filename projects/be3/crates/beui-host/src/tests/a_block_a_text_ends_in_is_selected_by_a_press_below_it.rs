use super::*;
use crate::unstyled::TextWidget;

/// Nothing is typed into its hidden line. One a text begins with is stopped at by Down as well, where
/// nobody put the caret yet.
#[test]
fn a_block_a_text_ends_in_is_selected_by_a_press_below_it() {
    let _root = crate::reactive::RootScope::new();
    let block = NodeRef::new();
    let open = |words: &str, at: usize| {
        TouchedText::placed(words, move |state, area| {
            let widgets = create_memo(move || {
                state.content().track();
                let there = state.bytes().get(at..at + 5) == Some(b"[big]");
                let widget = TextWidget {
                    range: at..at + 5,
                    label: "Large".to_owned(),
                    block: true,
                    ..TextWidget::default()
                };
                Some(widget)
                    .filter(|_| there)
                    .into_iter()
                    .collect::<Vec<_>>()
            });
            view! {
                <styled::TextArea
                    @node_ref=&area
                    state={state}
                    widgets={widgets}
                    block={move |_: TextBlockHandle| view! {
                        <Frame @node_ref=&block width=120.0 height=60.0 />
                    }}
                />
            }
        })
    };
    let mut text = open("above\n[big]", 6);
    let below = text.harness.rect(block.get()).center() + vec2(0.0, 60.0);
    text.harness.click(below);
    assert_eq!(text.state.selection_ranges(), [6..11]);
    text.harness.advance(Duration::from_secs(1));

    let line = text.at(0, 0.0);
    text.tap(line);
    text.tap(below);
    assert_eq!(text.state.selection_ranges(), [6..11]);
    assert_eq!(text.keyboard(), Some(Keyboard::Held));
    text.harness.key(Key::Delete, Modifiers::NONE);
    assert_eq!(text.text(), "above\n");
    assert_ne!(text.keyboard(), Some(Keyboard::Held), "it is typed in now");

    let mut text = open("[big]\nafter", 0);
    let state = text.state;
    crate::native::with_reactive_scope(text.harness.document_mut(), || {
        state.start_at(0);
        state.focus();
    });
    text.harness.settle();
    text.harness.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(text.state.selection_ranges(), [0..5]);
}
