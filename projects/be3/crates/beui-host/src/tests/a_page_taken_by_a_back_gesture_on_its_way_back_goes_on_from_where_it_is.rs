use super::*;
use crate::primitives::*;
use crate::reactive::*;
use beui::input::{BackEdge, BackGesture};

/// A back gesture begun while the page of one cancelled still returns takes the page where it is.
#[test]
fn a_page_taken_by_a_back_gesture_on_its_way_back_goes_on_from_where_it_is() {
    let _root = crate::reactive::RootScope::new();
    let page = NodeRef::new();
    let document = build_node(move || {
        view! {
            <beui::styled::BackSlide>
                <Frame @node_ref={&page} width={VIEWPORT.x} height={VIEWPORT.y} />
            </beui::styled::BackSlide>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let started = || {
        Input::Back(BackGesture::Started {
            edge: BackEdge::Left,
        })
    };
    harness.frame(vec![started(), Input::Back(BackGesture::Progressed(1.0))]);
    harness.frame(vec![Input::Back(BackGesture::Cancelled)]);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let left = |harness: &Harness| harness.rect(page.get()).left();
    let returning = left(&harness);
    assert!(returning > 1.0, "the page is still on its way back");

    harness.frame(vec![started()]);
    let taken = left(&harness);
    assert!(
        taken > 0.0 && taken <= returning,
        "it is taken where it is, not from its rest: {returning} then {taken}"
    );
    harness.frame(vec![Input::Back(BackGesture::Progressed(0.5))]);
    assert!(left(&harness) > taken, "and follows the finger from there");
    harness.frame(vec![Input::Back(BackGesture::Cancelled)]);
    harness.settle();
    assert_eq!(left(&harness), 0.0);
}
