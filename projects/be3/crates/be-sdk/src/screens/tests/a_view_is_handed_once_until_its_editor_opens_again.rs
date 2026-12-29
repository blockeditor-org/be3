use super::*;
use be_lib_geometry::{Rect, pos2, vec2};
use be_sdk_api::{EditorShown, ParentView, ViewFrame, ViewPlacement, ViewportMetrics};

const CANVAS: EditorInstanceId = EditorInstanceId(1);

fn request(screen: u64, view_frame: Option<ViewFrame>) -> ScreenRequest {
    ScreenRequest {
        screen: ScreenId(screen),
        instance: CANVAS,
        view: ViewId::MAIN,
        placement: ViewPlacement::Parent(ParentView::Main),
        frame: None,
        metrics: ViewportMetrics {
            logical: be_sdk_api::Vec2 { x: 100.0, y: 100.0 },
            visible: be_sdk_api::Pos2::ZERO,
            pixel_width: 100,
            pixel_height: 100,
            scale_factor: 1.0,
            raster: 1.0,
        },
        windows: false,
        host_place: None,
        origin: None,
        docked: false,
        anchor_space: None,
        fit: false,
        shown: at_view(view_frame),
        insets: Default::default(),
        effects: Default::default(),
    }
}

fn at_view(view_frame: Option<ViewFrame>) -> EditorShown {
    EditorShown {
        view_frame,
        ..EditorShown::default()
    }
}

fn at(x: f32) -> ViewFrame {
    ViewFrame {
        view: Rect::from_min_size(pos2(x, 0.0), vec2(100.0, 100.0)),
        scale: 1.0,
        placed: false,
    }
}

/// An editor's view is handed once as it changes (`screen-request.shown`): the same view
/// asked for again is not, of two that differ the first wins, a closed
/// editor is handed nothing, and one opened again is handed its view anew.
#[test]
fn a_view_is_handed_once_until_its_editor_opens_again() {
    let mut views = Handed::default();
    let open = |_| true;
    assert_eq!(
        views.changed(&[request(1, Some(at(0.0)))], open),
        [(CANVAS, at_view(Some(at(0.0))))]
    );
    assert_eq!(
        views.changed(&[request(1, Some(at(0.0)))], open),
        [],
        "the same view asked for again is not handed again"
    );
    assert_eq!(
        views.changed(
            &[request(1, Some(at(10.0))), request(2, Some(at(20.0)))],
            open
        ),
        [(CANVAS, at_view(Some(at(10.0))))],
        "of two views for one editor the first wins"
    );
    assert_eq!(
        views.changed(&[request(1, Some(at(30.0)))], |_| false),
        [],
        "an editor not open is handed nothing"
    );
    views.forget(CANVAS);
    assert_eq!(
        views.changed(&[request(1, Some(at(10.0)))], open),
        [(CANVAS, at_view(Some(at(10.0))))],
        "opened again, it is handed its view anew"
    );
}
