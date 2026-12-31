use super::*;

#[test]
fn the_menu_of_a_field_scrolled_out_of_sight_is_away_with_it() {
    let _root = crate::reactive::RootScope::new();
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
    for (to, shown) in [(20.0, true), (150.0, false), (0.0, true)] {
        offset.set(to);
        text.harness.frame(Vec::new());
        text.harness.frame(Vec::new());
        assert_eq!(text.paste(), None, "while the page moves, to {to}");
        text.harness.advance(Duration::from_secs(1));
        text.harness.settle();
        assert_eq!(text.paste().is_some(), shown, "at {to}");
    }
}
