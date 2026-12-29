use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{TextAreaState, TextWidget};
use beui_text_editor_core::TextBuffer;
use std::sync::Arc;

const TEXT: &str = "above\n[big]\nafter";

#[test]
fn a_tapped_block_widget_keeps_the_caret_where_it_is() {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal::<Option<TextAreaState>>(None);
    let pressed = create_signal(0);
    let block = NodeRef::new();
    let document = build_node(move || {
        let document =
            Arc::new(TextBuffer::new(TEXT.as_bytes())) as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        held.update(|held| *held = Some(state));
        let widgets = vec![TextWidget {
            range: 6..11,
            label: "Large".to_owned(),
            block: true,
            ..TextWidget::default()
        }];
        view! {
            <Frame width=400.0 height=300.0>
                <Area
                    state={state}
                    widgets={widgets}
                    block={move |_: usize| view! {
                        <Frame @node_ref=&block width=120.0 height=60.0 />
                    }}
                    on_widget_press={move |widget: Option<usize>| {
                        pressed.update(|pressed| *pressed += u32::from(widget.is_some()));
                        widget.is_some()
                    }}
                />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let state = held.get_untracked().expect("the text area was built");
    let before = state.selection_ranges();
    let on_block = harness.rect(block.get()).center();

    harness.touch(TouchPhase::Start, on_block);
    assert_eq!(pressed.get_untracked(), 0, "a finger that lands may scroll");
    harness.touch(TouchPhase::Move, on_block - vec2(0.0, 40.0));
    harness.touch(TouchPhase::End, on_block - vec2(0.0, 40.0));
    harness.settle();
    assert_eq!(pressed.get_untracked(), 0, "and this one did");

    harness.advance(Duration::from_secs(1));
    let on_block = harness.rect(block.get()).center();
    harness.touch(TouchPhase::Start, on_block);
    harness.touch(TouchPhase::End, on_block);
    harness.frame(Vec::new());
    assert_eq!(pressed.get_untracked(), 1, "a tap is the block's");
    assert_eq!(state.selection_ranges(), before);

    harness.touch(TouchPhase::Start, on_block);
    harness.advance(Duration::from_secs(1));
    harness.frame(Vec::new());
    assert_eq!(pressed.get_untracked(), 2, "and so is a long press");
    harness.touch(TouchPhase::End, on_block);
    harness.frame(Vec::new());
    assert_eq!(pressed.get_untracked(), 2, "once");
    assert_eq!(state.selection_ranges(), before);
}
