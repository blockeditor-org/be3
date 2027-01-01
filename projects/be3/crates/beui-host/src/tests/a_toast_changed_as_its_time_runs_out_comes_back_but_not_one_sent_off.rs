use super::*;
use crate::primitives::Frame;
use crate::styled::*;

#[test]
fn a_toast_changed_as_its_time_runs_out_comes_back_but_not_one_sent_off() {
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
    let rests = harness.next_rect("toast.1");
    let slides = |harness: &mut Harness| {
        harness.advance(Duration::from_millis(30));
        harness.frame(Vec::new());
        let document = harness.document();
        let sliding = document.find_test_id("toast.1");
        let sliding = sliding.and_then(|toast| document.node_rect(toast));
        assert!(sliding.is_some());
        assert_ne!(sliding, rests, "it is on its way off");
    };
    harness.advance(TOAST_DURATION);
    harness.frame(Vec::new());
    slides(&mut harness);
    toasts.set(vec![toast("Copying 2 of 2")]);
    harness.settle();
    let along = |rect: Option<Rect>| rect.map(|rect| (rect.top(), rect.bottom()));
    assert_eq!(
        along(harness.next_rect("toast.1")),
        along(rests),
        "what it says now is new"
    );

    let dismiss = harness.find("toast.1.dismiss");
    harness.click(harness.center(dismiss));
    slides(&mut harness);
    toasts.set(vec![toast("Copied")]);
    harness.settle();
    assert!(
        toasts.with_untracked(Vec::is_empty),
        "a person who sent it off is not shown it again"
    );
}
