use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::BackSlide;
use beui::input::{BackEdge, BackGesture};
use std::time::Duration;

/// A page swiped back and let go while the finger moves goes on at its speed, without a stop. One
/// whose finger rested first, which sends nothing as it rests, sets out from rest instead. A slow
/// frame between the last move and letting go is no rest: they say when they happened.
#[test]
fn a_page_swiped_back_goes_on_at_the_speed_the_finger_has_as_it_lets_go() {
    let soon = Duration::from_millis(8);
    let (step, thrown) = let_go_after(soon, soon);
    assert!(
        thrown > step * 0.9,
        "it goes on at the finger's speed, {thrown} a frame after {step}"
    );
    let slow = Duration::from_millis(100);
    let (step, thrown) = let_go_after(soon, slow);
    assert!(
        thrown > step * 0.9,
        "a slow frame leaves it the finger's speed, {thrown} a frame after {step}"
    );
    let (step, rested) = let_go_after(slow, slow);
    assert!(
        rested < step * 0.7,
        "it sets out slowly after a rest, {rested} a frame after {step}"
    );
}

/// How far a swipe carries a page each frame, and how far the page goes in the first once it is
/// let go `rested` after the finger last moved, which is heard of after `heard`.
fn let_go_after(rested: Duration, heard: Duration) -> (f32, f32) {
    let _root = crate::reactive::RootScope::new();
    let page = NodeRef::new();
    let document = build_node(move || {
        view! {
            <BackSlide>
                <Text color=Color32::WHITE @node_ref={&page}>"Page"</Text>
            </BackSlide>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let resting = harness.rect(page.get()).left();
    harness.frame(vec![Input::Back(BackGesture::Started {
        edge: BackEdge::Left,
    })]);
    for progress in [0.25, 0.5, 0.75, 1.0] {
        harness.frame(vec![Input::Back(BackGesture::Progressed(progress))]);
    }
    let let_go = harness.context().clock().now() + rested;
    harness.pause(heard);
    let held = harness.rect(page.get()).left();
    (harness.runner()).push(Incoming::points(Input::Back(BackGesture::Invoked)).at(Some(let_go)));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    (
        (held - resting) / 4.0,
        harness.rect(page.get()).left() - held,
    )
}
