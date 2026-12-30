use super::*;
use crate::embedded::tests::{draws_dimming, on_two_screens};

#[test]
fn a_press_on_a_menu_of_a_child_taking_the_frame_leaves_it_that() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = on_two_screens();
        let menu = rect((10.0, 10.0), (100.0, 90.0));
        draws_dimming(&app, be_sdk_api::ViewAnchor::Rect(menu), menu, 0);
        let mut child = up(1, ChildMode::Live);
        shows(&child, &app, EditorInstanceId(1));
        child.framing = true;
        let mut children = placing(vec![child]);
        let mut pressed = |layer| {
            children.revoke(&[Pressed {
                layer,
                escape: false,
            }]);
            !children.frame_revoked.is_empty()
        };
        assert!(!pressed(app.anchored()[0].layer.id), "its menu is its own");
        assert!(pressed(PLACER));
    });
}
