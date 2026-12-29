use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// With no stops around it a list goes first in both directions, or it could not be scrolled before
/// the page's end; the page takes what is left of the drag, and of a fling.
#[test]
fn a_list_in_a_plain_page_scrolls_before_the_page_both_ways() {
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <PlainScroll @test_id="page">
                        <Frame height=200.0 />
                        <Frame height=300.0>
                            <PlainScroll @test_id="list">
                                <Frame height=400.0 />
                            </PlainScroll>
                        </Frame>
                        <Frame height=2000.0 />
                    </PlainScroll>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::sized(document, vec2(400.0, 600.0));
    harness.settle();
    let (page, list) = (harness.find("page"), harness.find("list"));
    let at = |harness: &Harness| {
        (
            harness.document().scroll_offset(list),
            harness.document().scroll_offset(page),
        )
    };
    let near = |(list, page): (f32, f32), to: (f32, f32)| {
        (list - to.0).abs() < 1.0 && (page - to.1).abs() < 1.0
    };

    harness.finger_drag_and_hold(pos2(200.0, 450.0), pos2(200.0, 400.0));
    let (part, still) = at(&harness);
    assert!(part > 20.0 && still == 0.0, "the list goes first");
    harness.finger_drag_and_hold(pos2(200.0, 450.0), pos2(200.0, 270.0));
    let (end, on) = at(&harness);
    assert_eq!(end, 100.0, "to its end");
    assert!(on > 80.0, "and then the page, to {on}");
    harness.finger_drag_and_hold(pos2(200.0, 200.0), pos2(200.0, 260.0));
    let (back, stays) = at(&harness);
    assert!(
        back < 60.0 && near((back, stays), (back, on)),
        "backwards the list goes first again"
    );
    harness.finger_drag_and_hold(pos2(200.0, 200.0), pos2(200.0, 500.0));
    assert!(near(at(&harness), (0.0, 0.0)));

    harness.finger_drag(&[pos2(200.0, 450.0), pos2(200.0, 425.0), pos2(200.0, 400.0)]);
    assert_eq!(at(&harness).1, 0.0);
    harness.settle();
    let (end, on) = at(&harness);
    assert_eq!(end, 100.0);
    assert!(on > 20.0, "a fling goes on into the page, to {on}");
}
