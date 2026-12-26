use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::SelectableText;

#[test]
fn a_finger_dragging_on_after_a_double_tap_selects_by_words() {
    let (document, [input]) = toolbar_of(|| {
        [view! {
            <beui::styled::TextInput value="one two three" />
        }]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let input = harness.document().api::<unstyled::TextInputApi>(input);
    let text = harness.rect(input.text());
    drag_on(&mut harness, text, false);
    assert_eq!(input.selection(), vec![0..7]);
    assert!(
        input.toolbar(harness.document()).is_some(),
        "its toolbar shows once it lifts"
    );

    let _root = crate::reactive::RootScope::new();
    let (scroll, text, region) = (NodeRef::new(), NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <PlainScroll @node_ref=&scroll>
                <List spacing=0.0>
                    <SelectableText @node_ref=&region>
                        <Text @node_ref=&text>"one two three"</Text>
                    </SelectableText>
                    <Frame height=2000.0 />
                </List>
            </PlainScroll>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let (region, rect) = (region.get(), harness.rect(text.get()));
    drag_on(&mut harness, rect, true);
    assert_eq!(selected_text(&mut harness, region), "one two");
    assert_eq!(
        harness.rect(text.get()),
        rect,
        "the finger scrolls nothing meanwhile"
    );
    let document = harness.document();
    let menu = document.api::<unstyled::ContextMenuApi>(region);
    assert!(menu.toolbar(document).is_some());
}

/// Taps twice at the start of `text`, `holding` the second tap a while, and drags on to its middle
/// and below it.
fn drag_on(harness: &mut Harness, text: Rect, holding: bool) {
    let from = pos2(text.left() + 4.0, text.center().y);
    let to = pos2(text.left() + 40.0, text.center().y);
    harness.touch(TouchPhase::Start, from);
    harness.touch(TouchPhase::End, from);
    harness.touch(TouchPhase::Start, from);
    if holding {
        harness.advance(Duration::from_secs(1));
        harness.frame(Vec::new());
    }
    for at in [from + vec2(10.0, 0.0), from + vec2(28.0, 0.0), to] {
        harness.touch(TouchPhase::Move, at);
    }
    harness.touch(TouchPhase::End, to);
    harness.frame(Vec::new());
}
