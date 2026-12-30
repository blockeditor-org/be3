use std::time::Duration;

use super::*;

/// An app asks no frame of its own for input or an action (be-sdk's
/// `Delivery::comes_with_frame`), so the host asks for one whether it sent them for a frame or
/// queued them plainly; anything else queued plainly asks for none.
#[test]
fn what_comes_with_a_frame_asks_for_one_however_it_is_sent() {
    let due = |run: &Run<()>| run.pacing.will_draw(Duration::ZERO, 1);
    let mut run = running();
    run.queue([AppCall::Surroundings(Surroundings::default())]);
    assert!(
        !due(&run),
        "what does not come with a frame, queued, asks for none"
    );

    let framed = [
        AppInput::RunAction {
            view: be_sdk_api::ViewRef {
                instance: EditorInstanceId(1),
                view: be_sdk_api::ViewId::MAIN,
            },
            id: "editor.undo".into(),
            anchor: None,
        },
        AppInput::NodeAction {
            screen: ScreenId(1),
            request: be_sdk_api::accesskit::ActionRequest {
                action: be_sdk_api::accesskit::Action::Click,
                target_tree: TreeId::ROOT,
                target_node: NodeId(1),
                data: None,
            }
            .into(),
        },
        AppInput::Batch(be_sdk_api::InputBatch::new(ScreenId(1), false)),
    ];
    for input in framed {
        let message = AppCall::Input(input);
        let mut run = running();
        assert!(message.comes_with_frame());
        run.queue([message.clone()]);
        assert!(due(&run), "{message:?}, queued, asks for a frame");
    }
}
