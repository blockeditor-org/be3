use super::*;

#[test]
fn a_latched_scroll_taken_away_mid_gesture_leaves_the_wheel_to_the_next() {
    let _root = crate::reactive::RootScope::new();
    let shown = create_signal(true);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Show value={shown}>
                    <Frame height=200.0>
                        <Scroll @test_id="first" style={plain_scroll()}>
                            <Rows count=40 />
                        </Scroll>
                    </Frame>
                </Show>
                <Frame height=200.0>
                    <Scroll @test_id="second" style={plain_scroll()}>
                        <Rows count=40 />
                    </Scroll>
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let at = pos2(200.0, 100.0);
    let first = harness.find("first");

    harness.scroll_at(at, vec2(0.0, -20.0), Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(harness.document().scroll_offset(first), 20.0);

    shown.set(false);
    harness.frame(Vec::new());
    let second = harness.find("second");
    assert!(harness.rect(second).contains(at));
    harness.scroll_at(at, vec2(0.0, -20.0), Modifiers::NONE);
    harness.frame(Vec::new());
    assert_eq!(
        harness.document().scroll_offset(second),
        20.0,
        "the scroll that took the gesture is gone, and the one now under the pointer takes it"
    );
}
