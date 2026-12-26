use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// A page is swapped while a finger holds a button of it: the finger lifts from nothing, and the
/// next tap works.
#[test]
fn a_finger_lifts_from_a_control_that_went_as_it_was_held() {
    let _root = crate::reactive::RootScope::new();
    let page = create_signal(1_u32);
    let taps = create_signal(Vec::new());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Dynamic value={page}>|page: u32|
                    <unstyled::Button
                        @test_id={format!("page.{page}")}
                        on_click={move || taps.update(|taps| taps.push(page))}
                    >|_: ButtonHandle|
                        <Frame width={VIEWPORT.x} height={VIEWPORT.y} />
                    </unstyled::Button>
                </Dynamic>
            </List>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    let at = pos2(40.0, 40.0);
    harness.touch(TouchPhase::Start, at);
    page.set(2);
    harness.frame(Vec::new());
    harness.touch(TouchPhase::End, at);
    harness.settle();
    assert_eq!(taps.get_untracked(), Vec::<u32>::new());

    harness.touch(TouchPhase::Start, at);
    harness.touch(TouchPhase::End, at);
    harness.settle();
    assert_eq!(taps.get_untracked(), vec![2]);
}
