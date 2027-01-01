use super::*;
use be_sdk_api::{EditorShown, ParentView, ViewPlacement, ViewportMetrics};

const CANVAS: EditorInstanceId = EditorInstanceId(1);

fn request(screen: u64, shown: EditorShown) -> ScreenRequest {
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
        shown,
        insets: Default::default(),
        effects: Default::default(),
    }
}

/// Sized `width` wide.
fn at(width: f32) -> EditorShown {
    EditorShown {
        size: Some(be_lib_geometry::vec2(width, 100.0)),
        ..EditorShown::default()
    }
}

/// An editor's view is handed once as it changes (`screen-request.shown`): the same view
/// asked for again is not, of two that differ the first wins, a closed
/// editor is handed nothing, and one opened again is handed its view anew.
#[test]
fn how_an_editor_is_shown_is_handed_once_until_it_opens_again() {
    let mut views = Handed::default();
    let open = |_| true;
    assert_eq!(
        views.changed(&[request(1, at(5.0))], open),
        [(CANVAS, at(5.0))]
    );
    assert_eq!(
        views.changed(&[request(1, at(5.0))], open),
        [],
        "shown the same way it is not handed again"
    );
    assert_eq!(
        views.changed(&[request(1, at(10.0)), request(2, at(20.0))], open),
        [(CANVAS, at(10.0))],
        "of two ways for one editor the first wins"
    );
    assert_eq!(
        views.changed(&[request(1, at(30.0))], |_| false),
        [],
        "an editor not open is handed nothing"
    );
    views.forget(CANVAS);
    assert_eq!(
        views.changed(&[request(1, at(10.0))], open),
        [(CANVAS, at(10.0))],
        "opened again, it is handed it anew"
    );
}
