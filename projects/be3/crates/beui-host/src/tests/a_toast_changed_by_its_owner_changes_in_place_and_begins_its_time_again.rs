use super::*;
use crate::primitives::Frame;
use crate::styled::*;

#[test]
fn a_toast_changed_by_its_owner_changes_in_place_and_begins_its_time_again() {
    let _root = crate::reactive::RootScope::new();
    let toast = |message: &str| Toast {
        id: 1,
        message: message.to_owned(),
        ..Toast::default()
    };
    let toasts = create_signal(vec![toast("Copying 1 of 2")]);
    let document = build_node(move || {
        let area = NodeRef::new();
        view! {
            <Frame @node_ref=&area width={VIEWPORT.x} height={VIEWPORT.y}>
                <Toasts
                    anchor={area}
                    toasts={toasts}
                    on_dismiss={move |id: u64| {
                        toasts.update(|toasts| toasts.retain(|toast| toast.id != id))
                    }}
                />
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let before = harness
        .next_rect("toast.1")
        .map(|rect| (rect.top(), rect.bottom()));
    assert!(before.is_some(), "the toast shows");

    harness.advance(TOAST_DURATION / 2);
    harness.frame(Vec::new());
    toasts.set(vec![toast("Copying 2 of 2")]);
    assert_eq!(
        harness
            .next_rect("toast.1")
            .map(|rect| (rect.top(), rect.bottom())),
        before,
        "it stays where it rests rather than sliding in again"
    );

    harness.advance(TOAST_DURATION * 3 / 4);
    harness.frame(Vec::new());
    harness.settle();
    assert!(
        harness.next_rect("toast.1").is_some(),
        "its time began again as it changed"
    );
    harness.advance(TOAST_DURATION / 2);
    harness.frame(Vec::new());
    harness.settle();
    assert!(toasts.with_untracked(Vec::is_empty), "and then runs out");
}
