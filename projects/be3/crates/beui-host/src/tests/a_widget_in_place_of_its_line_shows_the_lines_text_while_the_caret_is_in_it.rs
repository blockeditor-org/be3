use super::*;
use crate::unstyled::{TextWidget, WidgetPlace};

const BLOCK: Vec2 = Vec2::new(120.0, 60.0);

#[test]
fn a_widget_in_place_of_its_line_shows_the_lines_text_while_the_caret_is_in_it() {
    let _root = crate::reactive::RootScope::new();
    let block = NodeRef::new();
    let mut text = TouchedText::placed("above\n![big](here)\nafter", move |state, area| {
        let widgets = vec![TextWidget {
            range: 13..17,
            label: "Large".to_owned(),
            place: WidgetPlace::Instead,
            ..TextWidget::default()
        }];
        view! {
            <styled::TextArea
                @node_ref=&area
                state={state}
                widgets={widgets}
                block={move |_: usize| view! {
                    <Frame width={Extent::at_most(BLOCK.x)}>
                        <Frame @node_ref=&block width={BLOCK.x} height={BLOCK.y} />
                    </Frame>
                }}
            />
        }
    });
    let line = 6..18;
    // How far the line after it is below the one before it.
    let room = |text: &mut TouchedText| {
        let state = text.state;
        text_caret(&mut text.harness, state, 19).min.y
            - text_caret(&mut text.harness, state, 0).min.y
    };
    let hidden = room(&mut text);
    let picked = text.at(0, 0.0);
    text.harness.click(picked);
    assert_eq!(room(&mut text), hidden, "the caret is above it");
    assert!(hidden < BLOCK.y + 50.0, "{hidden}: no line of text shows");

    text.harness.key(Key::ArrowDown, Modifiers::NONE);
    let shown = room(&mut text);
    assert!(shown > hidden + 15.0, "{shown} after {hidden}");
    text.harness.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(room(&mut text), hidden, "the caret went on below it");
    text.harness.key(Key::ArrowUp, Modifiers::NONE);
    assert_eq!(room(&mut text), shown, "and back into it");

    let on_block = text.harness.rect(block.get()).center();
    text.harness.click(on_block);
    assert_eq!(text.state.selection_ranges(), [line.clone()]);
    assert_eq!(room(&mut text), hidden, "it is selected whole");
    text.harness.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(text.state.selection_ranges(), [line.end..line.end]);
    assert_eq!(room(&mut text), shown);

    // Dragged from the line above it onto it, then to the line below.
    let from = text.at(0, 0.0);
    text.harness.click(from);
    text.harness.advance(Duration::from_secs(1));
    let over = text.harness.rect(block.get()).center() + vec2(0.0, 20.0);
    text.harness.drag(from, over);
    assert_eq!(text.state.selection_ranges(), [0..line.end]);
    assert_eq!(room(&mut text), hidden);
    text.harness.advance(Duration::from_secs(1));
    let state = text.state;
    let to = text_caret(&mut text.harness, state, 24).center();
    text.harness.drag(from, to);
    assert_eq!(text.state.selection_ranges(), [0..24]);
    assert_eq!(room(&mut text), hidden);
    text.harness.key(Key::Delete, Modifiers::NONE);
    assert_eq!(text.text(), "");
}
