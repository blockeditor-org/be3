use be_sdk_api::{
    EditorShown, InputBatch, ParentView, Pos2, ScreenRequest, Vec2, ViewId, ViewPlacement,
    ViewportMetrics, shell_types::SurfaceEvent,
};

use super::*;

fn screen(editor: u64) -> ScreenRequest {
    ScreenRequest {
        screen: ScreenId(editor),
        instance: EditorInstanceId(editor),
        view: ViewId::MAIN,
        placement: ViewPlacement::Parent(ParentView::Main),
        metrics: ViewportMetrics {
            logical: Vec2 { x: 100.0, y: 100.0 },
            visible: Pos2::ZERO,
            pixel_width: 100,
            pixel_height: 100,
            scale_factor: 1.0,
            raster: 1.0,
        },
        frame: None,
        windows: false,
        host_place: None,
        docked: false,
        anchor_space: None,
        origin: None,
        fit: false,
        shown: EditorShown::default(),
        insets: Default::default(),
        effects: Default::default(),
    }
}

/// An editor opened and closed while the app was starting leaves nothing of it queued: the app
/// would hear of a screen of an editor it was never told of. What was for others stays, in order.
#[test]
fn an_editor_closed_before_the_app_was_told_of_it_is_never_sent() {
    let mut run = Run::<()>::new(Session::new("Test", None), Preferences::default());
    run.session.start(0);
    let input = |editor: u64| {
        AppCall::Input(InputBatch {
            screen: ScreenId(editor),
            events: Vec::new(),
            every_sample: false,
            dismissed: Vec::new(),
        })
    };
    let dismiss = |editor| AppCall::Surface(EditorInstanceId(editor), SurfaceEvent::Dismiss);
    run.open_once_started(EditorInstanceId(7));
    run.open_once_started(EditorInstanceId(8));
    let queued = run.queue([
        AppCall::Screens(vec![screen(7), screen(8)]),
        AppCall::Configure(1),
        input(7),
        input(8),
        dismiss(7),
        dismiss(8),
    ]);
    assert!(queued.is_empty(), "the app has yet to say hello");
    assert!(run.close_unopened(EditorInstanceId(7)));

    connect(&mut run);
    assert_eq!(run.take_opening(), [EditorInstanceId(8)]);
    assert!(
        !run.close_unopened(EditorInstanceId(8)),
        "one the app was told of is the app's to close"
    );
    assert_eq!(
        run.deliverable(),
        [
            AppCall::Screens(vec![screen(8)]),
            AppCall::Configure(1),
            input(8),
            dismiss(8),
        ]
    );
}
