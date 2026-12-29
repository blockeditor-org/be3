use super::*;

/// The view of its world the host hands with its screens (`editor-shown.view-frame`), a
/// camera's move, delays nothing else: an anchored view resized, then closed, in the same
/// delivery as a pan shows so in that frame.
#[test]
fn a_pan_with_an_anchored_views_change_shows_both_in_one_frame() {
    let mut rig = Rig::new(Some(space()));
    let small = Rect::from_min_size(pos2(220.0, 130.0), vec2(60.0, 40.0));
    let pan = |rig: &mut Rig, x: f32| {
        rig.requests[0].shown.view_frame = Some(be_sdk_api::ViewFrame {
            view: Rect::from_min_size(pos2(x, 0.0), vec2(100.0, 80.0)),
            scale: 1.0,
            placed: false,
        });
    };
    pan(&mut rig, 0.0);
    rig.open(vec![layer(1, 0, small)]);
    rig.draw();
    let first = rig.anchored_screens();
    assert_eq!(first.len(), 1);

    pan(&mut rig, 10.0);
    rig.open(vec![layer(
        1,
        0,
        Rect::from_min_size(small.min, vec2(90.0, 40.0)),
    )]);
    rig.draw();
    assert_eq!(
        rig.shared.seen.borrow().painted.last(),
        Some(&(ViewId(1), [90, 80])),
        "the anchored view is painted at its new size in the frame of the pan"
    );

    pan(&mut rig, 20.0);
    rig.open(Vec::new());
    rig.draw();
    assert!(
        rig.anchored_screens().is_empty(),
        "and closed, it leaves the layout in the frame of the pan"
    );
}
