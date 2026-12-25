use be_sdk_api::{EditorInstanceId, EditorShown};

use super::*;
use crate::{Instance, Waker, editor_session::EditorSession, screens::Screens};

const EDITOR: EditorInstanceId = EditorInstanceId(1);

struct Still;

impl Instance for Still {
    fn connect(&mut self, _block_id: Uuid) {}

    fn open_view(&mut self, _view: be_sdk_api::View) {}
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
    for (what, goes) in [
        ("hides", &hides as &dyn Fn(&Fixture)),
        ("is put away", &is_put_away),
    ] {
        let mut fixture = Fixture::new();
        fixture.frame(Duration::ZERO, Some(1));
        fixture.frame(Duration::ZERO, Some(2));
        assert_eq!((fixture.sent(), fixture.heard()), (1, Some(1)));
        goes(&fixture);
        assert_eq!((fixture.sent(), fixture.heard()), (1, Some(2)), "it {what}");
    }

    let mut fixture = Fixture::new();
    fixture.frame(Duration::ZERO, Some(1));
    fixture.frame(Duration::ZERO, Some(2));
    assert_eq!(fixture.sent(), 1);
    // Closing hands what it sent to the replica of the block, so none is left here either way.
    let executor = crate::wire::Shared::default().executor();
    executor.enter(|| session(&fixture).close());
    assert!(
        !fixture.editor.host().holds_view_state(),
        "it closes with nothing left to send"
    );
}
