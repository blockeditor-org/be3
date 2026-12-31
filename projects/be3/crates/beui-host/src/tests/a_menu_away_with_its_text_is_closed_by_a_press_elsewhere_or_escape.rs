use super::*;

#[test]
fn a_menu_away_with_its_text_is_closed_by_a_press_elsewhere_or_escape() {
    let _root = crate::reactive::RootScope::new();
    for escape in [false, true] {
        let offset = create_signal(0.0);
        let mut text = TouchedText::placed("Hello there", move |state, area| {
            view! {
                <Scroll offset={offset}>
                    <List spacing=0.0>
                        <Frame height=200.0>
                            <styled::TextArea @node_ref=&area state={state} />
                        </Frame>
                        <Frame height=1000.0 />
                    </List>
                </Scroll>
            }
        });
        let caret = text.at(0, 0.0);
        text.tap(caret);
        text.tap(caret);
        assert!(text.paste().is_some());
        let scroll = |text: &mut TouchedText, to: f32| {
            offset.set(to);
            text.harness.settle();
            text.harness.advance(Duration::from_secs(1));
            text.harness.settle();
        };
        scroll(&mut text, 150.0);
        match escape {
            true => {
                text.harness.key(Key::Escape, Modifiers::NONE);
            }
            false => text.tap(pos2(200.0, 250.0)),
        }
        scroll(&mut text, 0.0);
        assert_eq!(text.paste(), None, "escape: {escape}");
    }
}
