use super::*;
use crate::unstyled::TextWidget;

const BLOCK: Vec2 = Vec2::new(120.0, 60.0);

#[test]
fn the_caret_stops_at_a_block_in_place_of_its_line_and_goes_into_the_text_from_there() {
    let _root = crate::reactive::RootScope::new();
    let block = NodeRef::new();
    let mut text = TouchedText::placed("above\n![big](here)\nafter", move |state, area| {
        let widgets = vec![TextWidget {
            range: 13..17,
            label: "Large".to_owned(),
            block: true,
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

    let selected = std::slice::from_ref(&line);
    let press = |text: &mut TouchedText, key: Key| {
        text.harness.key(key, Modifiers::NONE);
        (text.state.selection_ranges(), room(text) > hidden + 15.0)
    };
    text.harness.key(Key::ArrowRight, Modifiers::NONE);
    text.harness.key(Key::ArrowRight, Modifiers::NONE);
    let stops = (selected.to_vec(), false);
    assert_eq!(press(&mut text, Key::ArrowDown), stops);
    let below = press(&mut text, Key::ArrowDown);
    assert_eq!(below, (vec![22..22], false), "on past it, in its column");
    assert_eq!(press(&mut text, Key::ArrowUp), stops, "and back");
    assert_eq!(press(&mut text, Key::ArrowUp), (vec![2..2], false));

    text.harness.key(Key::End, Modifiers::NONE);
    assert_eq!(press(&mut text, Key::ArrowRight), stops);
    let at_the_end = (vec![line.end..line.end], true);
    assert_eq!(press(&mut text, Key::ArrowRight), at_the_end);
    assert_eq!(press(&mut text, Key::ArrowRight), (vec![19..19], false));
    assert_eq!(press(&mut text, Key::ArrowLeft), stops);
    let at_the_start = (vec![line.start..line.start], true);
    assert_eq!(press(&mut text, Key::ArrowLeft), at_the_start);
    assert_eq!(press(&mut text, Key::ArrowLeft), (vec![5..5], false));

    let on_block = text.harness.rect(block.get()).center();
    text.harness.click(on_block);
    assert_eq!(text.state.selection_ranges(), [line.clone()]);
    assert_eq!(room(&mut text), hidden);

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
