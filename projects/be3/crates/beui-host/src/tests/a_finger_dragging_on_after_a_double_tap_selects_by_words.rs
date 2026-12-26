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
    drag_on(&mut harness, input.text(), false);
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
    let region = region.get();
    drag_on(&mut harness, text.get(), true);
    assert_eq!(selected_text(&mut harness, region), "one two");
    let document = harness.document();
    let menu = document.api::<unstyled::ContextMenuApi>(region);
    assert!(menu.toolbar(document).is_some());
}

/// Taps twice at the start of `text`, `holding` the second tap a while, and drags on up past it, and
/// back to its middle.
fn drag_on(harness: &mut Harness, text: NodeId, holding: bool) {
    let rect = harness.rect(text);
    let from = pos2(rect.left() + 4.0, rect.center().y);
    let to = pos2(rect.left() + 40.0, rect.center().y);
    harness.touch(TouchPhase::Start, from);
    harness.touch(TouchPhase::End, from);
    harness.touch(TouchPhase::Start, from);
    if holding {
        harness.advance(Duration::from_secs(1));
        harness.frame(Vec::new());
    }
    for up in [10.0, 28.0, 80.0] {
        harness.touch(TouchPhase::Move, from - vec2(0.0, up));
    }
    harness.frame(Vec::new());
    assert_eq!(harness.rect(text), rect, "the finger scrolls nothing");
    harness.touch(TouchPhase::Move, to);
    harness.touch(TouchPhase::End, to);
    harness.frame(Vec::new());
}
