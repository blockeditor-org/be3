use super::*;
use crate::primitives::{Frame, List};
use crate::reactive::*;

/// What a sheet lowered by its grip held scrolled gets shorter than that: back at its top it shows
/// the end of what is left, not past it.
#[test]
fn a_lowered_sheet_whose_content_gets_shorter_ends_where_it_does() {
    let _root = RootScope::new();
    let last = NodeRef::new();
    let length = create_signal(1960.0_f32);
    let document = build_node(move || {
        view! {
            <ModalSheet open=true>
                <List spacing=0.0>
                    <Frame height={move || Extent::px(length.get())} />
                    <Frame @node_ref=&last height=40.0 />
                </List>
            </ModalSheet>
        }
    });
    let mut harness = Harness::sized(document, vec2(400.0, 600.0));
    harness.settle();
    harness.scroll_at(pos2(200.0, 400.0), vec2(0.0, -300.0), Modifiers::NONE);
    harness.settle();
    let handle = harness.find("sheet.handle");
    let top = harness.rect(handle).top();
    let from = harness.center(handle);
    harness.touch(TouchPhase::Start, from);
    harness.touch(TouchPhase::Move, from + vec2(0.0, 60.0));
    harness.touch(TouchPhase::Move, from + vec2(0.0, 120.0));
    length.set(600.0);
    harness.frame(Vec::new());
    harness.touch(TouchPhase::Move, from + vec2(0.0, 30.0));
    harness.pause(Duration::from_millis(200));
    harness.touch(TouchPhase::End, from + vec2(0.0, 30.0));
    harness.settle();
    assert_eq!(harness.rect(handle).top(), top, "it is back at its top");
    assert_eq!(
        harness.rect(last.get()).bottom(),
        592.0,
        "what it holds ends where it does, off the screen's foot"
    );
}
