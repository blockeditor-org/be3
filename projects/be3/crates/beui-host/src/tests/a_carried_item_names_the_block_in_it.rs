use super::*;
use crate::unstyled::TextWidget;

#[test]
fn a_carried_item_names_the_block_in_it() {
    let _root = crate::reactive::RootScope::new();
    let mut text = TouchedText::placed("- one\n  ![big](here)\n- two\n", |state, area| {
        let widgets = vec![TextWidget {
            range: 15..19,
            label: "Large".to_owned(),
            block: true,
            ..TextWidget::default()
        }];
        view! {
            <styled::TextArea
                @node_ref=&area
                state={state}
                widgets={widgets}
                block={|_: TextBlockHandle| view! {
                    <Frame width=120.0 height=60.0 />
                }}
            />
        }
    });
    let one = text.marker(0);
    text.harness.down(one, PointerButton::Primary);
    text.harness.hover(one + vec2(0.0, 10.0));
    text.harness.hover(one + vec2(0.0, 30.0));
    let shown = text_rects(&text.harness);
    let named = shown.iter().filter(|(words, _)| words == "Large").count();
    assert_eq!(named, 1, "{shown:?}");
    text.harness.key(Key::Escape, Modifiers::NONE);
    text.harness.up(one, PointerButton::Primary);
}
