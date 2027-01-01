use super::*;
use crate::primitives::*;
use crate::reactive::*;

#[test]
fn a_handle_under_an_outer_lists_sticky_header_is_neither_drawn_nor_pressed() {
    let _root = crate::reactive::RootScope::new();
    let text = NodeRef::new();
    let document = build_node(move || {
        view! {
            <Frame height=200.0>
                <PlainScroll @test_id="scroll">
                    <List spacing=0.0>
                        <ListItem sticky=Sticky::Start>
                            <Frame height=60.0 fill=Color32::BLACK />
                        </ListItem>
                        <Frame height=100.0>
                            <PlainScroll>
                                <Text @node_ref=&text>{"a line\n".repeat(20)}</Text>
                            </PlainScroll>
                        </Frame>
                        <Frame height=600.0 />
                    </List>
                </PlainScroll>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let document = harness.document_mut();
    let held = document.texts_within(text.get())[0];
    let handles = vec![(3, crate::CaretHandle::End, Color32::WHITE.into())];
    document.set_text_selection_handles(held, handles);
    harness.frame(Vec::new());
    assert_eq!(drawn(&mut harness), 1);

    let scroll = harness.find("scroll");
    let below = harness.rect(scroll).left_bottom() + vec2(10.0, -10.0);
    harness.scroll_at(below, vec2(0.0, -40.0), Modifiers::NONE);
    harness.advance(Duration::from_secs(1));
    assert_eq!(drawn(&mut harness), 0, "its line lies under the header");
}

fn drawn(harness: &mut Harness) -> usize {
    let output = harness.frame(Vec::new());
    let shapes = output.main().shapes();
    let handles = shapes.iter().filter(|shape| {
        matches!(shape, crate::native::Shape::Rect { rect, .. }
            if rect.size() == Vec2::splat(beui::HANDLE_RADIUS * 2.0))
    });
    handles.count()
}
