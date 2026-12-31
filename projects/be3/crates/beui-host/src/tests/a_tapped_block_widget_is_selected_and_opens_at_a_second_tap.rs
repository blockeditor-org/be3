use super::*;
use crate::unstyled::{TextWidget, WidgetPlace};

#[test]
fn a_tapped_block_widget_is_selected_and_opens_at_a_second_tap() {
    let _root = crate::reactive::RootScope::new();
    let opened = create_signal(Vec::new());
    let block = NodeRef::new();
    let mut text = TouchedText::placed("above\n[big]\nafter", move |state, area| {
        let widgets = vec![TextWidget {
            range: 6..11,
            label: "Large".to_owned(),
            place: WidgetPlace::Below,
            ..TextWidget::default()
        }];
        view! {
            <styled::TextArea
                @node_ref=&area
                state={state}
                widgets={widgets}
                block={move |_: usize| view! {
                    <Frame @node_ref=&block width=120.0 height=60.0 />
                }}
                on_widget_open={move |widget: usize| opened.update(|opened| opened.push(widget))}
            />
        }
    });
    let line = [6..11];
    let before = text.state.selection_ranges();
    let on_block = text.harness.rect(block.get()).center();

    text.harness.touch(TouchPhase::Start, on_block);
    assert_eq!(
        text.state.selection_ranges(),
        before,
        "a finger that lands may yet scroll"
    );
    text.harness.touch(TouchPhase::End, on_block);
    text.harness.frame(Vec::new());
    assert_eq!(text.state.selection_ranges(), line);
    assert_eq!(text.offers(), [""; 0]);
    assert_eq!(text.handles(), [], "the block is what is selected");

    text.harness.touch(TouchPhase::Start, on_block);
    text.harness.touch(TouchPhase::End, on_block);
    text.harness.frame(Vec::new());
    assert_eq!(opened.get_untracked(), [0]);

    text.harness.advance(Duration::from_secs(1));
    text.harness.key(Key::Enter, Modifiers::NONE);
    assert_eq!(opened.get_untracked(), [0, 0]);
    assert_eq!(text.text(), "above\n[big]\nafter");

    text.hold(on_block);
    assert_eq!(text.state.selection_ranges(), line);
    assert_eq!(text.offers(), ["Copy", "Cut", "Paste", "Select All"]);
    text.harness.touch(TouchPhase::End, on_block);
    text.harness.advance(Duration::from_secs(1));

    text.harness.key(Key::Delete, Modifiers::NONE);
    assert_eq!(text.text(), "above\n\nafter");
}
