use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::SelectableText;

#[test]
fn a_third_tap_selects_what_a_third_click_does_and_one_beside_a_text_leaves_the_finger_to_the_scroll()
 {
    let _root = crate::reactive::RootScope::new();
    let (text, region) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <PlainScroll>
                <List spacing=0.0>
                    <SelectableText @node_ref=&region>
                        <Frame height=400.0>
                            <Text @node_ref=&text>"one two three"</Text>
                        </Frame>
                    </SelectableText>
                    <Frame height=2000.0 />
                </List>
            </PlainScroll>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let (region, rect) = (region.get(), harness.rect(text.get()));
    let word = pos2(rect.left() + 4.0, rect.top() + 6.0);
    for _ in 0..3 {
        harness.touch(TouchPhase::Start, word);
        harness.touch(TouchPhase::End, word);
    }
    harness.frame(Vec::new());
    assert_eq!(selected_text(&mut harness, region), "one two three");

    let beside = word + vec2(0.0, 300.0);
    harness.advance(Duration::from_secs(1));
    harness.touch(TouchPhase::Start, beside);
    harness.touch(TouchPhase::End, beside);
    harness.touch(TouchPhase::Start, beside);
    for up in [20.0, 60.0, 120.0] {
        harness.touch(TouchPhase::Move, beside - vec2(0.0, up));
    }
    harness.touch(TouchPhase::End, beside - vec2(0.0, 120.0));
    harness.frame(Vec::new());
    assert!(
        harness.rect(text.get()).top() < rect.top() - 60.0,
        "the finger scrolls"
    );
}
