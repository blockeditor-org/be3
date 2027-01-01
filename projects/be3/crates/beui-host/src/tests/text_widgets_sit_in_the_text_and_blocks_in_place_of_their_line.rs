use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{TextAreaState, TextWidget};
use beui_text_editor_core::{EditorCommand, TextBuffer};
use std::sync::Arc;

const TEXT: &str = "see [a] here\n[big]\nafter";
const BLOCK: Vec2 = Vec2::new(120.0, 60.0);

#[test]
fn text_widgets_sit_in_the_text_and_blocks_in_place_of_their_line() {
    let _root = crate::reactive::RootScope::new();
    let held = create_signal::<Option<TextAreaState>>(None);
    let block = NodeRef::new();
    let popup = NodeRef::new();
    let document = build_node(move || {
        let document =
            Arc::new(TextBuffer::new(TEXT.as_bytes())) as Arc<dyn beui_text_editor_core::Document>;
        let state = TextAreaState::new(document);
        held.update(|held| *held = Some(state));
        let widgets = vec![
            TextWidget {
                range: 4..7,
                label: "Inline".to_owned(),
                ..TextWidget::default()
            },
            TextWidget {
                range: 13..18,
                label: "Large".to_owned(),
                block: true,
                ..TextWidget::default()
            },
        ];
        view! {
            <Frame width=600.0 height=400.0>
                <Area
                    state={state}
                    widgets={widgets}
                    block={move |_: TextBlockHandle| view! {
                        <Frame width={Extent::at_most(BLOCK.x)}>
                            <Frame @node_ref=&block width={BLOCK.x} height={BLOCK.y} />
                        </Frame>
                    }}
                    selected_widget={move |_: usize| view! {
                        <Frame @node_ref=&popup width=40.0 height=20.0 />
                    }}
                />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let state = held.get_untracked().expect("the text area was built");
    let caret = |harness: &mut Harness, byte: usize| text_caret(harness, state, byte);

    let placed = harness.rect(block.get());
    assert_eq!(
        placed.size(),
        BLOCK,
        "a block widget has the size it gives itself"
    );
    assert!(
        placed.min.y >= caret(&mut harness, 4).max.y
            && placed.min.y < caret(&mut harness, 4).max.y + 15.0
            && placed.max.y <= caret(&mut harness, 19).min.y,
        "the block sits where its line would, between {:?} and {:?}: {placed:?}",
        caret(&mut harness, 4),
        caret(&mut harness, 19)
    );
    assert!(
        caret(&mut harness, 7).min.x > caret(&mut harness, 4).min.x,
        "an inline widget takes room in its line"
    );
    assert_eq!(
        caret(&mut harness, 8).min.y,
        caret(&mut harness, 4).min.y,
        "the text after it stays on the line"
    );

    crate::native::with_reactive_scope(harness.document_mut(), || {
        let (anchor, focus) = state.with_core(|core| (core.position(4), core.position(7)));
        state.execute(EditorCommand::SetSelection { anchor, focus });
    });
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let shown = harness.rect(popup.get());
    assert!(
        shown.min.y >= caret(&mut harness, 4).max.y - 4.0
            && (shown.min.x - caret(&mut harness, 4).min.x).abs() < 1.0,
        "a selected inline widget shows its popup below itself: {shown:?} under {:?}",
        caret(&mut harness, 4)
    );
}
