use super::*;
use be_sdk_api::shell_types::DragOver;

/// An editor that knows nothing of drags takes no drop, and its host hears so with the frame,
/// once; one that answers is the only one heard.
#[test]
fn a_drop_an_editor_does_not_answer_in_its_frame_it_did_not_take() {
    let host = EditorHost::new(Waker::default());
    let mut session = EditorSession::adopt(EditorInstanceId(1), Box::new(Plain), host.clone());
    let mut answers = |dropped: bool, answer: Option<Rect>| {
        session.drag_heard(crate::DragHeard::Over(Some(DragOver {
            view: ViewId::MAIN,
            pos: be_sdk_api::Pos2::ZERO,
            items: None,
            action: be_sdk_api::DropAction::Move,
            dropped,
            own: false,
        })));
        if let Some(put) = answer {
            host.answer_drop(Some(put));
        }
        for _ in 0..2 {
            session.commit(&mut commit());
        }
        let told = host.take_told();
        told.into_iter()
            .filter_map(|message| match message {
                ShellMessage::Dropped(put) => Some(put),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let put = Rect::from_min_size(be_sdk_api::Pos2::ZERO, be_sdk_api::Vec2::splat(9.0));
    assert_eq!(answers(false, None), [], "it hovers");
    assert_eq!(answers(true, None), [None]);
    assert_eq!(answers(true, Some(put)), [Some(put)]);
}
