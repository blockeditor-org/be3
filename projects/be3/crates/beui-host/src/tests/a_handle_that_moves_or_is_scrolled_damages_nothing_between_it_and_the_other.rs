use super::*;
use crate::CaretHandle;
use crate::geometry::vec2;
use crate::primitives::*;
use crate::reactive::*;

#[test]
fn a_handle_that_moves_or_is_scrolled_damages_nothing_between_it_and_the_other() {
    let _root = crate::reactive::RootScope::new();
    let text = NodeRef::new();
    let document = build_node(move || {
        view! {
            <Frame height=300.0>
                <PlainScroll @test_id="scroll">
                    <Text @node_ref=&text>{"a line\n".repeat(40)}</Text>
                </PlainScroll>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let shown = harness.find("scroll");
    let shown = harness.rect(shown);
    let line = "a line\n".len();
    let select = |harness: &mut Harness, end: usize| {
        let document = harness.document_mut();
        let text = document.texts_within(text.get())[0];
        let handles = vec![
            (line + 3, CaretHandle::Start, Color32::WHITE.into()),
            (end, CaretHandle::End, Color32::WHITE.into()),
        ];
        document.set_text_selection_handles(text, handles);
    };
    select(&mut harness, line * 11);
    harness.frame(vec![Input::PointerMoved(shown.center())]);

    // Where a handle was and where it is, for each of the two.
    let handle = beui::HANDLE_RADIUS * 2.0 + 2.0;
    let four = 4.0 * handle * handle;
    let damaged = |harness: &mut Harness, inputs: Vec<Input>| -> f32 {
        let output = harness.frame(inputs);
        let region = output.main().damage;
        region
            .rects()
            .iter()
            .map(|rect| rect.width() * rect.height())
            .sum()
    };
    select(&mut harness, line * 11 + 3);
    let moved = damaged(&mut harness, Vec::new());
    assert!(moved <= four, "{moved} of at most {four}");

    let by = 4.0;
    let scrolled = Input::Scroll(ScrollDelta::Pixels(vec2(0.0, -by)));
    let scrolled = damaged(&mut harness, vec![scrolled]);
    let most = four + shown.width() * by;
    assert!(scrolled <= most, "{scrolled} of at most {most}");
}
