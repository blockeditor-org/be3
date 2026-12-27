use be_sdk_api::{
    EditorInstanceId, EditorShown, ParentView, Pos2, ScreenId, ScreenRequest, Vec2, ViewId,
    ViewPlacement, ViewportMetrics,
};

use super::*;
use crate::{Instance, Waker, editor_session::EditorSession, screens::Screens, wire::Delivery};

const EDITOR: EditorInstanceId = EditorInstanceId(1);

struct Still;

impl Instance for Still {
    fn connect(&mut self, _block_id: Uuid) {}

    fn open_view(&mut self, _view: be_sdk_api::View) {}
}

fn screen() -> ScreenRequest {
    ScreenRequest {
        screen: ScreenId(1),
        instance: EDITOR,
        view: ViewId::MAIN,
        placement: ViewPlacement::Parent(ParentView::Main),
        frame: None,
        metrics: ViewportMetrics {
            logical: Vec2 { x: 100.0, y: 80.0 },
            visible: Pos2::ZERO,
            pixel_width: 100,
            pixel_height: 80,
            scale_factor: 1.0,
            raster: 1.0,
        },
        windows: false,
        host_place: None,
        origin: None,
        docked: false,
        anchor_space: None,
        fit: false,
        shown: EditorShown::default(),
        insets: Default::default(),
    }
}

/// An editor whose app may be killed any time after says where it stood first.
#[test]
fn view_state_waiting_goes_at_once_as_its_editor_hides_closes_or_is_put_away() {
    let session = |fixture: &Fixture| {
        let host = fixture.editor.host().clone();
        EditorSession::adopt(EDITOR, Box::new(Still), host)
    };
    let hides = |fixture: &Fixture| {
        session(fixture).set_shown(EditorShown {
            hidden: true,
            ..EditorShown::default()
        });
    };
    let is_put_away = |fixture: &Fixture| {
        let mut screens = Screens::new(Vec::new(), Waker::default());
        screens.adopt(EDITOR, session(fixture));
        screens.release();
    };
    let loses_its_last_screen = |fixture: &Fixture| {
        let mut screens = Screens::new(Vec::new(), Waker::default());
        screens.adopt(EDITOR, session(fixture));
        screens.deliver(Delivery::Screens(vec![screen()]));
        assert!(fixture.editor.host().holds_view_state());
        screens.deliver(Delivery::Screens(Vec::new()));
    };
    for (what, goes) in [
        ("hides", &hides as &dyn Fn(&Fixture)),
        ("is put away", &is_put_away),
        ("loses its last screen", &loses_its_last_screen),
    ] {
        let mut fixture = Fixture::new();
        fixture.frame(Duration::ZERO, Some(1));
        fixture.frame(Duration::ZERO, Some(2));
        assert_eq!(fixture.sent(), 0);
        goes(&fixture);
        assert_eq!((fixture.sent(), fixture.heard()), (1, Some(2)), "it {what}");
    }

    let mut fixture = Fixture::new();
    fixture.frame(Duration::ZERO, Some(1));
    fixture.frame(Duration::ZERO, Some(2));
    assert_eq!(fixture.sent(), 0);
    // Closing hands what it sent to the replica of the block, so none is left here either way.
    let executor = crate::wire::Shared::default().executor();
    executor.enter(|| session(&fixture).close());
    assert!(
        !fixture.editor.host().holds_view_state(),
        "it closes with nothing left to send"
    );
}
