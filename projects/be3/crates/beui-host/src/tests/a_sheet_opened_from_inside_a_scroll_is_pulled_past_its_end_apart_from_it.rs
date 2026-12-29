use super::*;
use crate::primitives::Frame;
use crate::primitives::List;
use crate::reactive::*;
use crate::styled::*;

/// A sheet lies over the page that opened it: a pull past its end lifts it, as one opened
/// anywhere else, and leaves the page under it where it was.
#[test]
fn a_sheet_opened_from_inside_a_scroll_is_pulled_past_its_end_apart_from_it() {
    let _root = crate::reactive::RootScope::new();
    let page = NodeRef::new();
    let document = build_node(move || {
        view! {
            <Scroll @node_ref=&page>
                <List spacing=0.0>
                    <ModalSheet open=true detent=Detent::Fit on_dismiss={|| ()}>
                        <Frame height=120.0 />
                    </ModalSheet>
                    <Frame height=2000.0 />
                </List>
            </Scroll>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let handle = harness.find("sheet.handle");
    let fitted = harness.rect(handle).top();
    let from = pos2(200.0, fitted + 60.0);
    harness.touch(TouchPhase::Start, from);
    for step in 1..=20 {
        harness.touch(TouchPhase::Move, from - vec2(0.0, step as f32 * 10.0));
    }
    assert!(
        harness.rect(handle).top() < fitted - 20.0,
        "the sheet lifts"
    );
    assert_eq!(
        harness.document().scroll_offset(page.get()),
        0.0,
        "and the page under it stays"
    );
}
