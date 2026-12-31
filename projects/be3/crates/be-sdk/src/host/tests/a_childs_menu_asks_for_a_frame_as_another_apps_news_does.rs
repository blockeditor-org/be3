use be_sdk_api::{
    ChildId, ChildPreview, ChildStatus, EditorInstanceId, EditorState, InteractionMode, MenuEntry,
};

use super::*;

/// Its placer shows the menu in the frame that shows the child, though it hears of it while it
/// draws that; of the rest of a child, the next frame does.
#[test]
fn a_childs_menu_asks_for_a_frame_as_another_apps_news_does() {
    let host = Host::default();
    let asks = |available: bool, menu: Vec<MenuEntry>| {
        host.set_child_statuses(vec![ChildStatus {
            instance: EditorInstanceId(1),
            view: ViewId::MAIN,
            child: ChildId(1),
            state: EditorState::default(),
            card: false,
            frame: ViewState {
                menu,
                ..ViewState::default()
            },
            available,
            active: true,
            taken_back: None,
            interaction: InteractionMode::Live,
            error: None,
            reopens: false,
            creation: None,
            preview: ChildPreview::default(),
            answer: None,
            picked: None,
            title: None,
            icon: None,
            group: None,
            raised: 0,
            rung: 0,
            unresponsive: false,
            notice: None,
        }]);
        host.asked_by_another_app.take()
    };
    assert!(!asks(false, Vec::new()), "it opens");
    assert!(!asks(true, Vec::new()), "it shows");
    assert!(asks(true, vec![MenuEntry::Separator]), "with a menu");
    assert!(!asks(true, vec![MenuEntry::Separator]), "the same one");
    assert!(asks(true, Vec::new()), "and without");
}
