use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::{Press, SelectableText};

/// What lies under the finger itself wins over a control within its reach, text included, in what
/// scrolls and outside it. Beside the text's line the control is the nearest thing there is.
#[test]
fn a_finger_on_selectable_text_beside_a_control_selects_it() {
    for scrolls in [false, true] {
        let _root = crate::reactive::RootScope::new();
        let presses = create_signal(0);
        let (text, region, button) = (NodeRef::new(), NodeRef::new(), NodeRef::new());
        let document = build_node(move || {
            let press = Press::new().on_click(move || presses.update(|presses| *presses += 1));
            let content = view! {
                <SelectableText @node_ref=&region>
                    <List spacing=4.0>
                        <Text @node_ref=&text>"hello world"</Text>
                        <Interactive
                            @node_ref=&button
                            presses={press.presses()}
                            on_pointer={press.on_pointer()}
                        >
                            <Frame height=30.0 />
                        </Interactive>
                    </List>
                </SelectableText>
            };
            match scrolls {
                true => view! {
                    <PlainScroll>{content}</PlainScroll>
                },
                false => content,
            }
        });
        let mut harness = Harness::new(document);
        harness.frame(Vec::new());
        let (text, region) = (text.get(), region.get());
        let line = harness.rect(text);
        let above = harness.rect(button.get()).top() - 6.0;
        assert!(line.contains(pos2(line.left() + 4.0, above)));

        let beside = pos2(line.left() + 300.0, above);
        harness.touch(TouchPhase::Start, beside);
        harness.touch(TouchPhase::End, beside);
        harness.settle();
        assert_eq!(presses.get_untracked(), 1, "scrolls: {scrolls}");

        let mut hold = |x: f32| {
            harness.touch(TouchPhase::Start, pos2(x, above));
            harness.advance(Duration::from_secs(1));
            harness.frame(Vec::new());
            harness.touch(TouchPhase::End, pos2(x, above));
            harness.settle();
            selected_text(&mut harness, region)
        };
        assert_eq!(hold(line.left() + 4.0), "hello", "scrolls: {scrolls}");
        assert_eq!(presses.get_untracked(), 1, "scrolls: {scrolls}");
    }
}
