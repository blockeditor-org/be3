use super::*;
use crate::primitives::Frame;
use crate::styled::*;

#[test]
fn a_toast_only_its_buttons_answer_has_no_x_and_is_not_swiped() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        let area = NodeRef::new();
        view! {
            <Frame @node_ref=&area width={VIEWPORT.x} height={VIEWPORT.y}>
                <Toasts
                    anchor={area}
                    toasts={vec![Toast {
                        id: 1,
                        message: "Logging out".to_owned(),
                        sticky: true,
                        actions: vec![ToastAction {
                            key: "cancel".to_owned(),
                            label: "Cancel".to_owned(),
                        }],
                        ..Toast::default()
                    }]}
                />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let output = harness.frame(Vec::new());
    assert!(output.test_id_rect("toast.1.dismiss").is_none());
    let rests = output.test_id_rect("toast.1").expect("the toast shows");

    let from = rests.min + vec2(20.0, 12.0);
    harness.frame(vec![
        Input::PointerMoved(from),
        Input::PointerButton {
            pos: from,
            button: PointerButton::Primary,
            pressed: true,
        },
    ]);
    harness.frame(vec![Input::PointerMoved(from + vec2(200.0, 0.0))]);
    assert_eq!(
        harness.frame(Vec::new()).test_id_rect("toast.1"),
        Some(rests)
    );
}
