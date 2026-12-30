use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// How far a finger pulls what a scroll `fit` to its content or not, `height` tall in a window of 600,
/// holds, and that it goes back once let go.
fn pulled(fit: bool, height: f32, by: f32) -> f32 {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem>
                    <Frame height>
                        <styled::Scroll fit @test_id="scroll">
                            <Frame @test_id="first" height=80.0 />
                        </styled::Scroll>
                    </Frame>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    let rested = harness.rect(harness.find("first"));
    let from = rested.center();
    harness.touch(TouchPhase::Start, from);
    harness.touch(TouchPhase::Move, from + Vec2::new(0.0, by / 2.0));
    harness.touch(TouchPhase::Move, from + Vec2::new(0.0, by));
    let pulled = harness.rect(harness.find("first")).top() - rested.top();
    harness.touch(TouchPhase::End, from + Vec2::new(0.0, by));
    harness.settle();
    assert_eq!(harness.rect(harness.find("first")), rested);
    pulled
}

#[test]
fn a_page_with_nothing_to_scroll_bounces_and_a_box_in_it_does_not() {
    for by in [120.0, -60.0] {
        let page = pulled(false, 560.0, by);
        assert!(page * by > 0.0 && page.abs() > 10.0, "by {page}");
        assert!(page.abs() < by.abs(), "as a band");
        assert_eq!(pulled(false, 200.0, by), 0.0, "a box in a page");
        assert_eq!(pulled(true, 560.0, by), 0.0, "one as long as its content");
    }
}
