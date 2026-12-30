use be_block_content::presence::{PresenceKind, UserActive};
use be_sdk_api::{EditorContext, EditorInstanceId, EditorShown, FrameSpec, OpenBlock, OpeningKind};

use super::view_state_waiting_goes_at_once_as_its_editor_hides_closes_or_is_put_away::screen;
use super::*;
use crate::{Waker, editor_session::EditorSession, screens::Screens, wire::Delivery};

const EDITOR: EditorInstanceId = EditorInstanceId(1);

#[test]
fn only_an_editor_someone_looks_at_shows_its_user_as_active() {
    let host = Host::default();
    let views = Box::new(|_: &crate::Module| panic!("it draws no frame"));
    let mut session = EditorSession::new(EDITOR, host.clone(), Box::new(|_| Box::new(())), views);
    let block = OpeningKind::Block(OpenBlock {
        block_id: Uuid::from_u128(8),
        block_type: Uuid::from_u128(9),
        view_block: None,
        page_origin: String::new(),
        host_palette: false,
    });
    let context = EditorContext {
        presence: true,
        ..EditorContext::default()
    };
    session.open(block, context);
    let mut screens = Screens::new(Vec::new(), Waker::default());
    screens.adopt(EDITOR, session);
    let mut shown = |frame: Option<FrameSpec>, hidden| {
        let mut asked = screen();
        asked.frame = frame;
        asked.shown = EditorShown {
            hidden,
            ..EditorShown::default()
        };
        screens.deliver(Delivery::Screens(vec![asked]));
        let shown = host.take_shown_presence().into_iter();
        let mut told = shown.filter(|shown| shown.kind == UserActive::ID);
        told.next().map(|told| told.value.is_some())
    };
    let framed = || Some(FrameSpec::default());
    assert_eq!(shown(None, false), None, "a preview, or in another");
    assert_eq!(shown(framed(), false), Some(true), "a tab, or entered");
    assert_eq!(shown(framed(), false), None, "it is told once");
    assert_eq!(shown(framed(), true), Some(false), "behind another tab");
    assert_eq!(shown(framed(), false), Some(true));
    assert_eq!(shown(None, false), Some(false), "left");
}
