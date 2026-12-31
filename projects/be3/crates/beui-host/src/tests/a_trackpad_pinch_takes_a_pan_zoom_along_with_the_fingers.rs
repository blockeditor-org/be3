use super::*;
use crate::reactive::*;
use beui::input::TouchpadGesture;

#[test]
fn a_trackpad_pinch_takes_a_pan_zoom_along_with_the_fingers() {
    let document = build_node(move || {
        view! {
            <Scroll>
                <Frame height=300.0>
                    <PanZoomStage />
                </Frame>
                <Frame height=2000.0 />
            </Scroll>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let item = harness.find("item");
    let before = harness.rect(item);

    let by = Vec2::new(30.0, -20.0);
    harness.frame(vec![
        Input::PointerMoved(pos2(200.0, 150.0)),
        Input::Touchpad(TouchpadGesture::PinchBegan(2)),
        Input::Touchpad(TouchpadGesture::Pinched {
            delta: by,
            scale: 1.0,
            rotation: 0.0,
        }),
    ]);
    harness.frame(Vec::new());
    let after = harness.rect(item);
    assert!(
        ((after.min - before.min) - by).length() < 0.01 && after.size() == before.size(),
        "{before:?} to {after:?}"
    );
}
