use super::*;
use crate::primitives::Frame;
use crate::styled::*;

#[test]
fn a_toast_goes_away_when_dismissed_or_when_its_time_is_up() {
    let toast = |id: u64| Toast {
        id,
        message: format!("Toast {id}"),
        danger: id == 1,
        ..Toast::default()
    };
    let document = build_node(move || {
        let area = NodeRef::new();
        let toasts = create_signal(vec![toast(1), toast(2)]);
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
    // The toasts slide in before they can be pressed where they rest.
    harness.settle();
    harness.frame(Vec::new());
    let first = harness
        .test_ids()
        .rect("toast.1")
        .expect("the first toast shows");
    let second = harness
        .test_ids()
        .rect("toast.2")
        .expect("the second toast shows");
    assert!(first.bottom() <= second.top(), "the toasts stack in order");
    assert!(
        (second.center().x - VIEWPORT.x / 2.0).abs() < 1.0 && second.bottom() > VIEWPORT.y - 40.0,
        "the toasts lie by the middle of the foot, at {second:?}"
    );

    let dismiss = harness
        .test_ids()
        .rect("toast.1.dismiss")
        .expect("a toast has a dismiss button")
        .center();
    assert!(read_out(&mut harness, "Toast 1"));
    harness.click(dismiss);
    harness.frame(Vec::new());
    assert!(
        !read_out(&mut harness, "Toast 1"),
        "one on its way off is read out no more"
    );
    assert!(read_out(&mut harness, "Toast 2"));
    // It slides off before it goes.
    harness.settle();
    harness.frame(Vec::new());
    assert!(
        harness.test_ids().rect("toast.1").is_none(),
        "the dismissed toast is gone"
    );
    assert!(
        harness.test_ids().rect("toast.2").is_some(),
        "the other toast stays"
    );

    // The pointer is where the first was, off the second.
    harness.advance(TOAST_DURATION);
    harness.frame(Vec::new());
    harness.settle();
    harness.frame(Vec::new());
    assert!(
        harness.test_ids().rect("toast.2").is_none(),
        "a toast goes when its time is up"
    );
}

fn read_out(harness: &mut Harness, label: &str) -> bool {
    let nodes = harness.accessible();
    nodes
        .iter()
        .any(|node| node.label() == Some(label) && !node.is_hidden())
}
