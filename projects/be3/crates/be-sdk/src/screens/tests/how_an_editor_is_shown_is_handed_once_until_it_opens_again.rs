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

const ON_PHONE: EditorShown = EditorShown {
    presenting: false,
    on_phone: true,
    hidden: false,
    dialog: None,
};

const PRESENTING: EditorShown = EditorShown {
    presenting: true,
    on_phone: false,
    hidden: false,
    dialog: None,
};

const HIDDEN: EditorShown = EditorShown {
    presenting: false,
    on_phone: false,
    hidden: true,
    dialog: None,
};

/// An editor's view is handed once as it changes (`screen-request.shown`): the same view
/// asked for again is not, of two that differ the first wins, a closed
/// editor is handed nothing, and one opened again is handed its view anew.
#[test]
fn how_an_editor_is_shown_is_handed_once_until_it_opens_again() {
    let mut views = Handed::default();
    let open = |_| true;
    assert_eq!(
        views.changed(&[request(1, ON_PHONE)], open),
        [(CANVAS, ON_PHONE)]
    );
    assert_eq!(
        views.changed(&[request(1, ON_PHONE)], open),
        [],
        "shown the same way it is not handed again"
    );
    assert_eq!(
        views.changed(&[request(1, PRESENTING), request(2, HIDDEN)], open),
        [(CANVAS, PRESENTING)],
        "of two ways for one editor the first wins"
    );
    assert_eq!(
        views.changed(&[request(1, HIDDEN)], |_| false),
        [],
        "an editor not open is handed nothing"
    );
    views.forget(CANVAS);
    assert_eq!(
        views.changed(&[request(1, PRESENTING)], open),
        [(CANVAS, PRESENTING)],
        "opened again, it is handed it anew"
    );
}
