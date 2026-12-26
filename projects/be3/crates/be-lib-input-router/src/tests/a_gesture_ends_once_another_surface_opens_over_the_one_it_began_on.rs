use super::*;
use be_lib_geometry::vec2;

#[test]
fn a_gesture_ends_once_another_surface_opens_over_the_one_it_began_on() {
    let test = canvas_with_editor();
    let at = Input::PointerMoved(pos2(250.0, 250.0));
    let scrolled = Input::Scroll(ScrollDelta::Pixels(vec2(0.0, 4.0)));
    let pinched = Input::Touchpad(TouchpadGesture::Swiped(vec2(1.0, 0.0)));
    for (began, moved, ended) in [
        (Input::ScrollStarted, scrolled, Input::ScrollEnded),
        (
            Input::Touchpad(TouchpadGesture::SwipeBegan(3)),
            pinched.clone(),
            Input::Touchpad(TouchpadGesture::SwipeEnded(true)),
        ),
        (
            Input::Touchpad(TouchpadGesture::PinchBegan(2)),
            pinched,
            Input::Touchpad(TouchpadGesture::PinchEnded(true)),
        ),
    ] {
        let mut router = Router::new(ROOT);
        router.route(&test, at.clone());
        let holder = targets(&router.route(&test, began))[0];
        assert_eq!(
            router.let_go(|target| target == ROOT),
            [Routed::Input {
                target: holder,
                input: ended.clone(),
            }]
        );
        assert_eq!(router.let_go(|target| target == ROOT), []);
        for rest in [moved, ended] {
            assert_eq!(targets(&router.route(&test, rest)), []);
        }
    }
}
