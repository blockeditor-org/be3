use std::time::Duration;

use be_sdk_api::app::EditorEvent;

use super::*;

/// An app asks no frame of its own for input, an action or what its placer did with an editor
/// (be-sdk's `Delivery::comes_with_frame`), so the host asks for one whether it sent them for a
/// frame or queued them plainly; anything else queued plainly asks for none.
#[test]
fn what_comes_with_a_frame_asks_for_one_however_it_is_sent() {
    let due = |run: &Run<()>| run.pacing.will_draw(false, Duration::ZERO, 1);
    let mut run = running();
    run.queue([
        Outbound::App(AppCall::Describe(true)),
        Outbound::Event(
            EditorInstanceId(1),
            EditorEvent::Channel(be_sdk_api::blocks::ChannelEvent::Open([1; 16])),
        ),
    ]);
    assert!(
        !due(&run),
        "what does not come with a frame, queued, asks for none"
    );

    let framed = [
        Outbound::Event(EditorInstanceId(1), EditorEvent::Dismiss),
        Outbound::App(AppCall::RunAction {
            view: be_sdk_api::ViewRef {
                instance: EditorInstanceId(1),
                view: be_sdk_api::ViewId::MAIN,
            },
            id: "editor.undo".into(),
            anchor: None,
        }),
        Outbound::App(AppCall::NodeAction {
            screen: ScreenId(1),
            request: be_sdk_api::accesskit::ActionRequest {
                action: be_sdk_api::accesskit::Action::Click,
                target_tree: TreeId::ROOT,
                target_node: NodeId(1),
                data: None,
            }
            .into(),
        }),
        Outbound::App(AppCall::Input(be_sdk_api::InputBatch::new(
            ScreenId(1),
            false,
        ))),
    ];
    for message in framed {
        let mut run = running();
        assert!(message.comes_with_frame());
        run.queue([message.clone()]);
        assert!(due(&run), "{message:?}, queued, asks for a frame");
    }
}
